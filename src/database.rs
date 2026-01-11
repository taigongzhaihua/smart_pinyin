//! # 数据存储模块
//!
//! 本模块实现拼音数据的存储和加载。
//!
//! ## 设计目标
//! - 高效加载：使用 bincode 高性能序列化
//! - 内存紧凑：只存储带声调格式，其他运行时计算
//! - 灵活加载：支持内嵌数据、文件加载、运行时扩展

use crate::types::{CharPinyinEntry, PinyinError, WordPinyinEntry};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;

// ============================================================================
// 数据库结构
// ============================================================================

/// 拼音数据库 - 存储所有拼音数据
///
/// ## 内存布局
/// - char_map: 约 4 万条单字数据，HashMap 查询 O(1)
/// - word_map: 约 40 万条词语数据，HashMap 查询 O(1)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PinyinDatabase {
    /// 单字拼音映射: char -> CharPinyinEntry
    pub char_map: HashMap<char, CharPinyinEntry>,

    /// 词语拼音映射: word -> WordPinyinEntry
    pub word_map: HashMap<String, WordPinyinEntry>,

    /// 最大词语长度
    pub max_word_length: usize,
}

/// 运行时数据库包装器（支持词语长度索引）
#[allow(dead_code)]
pub struct RuntimeDatabase {
    /// 内部数据库
    pub inner: PinyinDatabase,
    /// 词语按长度索引（用于最长匹配）
    word_by_length: HashMap<usize, Vec<String>>,
}

impl PinyinDatabase {
    /// 创建空数据库
    pub fn new() -> Self {
        Self::default()
    }

    /// 获取单字拼音
    #[inline]
    pub fn get_char(&self, c: char) -> Option<&CharPinyinEntry> {
        self.char_map.get(&c)
    }

    /// 获取词语拼音
    #[inline]
    pub fn get_word(&self, word: &str) -> Option<&WordPinyinEntry> {
        self.word_map.get(word)
    }

    /// 检查词语是否存在
    #[inline]
    pub fn contains_word(&self, word: &str) -> bool {
        self.word_map.contains_key(word)
    }

    /// 获取单字的带声调拼音列表
    #[inline]
    pub fn get_char_pinyins_with_tone(&self, c: char) -> Option<&[String]> {
        self.char_map.get(&c).map(|entry| entry.with_tone_mark.as_slice())
    }

    /// 获取单字的第一个带声调拼音
    #[inline]
    pub fn get_char_first_pinyin_with_tone(&self, c: char) -> Option<&str> {
        self.char_map.get(&c).and_then(|entry| entry.first_with_tone())
    }

    /// 获取词语的带声调拼音
    #[inline]
    pub fn get_word_pinyin_with_tone(&self, word: &str) -> Option<&str> {
        self.word_map.get(word).map(|entry| entry.with_tone_mark.as_str())
    }

    /// 获取数据库统计信息
    pub fn stats(&self) -> DatabaseStats {
        DatabaseStats {
            char_count: self.char_map.len(),
            word_count: self.word_map.len(),
            max_word_length: self.max_word_length,
            polyphone_count: self.char_map.values().filter(|e| e.is_polyphone()).count(),
        }
    }
}

impl RuntimeDatabase {
    /// 从 PinyinDatabase 创建运行时数据库
    pub fn from_database(mut db: PinyinDatabase) -> Self {
        let mut word_by_length: HashMap<usize, Vec<String>> = HashMap::new();
        let mut max_word_length = 0;

        for word in db.word_map.keys() {
            let len = word.chars().count();
            max_word_length = max_word_length.max(len);
            word_by_length.entry(len).or_default().push(word.clone());
        }
        
        db.max_word_length = max_word_length;

        Self {
            inner: db,
            word_by_length,
        }
    }

    /// 获取内部数据库引用
    #[inline]
    pub fn database(&self) -> &PinyinDatabase {
        &self.inner
    }
}

/// 数据库统计信息
#[derive(Debug, Clone)]
pub struct DatabaseStats {
    pub char_count: usize,
    pub word_count: usize,
    pub max_word_length: usize,
    pub polyphone_count: usize,
}

// ============================================================================
// TXT 文件解析（用于数据预处理和运行时加载）
// ============================================================================

