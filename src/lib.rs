//! # Smart Pinyin - 高性能中文拼音转换库
//!
//! 本库提供高效的中文到拼音转换功能，支持多种输出格式和智能多音字消歧。
//!
//! ## 功能特性
//! - 四种拼音格式：带声调、不带声调、数字声调、首字母
//! - 基于词库的最长匹配分词
//! - 基于上下文的多音字智能消歧
//! - 预编译二进制数据，毫秒级启动
//! - 线程安全的全局 API
//! - C/C++ FFI 接口
//!
//! ## Rust 使用示例
//! ```rust,ignore
//! use smart_pinyin_capi::{database, pinyin_engine::PinyinEngine, types::ConvertOptions};
//!
//! // 使用内嵌数据
//! let db = database::get_default_database();
//! let engine = PinyinEngine::new(db);
//!
//! // 转换文本
//! let result = engine.convert("中国人民银行", &ConvertOptions::default());
//! assert_eq!(result, "zhōng guó rén mín yín háng");
//!
//! // 首字母
//! let letters = engine.get_first_letters("中国人民银行", "");
//! assert_eq!(letters, "zgrmyh");
//! ```
//!
//! ## C 使用示例
//! ```c
//! #include "smart_pinyin.h"
//!
//! int main() {
//!     // 初始化
//!     sp_init();
//!
//!     // 转换
//!     char* result = NULL;
//!     SpConvertOptions opts = sp_options_default();
//!     
//!     if (sp_convert("中国", &opts, &result) == SP_STATUS_OK) {
//!         printf("%s\n", result);  // zhōng guó
//!         sp_string_free(result);
//!     }
//!
//!     return 0;
//! }
//! ```

#![allow(unsafe_op_in_unsafe_fn)]

// ============================================================================
// 模块声明
// ============================================================================

/// 核心类型定义
pub mod types;

/// 声调转换
pub mod tone_converter;

/// 数据存储
pub mod database;

/// 拼音转换引擎
pub mod pinyin_engine;

/// C FFI 接口
pub mod ffi;

// ============================================================================
// 重新导出
// ============================================================================

pub use database::PinyinDatabase;
pub use pinyin_engine::PinyinEngine;
pub use types::{ConvertOptions, PinyinFormat, PinyinError};
pub use ffi::*;

// ============================================================================
// 全局引擎（单例）
// ============================================================================

#[cfg(feature = "embedded-data")]
use once_cell::sync::Lazy;

/// 全局拼音引擎（懒加载单例）
#[cfg(feature = "embedded-data")]
static GLOBAL_ENGINE: Lazy<PinyinEngine<'static>> = Lazy::new(|| {
    let db = database::get_default_database();
    PinyinEngine::new(db)
});

/// 获取全局引擎引用
#[cfg(feature = "embedded-data")]
#[inline]
pub fn get_engine() -> &'static PinyinEngine<'static> {
    &GLOBAL_ENGINE
}

// ============================================================================
// 便捷函数
// ============================================================================

/// 快速转换文本为拼音
///
/// 使用默认数据库和选项，适合简单场景。
///
/// ## 参数
/// - `text`: 输入文本
/// - `format`: 拼音格式
///
/// ## 示例
/// ```rust,ignore
/// let pinyin = smart_pinyin_capi::convert("中国", PinyinFormat::WithToneMark);
/// assert_eq!(pinyin, "zhōng guó");
/// ```
#[cfg(feature = "embedded-data")]
pub fn convert(text: &str, format: PinyinFormat) -> String {
    let engine = get_engine();
    let options = ConvertOptions {
        format,
        ..Default::default()
    };
    engine.convert(text, &options)
}

/// 快速获取文本首字母
#[cfg(feature = "embedded-data")]
pub fn get_first_letters(text: &str) -> String {
    let engine = get_engine();
    engine.get_first_letters(text, "")
}

// ============================================================================
// 批量转换 API
// ============================================================================

/// 批量转换选项
#[derive(Debug, Clone)]
pub struct BatchOptions {
    /// 基本转换选项
    pub convert: ConvertOptions,
    /// 是否启用去重优化（适用于有大量重复字符串的场景）
    pub dedupe: bool,
}

