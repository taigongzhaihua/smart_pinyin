//! # 构建脚本 - 预编译拼音数据
//!
//! 此脚本在编译时执行，将 TXT 格式的拼音数据预编译为 bincode 二进制格式，
//! 使用 Deflate 压缩后嵌入到最终的库文件中。
//!
//! ## 优势
//! - 极速加载：使用 bincode 高性能序列化
//! - 文件体积：只存储带声调格式 + Deflate 压缩（体积减少 ~85%）
//! - 无运行时依赖：数据直接编译进库

use flate2::write::DeflateEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

// ============================================================================
// 数据类型定义（与运行时保持一致）
// ============================================================================

/// 精简版单字拼音条目 - 只存储带声调格式，其他运行时计算
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CharPinyinEntry {
    code_point: u32,
    /// 只存储带声调的拼音（主格式）
    with_tone_mark: Vec<String>,
}

/// 精简版词语拼音条目 - 只存储带声调格式
#[derive(Debug, Clone, Serialize, Deserialize)]
struct WordPinyinEntry {
    /// 只存储带声调的拼音
    with_tone_mark: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PinyinDatabase {
    char_map: HashMap<char, CharPinyinEntry>,
    word_map: HashMap<String, WordPinyinEntry>,
    max_word_length: usize,
}

// ============================================================================
// 数据加载
// ============================================================================

fn load_char_pinyin(path: &Path) -> HashMap<char, CharPinyinEntry> {
    let file = File::open(path).expect(&format!("无法打开文件: {:?}", path));
    let reader = BufReader::new(file);
    let mut map = HashMap::new();

    for line in reader.lines().filter_map(|l| l.ok()) {
        // 去除 UTF-8 BOM 和空白
        let line = line.trim().trim_start_matches('\u{FEFF}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let main_part = line.split('#').next().unwrap_or("").trim();
        if main_part.is_empty() {
            continue;
        }

        let parts: Vec<&str> = main_part.splitn(2, ':').collect();
        if parts.len() != 2 {
            continue;
        }

        let code_str = parts[0].trim();
        let pinyins_str = parts[1].trim();

        if !code_str.starts_with("U+") && !code_str.starts_with("u+") {
            continue;
        }

        let hex = &code_str[2..];
        let code_point = match u32::from_str_radix(hex, 16) {
            Ok(cp) => cp,
            Err(_) => continue,
        };

        let ch = match char::from_u32(code_point) {
            Some(c) => c,
            None => continue,
        };

        let pinyins_with_tone: Vec<String> = pinyins_str
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        if pinyins_with_tone.is_empty() {
            continue;
        }

        map.insert(ch, CharPinyinEntry {
            code_point,
            with_tone_mark: pinyins_with_tone,
        });
    }

    map
}

fn load_word_pinyin(path: &Path) -> HashMap<String, WordPinyinEntry> {
    let file = File::open(path).expect(&format!("无法打开文件: {:?}", path));
    let reader = BufReader::new(file);
    let mut map = HashMap::new();

    for line in reader.lines().filter_map(|l| l.ok()) {
        // 去除 UTF-8 BOM 和空白
        let line = line.trim().trim_start_matches('\u{FEFF}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let parts: Vec<&str> = line.splitn(2, ':').collect();
        if parts.len() != 2 {
            continue;
        }

        let word = parts[0].trim();
        let pinyin = parts[1].trim();

        if word.is_empty() || pinyin.is_empty() || word.chars().count() < 2 {
            continue;
        }

        // 只存储带声调格式，其他格式运行时计算
        map.insert(word.to_string(), WordPinyinEntry {
            with_tone_mark: pinyin.to_string(),
        });
    }

    map
}

// ============================================================================
// 主函数
// ============================================================================

fn main() {
    let out_dir = env::var("OUT_DIR").unwrap();
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();

    // 数据文件路径
    let char_file = Path::new(&manifest_dir).join("data/BasicCharacterPinyin.txt");
    let word_file = Path::new(&manifest_dir).join("data/BasicWordPinyin.txt");

    // 检查数据文件是否存在
    let has_char_file = char_file.exists();
    let has_word_file = word_file.exists();

    if has_char_file && has_word_file {
        println!("cargo:rerun-if-changed=data/BasicCharacterPinyin.txt");
        println!("cargo:rerun-if-changed=data/BasicWordPinyin.txt");

        eprintln!("正在编译拼音数据 (rkyv 格式)...");

        // 加载数据
        let char_map = load_char_pinyin(&char_file);
        let word_map = load_word_pinyin(&word_file);

        eprintln!("  - 单字条目: {}", char_map.len());
        eprintln!("  - 词语条目: {}", word_map.len());

        // 计算最大词语长度
        let max_word_length = word_map.keys()
            .map(|w| w.chars().count())
            .max()
            .unwrap_or(0);

        let db = PinyinDatabase {
            char_map,
            word_map,
            max_word_length,
        };

        // 使用 bincode 序列化（高性能）
        let encoded = bincode::serialize(&db).expect("序列化失败");
        
        // 使用 Deflate 压缩数据
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(&encoded).expect("压缩失败");
        let compressed = encoder.finish().expect("压缩完成失败");
        
        // 写入压缩后的数据
        let output_path = Path::new(&out_dir).join("pinyin_data.bin");
        fs::write(&output_path, &compressed).expect("写入数据文件失败");

        let ratio = compressed.len() as f64 / encoded.len() as f64 * 100.0;
        eprintln!("  - 原始大小: {:.2} MB", encoded.len() as f64 / 1024.0 / 1024.0);
        eprintln!("  - 压缩后: {:.2} MB (压缩率 {:.1}%)", compressed.len() as f64 / 1024.0 / 1024.0, ratio);
        eprintln!("  - 输出路径: {:?}", output_path);

        // 启用 embedded-data feature
        println!("cargo:rustc-cfg=feature=\"embedded-data\"");
    } else {
        eprintln!("警告: 拼音数据文件不存在，跳过预编译");
        if !has_char_file {
            eprintln!("  - 缺少: {:?}", char_file);
        }
        if !has_word_file {
            eprintln!("  - 缺少: {:?}", word_file);
        }

        // 创建空的占位文件（也需要压缩格式）
        let output_path = Path::new(&out_dir).join("pinyin_data.bin");
        let empty_db = PinyinDatabase::default();
        let encoded = bincode::serialize(&empty_db).expect("序列化失败");
        
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(&encoded).expect("压缩失败");
        let compressed = encoder.finish().expect("压缩完成失败");
        fs::write(&output_path, &compressed).expect("写入空数据文件失败");
    }
}