/// 从 TXT 文件加载单字拼音数据
///
/// 文件格式：`U+XXXX: pīn,yīn  # 字`
pub fn load_char_pinyin_from_txt<P: AsRef<Path>>(path: P) -> Result<HashMap<char, CharPinyinEntry>, PinyinError> {
    let file = fs::File::open(path.as_ref())
        .map_err(|e| PinyinError::IoError(format!("无法打开文件: {}", e)))?;
    
    let reader = BufReader::new(file);
    let mut map = HashMap::new();

    for (line_num, line_result) in reader.lines().enumerate() {
        let line = line_result
            .map_err(|e| PinyinError::IoError(format!("读取第 {} 行失败: {}", line_num + 1, e)))?;
        
        // 去除 UTF-8 BOM 和空白
        let line = line.trim().trim_start_matches('\u{FEFF}');

        // 跳过空行和注释
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // 去除行尾注释
        let main_part = line.split('#').next().unwrap_or("").trim();
        if main_part.is_empty() {
            continue;
        }

        // 解析 U+XXXX: pīn,yīn
        if let Some(entry) = parse_char_line(main_part, line_num + 1)? {
            map.insert(entry.0, entry.1);
        }
    }

    Ok(map)
}

/// 解析单字拼音行
fn parse_char_line(line: &str, line_num: usize) -> Result<Option<(char, CharPinyinEntry)>, PinyinError> {
    let parts: Vec<&str> = line.splitn(2, ':').collect();
    if parts.len() != 2 {
        return Err(PinyinError::ParseError(format!(
            "第 {} 行: 格式无效，缺少冒号分隔符",
            line_num
        )));
    }

    let code_str = parts[0].trim();
    let pinyins_str = parts[1].trim();

    // 解析 Unicode 码点
    if !code_str.starts_with("U+") && !code_str.starts_with("u+") {
        return Err(PinyinError::ParseError(format!(
            "第 {} 行: 无效的 Unicode 码点格式",
            line_num
        )));
    }

    let hex = &code_str[2..];
    let code_point = u32::from_str_radix(hex, 16).map_err(|_| {
        PinyinError::ParseError(format!("第 {} 行: 无效的十六进制码点 '{}'", line_num, hex))
    })?;

    let ch = char::from_u32(code_point).ok_or_else(|| {
        PinyinError::ParseError(format!(
            "第 {} 行: 无效的 Unicode 字符 U+{:04X}",
            line_num, code_point
        ))
    })?;

    // 解析拼音列表
    let pinyins_with_tone: Vec<String> = pinyins_str
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    if pinyins_with_tone.is_empty() {
        return Ok(None);
    }

    // 构建精简版 CharPinyinEntry（只存储带声调格式）
    let mut entry = CharPinyinEntry::new(code_point);
    entry.with_tone_mark = pinyins_with_tone;

    Ok(Some((ch, entry)))
}

/// 从 TXT 文件加载词语拼音数据
///
/// 文件格式：`词语: pīn yīn`
pub fn load_word_pinyin_from_txt<P: AsRef<Path>>(path: P) -> Result<HashMap<String, WordPinyinEntry>, PinyinError> {
    let file = fs::File::open(path.as_ref())
        .map_err(|e| PinyinError::IoError(format!("无法打开文件: {}", e)))?;
    
    let reader = BufReader::new(file);
    let mut map = HashMap::new();

    for (line_num, line_result) in reader.lines().enumerate() {
        let line = line_result
            .map_err(|e| PinyinError::IoError(format!("读取第 {} 行失败: {}", line_num + 1, e)))?;
        
        // 去除 UTF-8 BOM 和空白
        let line = line.trim().trim_start_matches('\u{FEFF}');

        // 跳过空行和注释
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // 解析 词语: pīn yīn
        if let Some(entry) = parse_word_line(line, line_num + 1)? {
            map.insert(entry.0, entry.1);
        }
    }

    Ok(map)
}

