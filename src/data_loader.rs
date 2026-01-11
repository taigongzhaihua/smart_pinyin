//! # 数据加载模块
//!
//! 本模块负责解析和加载拼音词典文件，是引擎初始化的关键组件。
//!
//! ## 支持的文件格式
//!
//! ### 1. 单字拼音文件 (pinyin-data 格式)
//! 源自 [mozillazg/pinyin-data](https://github.com/mozillazg/pinyin-data) 项目
//! ```text
//! # 这是注释行
//! U+4E2D: zhōng,zhòng  # 中
//! U+56FD: guó  # 国
//! U+884C: xíng,háng,hàng,héng  # 行（多音字）
//! ```
//! - `U+XXXX`: Unicode 码点（十六进制）
//! - 冒号后为拼音，逗号分隔多个读音
//! - `#` 后为注释，通常是汉字本身
//!
//! ### 2. 词语拼音文件 (phrase-pinyin-data 格式)
//! 源自 [mozillazg/phrase-pinyin-data](https://github.com/mozillazg/phrase-pinyin-data) 项目
//! ```text
//! # 词语拼音数据
//! 中国: zhōng guó
//! 银行: yín háng
//! 中国人民银行: zhōng guó rén mín yín háng
//! ```
//! - 冒号前为词语
//! - 冒号后为空格分隔的拼音，与各字一一对应

use std::collections::HashMap;
use std::fs;


// ============================================================================
// 错误类型定义
// ============================================================================

/// 数据加载过程中可能发生的错误
///
/// 此错误类型会被 Engine 的 EngineError 封装，最终映射为 C ABI 的 SpStatus。
#[derive(Debug)]
pub enum LoadError {
    /// IO 操作错误（文件不存在、权限不足等）
    Io(std::io::Error),
    /// 数据格式解析错误（含错误描述）
    Parse(String),
}

/// 实现从 std::io::Error 到 LoadError 的自动转换
///
/// 允许使用 `?` 操作符自动转换 IO 错误
impl From<std::io::Error> for LoadError {
    fn from(e: std::io::Error) -> Self {
        LoadError::Io(e)
    }
}

// ============================================================================
// 单字拼音加载
// ============================================================================

/// 解析并加载单字拼音文件
///
/// 从 pinyin-data 格式的文件中加载单字拼音映射。
/// 这是引擎初始化时必须调用的核心加载函数。
///
/// ## 文件格式
/// ```text
/// U+3007: líng,yuán,xīng  # 〇
/// U+4E00: yī  # 一
/// U+4E2D: zhōng,zhòng  # 中
/// ```
///
/// ## 参数
/// - `path`: 文件路径（相对或绝对路径）
///
/// ## 返回
/// - `Ok(HashMap<char, Vec<String>>)`: 成功，返回字符到拼音列表的映射
/// - `Err(LoadError)`: 失败，返回具体错误信息
///
/// ## 错误处理
/// - 行号从 1 开始计数
/// - 遇到格式错误会立即返回，包含行号信息
/// - 空行和注释行会被跳过
/// - 自动处理 UTF-8 BOM
pub fn load_char_pinyin_file(path: &str) -> Result<HashMap<char, Vec<String>>, LoadError> {
    // 读取整个文件为字节
    let bytes = fs::read(path)?;
    
    // 处理 UTF-8 BOM (EF BB BF)
    let content = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        std::str::from_utf8(&bytes[3..])
            .map_err(|e| LoadError::Parse(format!("UTF-8 解码错误: {}", e)))?
    } else {
        std::str::from_utf8(&bytes)
            .map_err(|e| LoadError::Parse(format!("UTF-8 解码错误: {}", e)))?
    };
    
    let mut map: HashMap<char, Vec<String>> = HashMap::new();

    // 逐行解析
    for (line_num, line) in content.lines().enumerate() {
        let line = line.trim();

        // 跳过空行和纯注释行（以 # 开头）
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // ----------------------------------------------------------------
        // 解析格式: U+XXXX: pīn,yīn  # 字
        // ----------------------------------------------------------------

        // 步骤1: 去掉行尾注释部分
        // 例如: "U+3007: líng,yuán,xīng  # 〇" -> "U+3007: líng,yuán,xīng"
        let main_part = line.split('#').next().unwrap_or("").trim();
        if main_part.is_empty() {
            continue;
        }

        // 步骤2: 按冒号分割为 Unicode 码点和拼音部分
        let parts: Vec<&str> = main_part.splitn(2, ':').collect();
        if parts.len() != 2 {
            return Err(LoadError::Parse(format!(
                "第 {} 行: 格式无效，缺少冒号分隔符",
                line_num + 1
            )));
        }

        let code_str = parts[0].trim();     // "U+4E2D"
        let pinyins_str = parts[1].trim();  // "zhōng,zhòng"

        // 步骤3: 解析 Unicode 码点
        // 支持大小写: "U+4E2D" 或 "u+4e2d"
        if !code_str.starts_with("U+") && !code_str.starts_with("u+") {
            return Err(LoadError::Parse(format!(
                "第 {} 行: 无效的 Unicode 码点格式，应以 'U+' 开头",
                line_num + 1
            )));
        }

        // 提取十六进制部分并解析
        let hex = &code_str[2..]; // 跳过 "U+" 前缀
        let code_point = u32::from_str_radix(hex, 16).map_err(|_| {
            LoadError::Parse(format!("第 {} 行: 无效的十六进制码点 '{}'", line_num + 1, hex))
        })?;

        // 将码点转换为 char（可能失败，如果码点无效）
        let ch = char::from_u32(code_point).ok_or_else(|| {
            LoadError::Parse(format!(
                "第 {} 行: 无效的 Unicode 字符 U+{:04X}",
                line_num + 1,
                code_point
            ))
        })?;

        // 步骤4: 解析拼音列表（逗号分隔的多个读音）
        // 例如: "zhōng,zhòng" -> ["zhōng", "zhòng"]
        let pinyins: Vec<String> = pinyins_str
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()) // 过滤掉空字符串
            .collect();

        // 只有有效的拼音才添加到映射表
        if !pinyins.is_empty() {
            map.insert(ch, pinyins);
        }
    }

    Ok(map)
}

