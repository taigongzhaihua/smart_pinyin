//! # 核心类型定义模块
//!
//! 本模块定义了拼音库的核心数据类型，对应 C# 项目中的各种枚举和结构体。
//!
//! ## 设计理念
//! - 零成本抽象：使用 Rust 的类型系统，编译期确保类型安全
//! - 内存紧凑：使用适当的表示法，最小化内存占用
//! - FFI 友好：所有公开类型都可以安全地跨 FFI 边界传递

use serde::{Deserialize, Serialize};
use std::fmt;

// ============================================================================
// 拼音格式枚举
// ============================================================================

/// 拼音输出格式枚举
///
/// 对应 C# 项目中的 `PinyinFormat` 枚举，定义了四种拼音表示方式。
///
/// ## 示例
/// 对于汉字"中国"：
/// - `WithToneMark`: "zhōng guó"
/// - `WithoutTone`: "zhong guo"  
/// - `WithToneNumber`: "zhong1 guo2"
/// - `FirstLetter`: "z g"
#[repr(C)]
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, 
    Serialize, Deserialize
)]
pub enum PinyinFormat {
    /// 带声调符号: zhōng guó
    /// 使用 Unicode 声调字符，适合显示和教学
    #[default]
    WithToneMark = 0,

    /// 不带声调: zhong guo
    /// 纯字母形式，适合搜索索引和排序
    WithoutTone = 1,

    /// 数字声调: zhong1 guo2
    /// ASCII 友好，适合程序处理和输入法
    WithToneNumber = 2,

    /// 仅首字母: z g
    /// 用于快速检索和缩写
    FirstLetter = 3,
}

impl PinyinFormat {
    /// 从整数值创建 PinyinFormat
    #[inline]
    pub fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::WithToneMark),
            1 => Some(Self::WithoutTone),
            2 => Some(Self::WithToneNumber),
            3 => Some(Self::FirstLetter),
            _ => None,
        }
    }
}

impl fmt::Display for PinyinFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WithToneMark => write!(f, "WithToneMark"),
            Self::WithoutTone => write!(f, "WithoutTone"),
            Self::WithToneNumber => write!(f, "WithToneNumber"),
            Self::FirstLetter => write!(f, "FirstLetter"),
        }
    }
}

// ============================================================================
// 单字拼音条目
// ============================================================================

/// 单字拼音数据条目（精简版）
///
/// 只存储带声调格式的拼音，其他格式运行时计算。
/// 这大幅减少了数据存储体积（约减少 75%）。
///
/// ## 设计考虑
/// - 精简存储：只存储带声调格式，其他运行时计算
/// - 支持多音字：使用 Vec 存储多个读音
/// - 体积优化：从 ~36MB 降至 ~10MB
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharPinyinEntry {
    /// Unicode 码点（用于调试和验证）
    pub code_point: u32,
    
    /// 带声调符号的拼音列表（唯一存储格式）
    /// 例如: ["zhōng", "zhòng"] 对于"中"
    pub with_tone_mark: Vec<String>,
}

impl CharPinyinEntry {
    /// 创建新的拼音条目
    pub fn new(code_point: u32) -> Self {
        Self {
            code_point,
            with_tone_mark: Vec::new(),
        }
    }
    
    /// 获取第一个（最常用）带声调拼音
    #[inline]
    pub fn first_with_tone(&self) -> Option<&str> {
        self.with_tone_mark.first().map(|s| s.as_str())
    }
    
    /// 检查是否为多音字
    #[inline]
    pub fn is_polyphone(&self) -> bool {
        self.with_tone_mark.len() > 1
    }
}

// ============================================================================
// 词语拼音条目
// ============================================================================

/// 词语拼音数据条目（精简版）
///
/// 只存储带声调格式的拼音，其他格式运行时计算。
///
/// ## 与单字条目的区别
/// - 存储空格分隔的完整拼音串
/// - 不存储多个候选（词语只有唯一读音）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordPinyinEntry {
    /// 带声调符号的拼音（空格分隔）
    /// 例如: "zhōng guó" 对于"中国"
    pub with_tone_mark: String,
}

impl WordPinyinEntry {
    /// 创建新的词语拼音条目
    pub fn new(with_tone_mark: String) -> Self {
        Self {
            with_tone_mark,
        }
    }
}

// ============================================================================
// 转换选项
// ============================================================================

/// 拼音转换选项
///
/// 对应 C# 项目中的 `PinyinServiceOptions`，配置转换行为。
#[derive(Debug, Clone)]
pub struct ConvertOptions {
    /// 输出格式
    pub format: PinyinFormat,
    
    /// 音节分隔符（默认空格）
    pub separator: String,
    
    /// 是否保留非汉字字符
    pub keep_non_chinese: bool,
    
    /// 是否使用词语优先转换（多音字消歧）
    pub use_word_segmentation: bool,
    
    /// 最大词语匹配长度
    pub max_word_length: usize,
    
    /// 是否转换为大写
    pub uppercase: bool,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            format: PinyinFormat::WithToneMark,
            separator: " ".to_string(),
            keep_non_chinese: true,
            use_word_segmentation: true,
            max_word_length: 8,
            uppercase: false,
        }
    }
}