/// 解析词语拼音行
fn parse_word_line(line: &str, _line_num: usize) -> Result<Option<(String, WordPinyinEntry)>, PinyinError> {
    let parts: Vec<&str> = line.splitn(2, ':').collect();
    if parts.len() != 2 {
        return Ok(None);
    }

    let word = parts[0].trim();
    let pinyin = parts[1].trim();

    if word.is_empty() || pinyin.is_empty() {
        return Ok(None);
    }

    // 词语长度必须 >= 2
    if word.chars().count() < 2 {
        return Ok(None);
    }

    // 精简版：只存储带声调格式
    let entry = WordPinyinEntry::new(pinyin.to_string());

    Ok(Some((word.to_string(), entry)))
}

// ============================================================================
// 二进制序列化（支持 Deflate 压缩）
// ============================================================================

/// 从压缩的字节切片加载数据库（Deflate + bincode 格式）
pub fn load_database_from_bytes(compressed_data: &[u8]) -> Result<PinyinDatabase, PinyinError> {
    use flate2::read::DeflateDecoder;
    use std::io::Read;
    
    // 解压数据
    let mut decoder = DeflateDecoder::new(compressed_data);
    let mut decompressed = Vec::new();
    decoder.read_to_end(&mut decompressed)
        .map_err(|e| PinyinError::IoError(format!("解压失败: {}", e)))?;
    
    // 反序列化
    let db: PinyinDatabase = bincode::deserialize(&decompressed)
        .map_err(|e| PinyinError::IoError(format!("反序列化失败: {}", e)))?;
    
    Ok(db)
}

/// 将数据库保存为二进制文件 (bincode)
pub fn save_database_binary<P: AsRef<Path>>(db: &PinyinDatabase, path: P) -> Result<(), PinyinError> {
    let encoded = bincode::serialize(db)
        .map_err(|e| PinyinError::IoError(format!("序列化失败: {}", e)))?;
    
    fs::write(path.as_ref(), encoded)
        .map_err(|e| PinyinError::IoError(format!("写入文件失败: {}", e)))?;
    
    Ok(())
}

// ============================================================================
// 从 TXT 构建完整数据库
// ============================================================================

/// 从 TXT 文件构建完整数据库
pub fn build_database_from_txt<P: AsRef<Path>>(
    char_file: P,
    word_file: P,
) -> Result<PinyinDatabase, PinyinError> {
    let char_map = load_char_pinyin_from_txt(char_file)?;
    let word_map = load_word_pinyin_from_txt(word_file)?;
    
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

    Ok(db)
}

// ============================================================================
// 内嵌数据加载（编译时生成）
// ============================================================================

/// 内嵌的二进制数据（由 build.rs 生成）
#[cfg(feature = "embedded-data")]
static EMBEDDED_DATA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pinyin_data.bin"));

/// 获取默认数据库（懒加载）
#[cfg(feature = "embedded-data")]
pub static DEFAULT_DATABASE: Lazy<PinyinDatabase> = Lazy::new(|| {
    load_database_from_bytes(EMBEDDED_DATA)
        .expect("加载内嵌拼音数据失败")
});

/// 获取默认数据库引用
#[cfg(feature = "embedded-data")]
pub fn get_default_database() -> &'static PinyinDatabase {
    &DEFAULT_DATABASE
}

/// 非内嵌模式下的占位实现
#[cfg(not(feature = "embedded-data"))]
pub fn get_default_database() -> &'static PinyinDatabase {
    static EMPTY_DB: Lazy<PinyinDatabase> = Lazy::new(PinyinDatabase::new);
    &EMPTY_DB
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_char_line() {
        let result = parse_char_line("U+4E2D: zhōng,zhòng", 1).unwrap();
        assert!(result.is_some());
        
        let (ch, entry) = result.unwrap();
        assert_eq!(ch, '中');
        assert_eq!(entry.with_tone_mark, vec!["zhōng", "zhòng"]);
        assert!(entry.is_polyphone());
    }

    #[test]
    fn test_parse_word_line() {
        let result = parse_word_line("中国: zhōng guó", 1).unwrap();
        assert!(result.is_some());
        
        let (word, entry) = result.unwrap();
        assert_eq!(word, "中国");
        assert_eq!(entry.with_tone_mark, "zhōng guó");
    }

    #[test]
    fn test_database_operations() {
        let mut db = PinyinDatabase::new();

        let mut entry = CharPinyinEntry::new('中' as u32);
        entry.with_tone_mark = vec!["zhōng".to_string()];
        db.char_map.insert('中', entry);

        assert!(db.get_char('中').is_some());
    }
}