// ============================================================================
// 词语拼音加载
// ============================================================================

/// 解析并加载词语拼音文件
///
/// 从 phrase-pinyin-data 格式的文件中加载词语拼音映射。
/// 词语词典是多音字消歧的核心数据，词库越丰富效果越好。
///
/// ## 文件格式
/// ```text
/// 中国: zhōng guó
/// 银行: yín háng
/// 中国人民银行: zhōng guó rén mín yín háng
/// ```
///
/// ## 参数
/// - `path`: 文件路径
///
/// ## 返回
/// - `Ok(HashMap<String, Vec<String>>)`: 成功，返回词语到拼音音节列表的映射
/// - `Err(LoadError)`: 失败，返回具体错误信息
///
/// ## 注意事项
/// - 词语长度应与拼音音节数量匹配
/// - 重复的词语条目会被后出现的覆盖
/// - 自动处理 UTF-8 BOM
pub fn load_word_pinyin_file(path: &str) -> Result<HashMap<String, Vec<String>>, LoadError> {
    // 读取整个文件为字节
    let bytes = fs::read(path)?;
    
    // 处理 UTF-8 BOM (EF BB BF)
    let content = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        std::str::from_utf8(&bytes[3..])
            .map_err(|e| LoadError::Parse(format!("UTF-8 解码错误: {}", e)))?
    } else {
        std::str::from_utf8(&bytes)
            .map_err(|e| LoadError::Parse(format!("UTF-8 解码错误: {}", e)))?
    };
    
    let mut map: HashMap<String, Vec<String>> = HashMap::new();

    // 逐行解析
    for (line_num, line) in content.lines().enumerate() {
        let line = line.trim();

        // 跳过空行和注释行
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // ----------------------------------------------------------------
        // 解析格式: 词语: pīn yīn
        // ----------------------------------------------------------------

        // 按冒号分割为词语和拼音部分
        let parts: Vec<&str> = line.splitn(2, ':').collect();
        if parts.len() != 2 {
            return Err(LoadError::Parse(format!(
                "第 {} 行: 格式无效，缺少冒号分隔符",
                line_num + 1
            )));
        }

        let word = parts[0].trim().to_string(); // "银行"
        let pinyins_str = parts[1].trim();      // "yín háng"

        // 跳过空词语
        if word.is_empty() {
            continue;
        }

        // 解析拼音列表（空格分隔的各个音节）
        // 例如: "yín háng" -> ["yín", "háng"]
        let pinyins: Vec<String> = pinyins_str
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();

        // 只有有效的词语和拼音才添加到映射表
        if !pinyins.is_empty() {
            map.insert(word, pinyins);
        }
    }

    Ok(map)
}

// ============================================================================
// 辅助函数
// ============================================================================

/// 从 pinyin-data 格式的行注释中提取汉字
///
/// 用于验证和调试：检查码点是否与注释中的汉字匹配。
///
/// ## 参数
/// - `line`: 完整的数据行
///
/// ## 返回
/// - `Some(char)`: 成功提取到注释中的第一个字符
/// - `None`: 没有注释或注释为空
///
/// ## 示例
/// ```rust,ignore
/// let ch = extract_char_from_comment("U+4E2D: zhōng  # 中");
/// assert_eq!(ch, Some('中'));
/// ```
#[allow(dead_code)]
pub fn extract_char_from_comment(line: &str) -> Option<char> {
    // 查找 '#' 注释标记
    if let Some(pos) = line.find('#') {
        // 提取 '#' 后面的内容并去除空白
        let comment = line[pos + 1..].trim();
        // 返回第一个字符
        comment.chars().next()
    } else {
        None
    }
}

// ============================================================================
// 单元测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试 pinyin-data 格式行解析
    #[test]
    fn test_parse_line() {
        let line = "U+4E2D: zhōng,zhòng  # 中";

        // 去除注释部分
        let main_part = line.split('#').next().unwrap().trim();
        assert_eq!(main_part, "U+4E2D: zhōng,zhòng");

        // 按冒号分割
        let parts: Vec<&str> = main_part.splitn(2, ':').collect();
        assert_eq!(parts[0].trim(), "U+4E2D");
        assert_eq!(parts[1].trim(), "zhōng,zhòng");
    }

    /// 测试注释中汉字提取
    #[test]
    fn test_extract_char() {
        assert_eq!(
            extract_char_from_comment("U+4E2D: zhōng  # 中"),
            Some('中')
        );
        assert_eq!(extract_char_from_comment("U+4E2D: zhōng"), None);
    }
}