impl Default for BatchOptions {
    fn default() -> Self {
        Self {
            convert: ConvertOptions::default(),
            dedupe: false,
        }
    }
}

impl BatchOptions {
    /// 创建带指定格式的批量选项
    pub fn with_format(format: PinyinFormat) -> Self {
        Self {
            convert: ConvertOptions {
                format,
                ..Default::default()
            },
            dedupe: false,
        }
    }
    
    /// 启用去重优化
    pub fn with_dedupe(mut self) -> Self {
        self.dedupe = true;
        self
    }
}

/// 批量转换结果
#[derive(Debug)]
pub struct BatchResult {
    /// 转换结果
    pub results: Vec<String>,
    /// 处理的字符串数量
    pub count: usize,
    /// 总字符数
    pub total_chars: usize,
}

/// 批量转换文本为拼音（多线程并行）
///
/// 适用于大量字符串的批量处理场景，自动利用多核并行加速。
///
/// ## 参数
/// - `texts`: 输入文本数组
/// - `options`: 批量转换选项
///
/// ## 示例
/// ```rust,ignore
/// use smart_pinyin_capi::{convert_batch, BatchOptions, PinyinFormat};
///
/// let texts = vec!["中国", "人民", "银行"];
/// let result = convert_batch(&texts, &BatchOptions::default());
/// assert_eq!(result.results, vec!["zhōng guó", "rén mín", "yín háng"]);
/// ```
#[cfg(feature = "embedded-data")]
pub fn convert_batch(texts: &[&str], options: &BatchOptions) -> BatchResult {
    use rayon::prelude::*;
    use std::collections::HashMap;
    
    let db = database::get_default_database();
    let total_chars: usize = texts.iter().map(|s| s.len()).sum();
    
    let results = if options.dedupe && texts.len() > 100 {
        // 去重优化：先转换唯一字符串，再映射回来
        let unique: std::collections::HashSet<&str> = texts.iter().copied().collect();
        
        // 并行转换唯一字符串
        let cache: HashMap<&str, String> = unique
            .par_iter()
            .map(|&s| {
                let engine = PinyinEngine::new(db);
                (s, engine.convert(s, &options.convert))
            })
            .collect();
        
        // 映射回原顺序
        texts.iter().map(|s| cache[s].clone()).collect()
    } else {
        // 直接并行转换
        texts
            .par_iter()
            .map(|text| {
                let engine = PinyinEngine::new(db);
                engine.convert(text, &options.convert)
            })
            .collect()
    };
    
    BatchResult {
        count: texts.len(),
        total_chars,
        results,
    }
}

/// 批量转换文本为拼音（使用 String 数组）
#[cfg(feature = "embedded-data")]
pub fn convert_batch_owned(texts: &[String], options: &BatchOptions) -> BatchResult {
    let refs: Vec<&str> = texts.iter().map(|s| s.as_str()).collect();
    convert_batch(&refs, options)
}

/// 设置并行线程数
///
/// ## 参数
/// - `num_threads`: 线程数，0 表示使用 CPU 核心数
pub fn set_parallelism(num_threads: usize) {
    use rayon::ThreadPoolBuilder;
    
    let threads = if num_threads == 0 {
        num_cpus()
    } else {
        num_threads
    };
    
    // 尝试设置全局线程池（只能设置一次）
    let _ = ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global();
}

/// 获取 CPU 核心数
pub fn num_cpus() -> usize {
    rayon::current_num_threads()
}

/// 检查字符是否为中文
#[inline]
pub fn is_chinese(c: char) -> bool {
    types::chinese::is_chinese(c)
}

/// 统计文本中的中文字符数
pub fn count_chinese(text: &str) -> usize {
    types::chinese::count_chinese(text)
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_chinese() {
        assert!(is_chinese('中'));
        assert!(is_chinese('国'));
        assert!(!is_chinese('a'));
        assert!(!is_chinese('1'));
    }

    #[test]
    fn test_count_chinese() {
        assert_eq!(count_chinese("Hello中国"), 2);
        assert_eq!(count_chinese("中国人民"), 4);
        assert_eq!(count_chinese("Hello"), 0);
    }
}