impl ConvertOptions {
    /// 创建带声调格式的选项
    pub fn with_tone_mark() -> Self {
        Self::default()
    }
    
    /// 创建不带声调格式的选项
    pub fn without_tone() -> Self {
        Self {
            format: PinyinFormat::WithoutTone,
            ..Self::default()
        }
    }
    
    /// 创建数字声调格式的选项
    pub fn with_tone_number() -> Self {
        Self {
            format: PinyinFormat::WithToneNumber,
            ..Self::default()
        }
    }
    
    /// 创建首字母格式的选项
    pub fn first_letter() -> Self {
        Self {
            format: PinyinFormat::FirstLetter,
            separator: "".to_string(),
            ..Self::default()
        }
    }
}

// ============================================================================
// 错误类型
// ============================================================================

/// 拼音库错误类型
#[derive(Debug, Clone)]
pub enum PinyinError {
    /// 数据加载错误
    LoadError(String),
    
    /// 数据解析错误
    ParseError(String),
    
    /// IO 错误
    IoError(String),
    
    /// 无效参数
    InvalidArgument(String),
    
    /// 引擎未初始化
    NotInitialized,
}

impl fmt::Display for PinyinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LoadError(msg) => write!(f, "数据加载错误: {}", msg),
            Self::ParseError(msg) => write!(f, "解析错误: {}", msg),
            Self::IoError(msg) => write!(f, "IO 错误: {}", msg),
            Self::InvalidArgument(msg) => write!(f, "无效参数: {}", msg),
            Self::NotInitialized => write!(f, "引擎未初始化"),
        }
    }
}

impl std::error::Error for PinyinError {}

impl From<std::io::Error> for PinyinError {
    fn from(e: std::io::Error) -> Self {
        Self::IoError(e.to_string())
    }
}

// ============================================================================
// 汉字工具函数
// ============================================================================

/// 中文字符工具模块
///
/// 对应 C# 项目中的 `ChineseCharacterUtils`
pub mod chinese {
    /// 检查字符是否为基本汉字（BMP 平面）
    #[inline]
    pub fn is_basic_chinese(c: char) -> bool {
        matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}')
    }
    
    /// 检查字符是否为中文（包括扩展区）
    #[inline]
    pub fn is_chinese(c: char) -> bool {
        let cp = c as u32;
        // 基本汉字
        (0x4E00..=0x9FFF).contains(&cp) ||
        // 扩展 A 区
        (0x3400..=0x4DBF).contains(&cp) ||
        // 扩展 B 区
        (0x20000..=0x2A6DF).contains(&cp) ||
        // 扩展 C 区
        (0x2A700..=0x2B73F).contains(&cp) ||
        // 扩展 D 区
        (0x2B740..=0x2B81F).contains(&cp) ||
        // 扩展 E 区
        (0x2B820..=0x2CEAF).contains(&cp) ||
        // 扩展 F 区
        (0x2CEB0..=0x2EBEF).contains(&cp) ||
        // 扩展 G 区
        (0x30000..=0x3134F).contains(&cp)
    }
    
    /// 统计字符串中的中文字符数量
    pub fn count_chinese(text: &str) -> usize {
        text.chars().filter(|&c| is_chinese(c)).count()
    }
    
    /// 检查字符串是否包含中文
    #[inline]
    pub fn contains_chinese(text: &str) -> bool {
        text.chars().any(|c| is_chinese(c))
    }
    
    /// 检查字符串是否全为中文
    #[inline]
    pub fn is_all_chinese(text: &str) -> bool {
        !text.is_empty() && text.chars().all(|c| is_chinese(c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_pinyin_format() {
        assert_eq!(PinyinFormat::from_i32(0), Some(PinyinFormat::WithToneMark));
        assert_eq!(PinyinFormat::from_i32(1), Some(PinyinFormat::WithoutTone));
        assert_eq!(PinyinFormat::from_i32(2), Some(PinyinFormat::WithToneNumber));
        assert_eq!(PinyinFormat::from_i32(3), Some(PinyinFormat::FirstLetter));
        assert_eq!(PinyinFormat::from_i32(4), None);
    }
    
    #[test]
    fn test_chinese_detection() {
        assert!(chinese::is_chinese('中'));
        assert!(chinese::is_chinese('国'));
        assert!(!chinese::is_chinese('a'));
        assert!(!chinese::is_chinese('1'));
        
        assert!(chinese::contains_chinese("Hello中国"));
        assert!(!chinese::contains_chinese("Hello World"));
        
        assert!(chinese::is_all_chinese("中国"));
        assert!(!chinese::is_all_chinese("中国abc"));
    }
    
    #[test]
    fn test_convert_options() {
        let opts = ConvertOptions::default();
        assert_eq!(opts.format, PinyinFormat::WithToneMark);
        assert_eq!(opts.separator, " ");
        assert!(opts.keep_non_chinese);
        
        let opts = ConvertOptions::first_letter();
        assert_eq!(opts.format, PinyinFormat::FirstLetter);
        assert_eq!(opts.separator, "");
    }
}
