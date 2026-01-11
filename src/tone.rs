//! # 声调处理模块
//!
//! 本模块负责拼音声调的各种转换操作，是引擎输出格式化的核心组件。
//!
//! ## 功能概述
//! - Unicode 声调符号与数字声调之间的相互转换
//! - 移除声调标记生成纯字母拼音
//! - 支持 ü (v) 的规范化处理
//!
//! ## 声调表示格式
//! | 格式名称     | 示例      | 说明                           |
//! |-------------|-----------|-------------------------------|
//! | 声调符号     | zhōng     | Unicode 声调字符，适合显示      |
//! | 数字声调     | zhong1    | ASCII 数字表示，适合程序处理    |
//! | 纯字母       | zhong     | 无声调，适合搜索索引            |
//!
//! ## 汉语四声
//! | 声调 | 符号示例 | 数字 | 调值 | 描述     |
//! |------|---------|------|------|---------|
//! | 一声 | ā       | 1    | 55   | 高平调   |
//! | 二声 | á       | 2    | 35   | 升调     |
//! | 三声 | ǎ       | 3    | 214  | 曲折调   |
//! | 四声 | à       | 4    | 51   | 降调     |
//! | 轻声 | a       | 0/无 | -    | 轻读     |

use std::collections::HashMap;
use std::sync::OnceLock;

// ============================================================================
// 声调映射表
// ============================================================================

/// 获取声调符号到基础字母的映射表
///
/// 这个映射表将带声调的 Unicode 字符映射到：
/// - 对应的基础字母（无声调形式）
/// - 声调号（1-4）
///
/// ## 实现说明
/// 使用 OnceLock 实现懒初始化的单例模式，确保：
/// - 映射表只构建一次
/// - 多线程安全访问
/// - 零运行时开销（初始化后）
///
/// ## 返回
/// 静态引用的 HashMap，键为带声调字符，值为 (基础字母, 声调号) 元组
fn tone_mark_map() -> &'static HashMap<char, (&'static str, u8)> {
    // 使用 OnceLock 保证线程安全的懒初始化
    static MAP: OnceLock<HashMap<char, (&'static str, u8)>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = HashMap::new();

        // 一声 (阴平，调值55，高平调) —————————————————
        m.insert('ā', ("a", 1));  // ā -> a + 一声
        m.insert('ē', ("e", 1));  // ē -> e + 一声
        m.insert('ī', ("i", 1));  // ī -> i + 一声
        m.insert('ō', ("o", 1));  // ō -> o + 一声
        m.insert('ū', ("u", 1));  // ū -> u + 一声
        m.insert('ǖ', ("v", 1));  // ǖ -> v + 一声 (ü 用 v 表示)
        m.insert('ń', ("n", 1));  // ń -> n + 一声 (嗯)
        m.insert('ḿ', ("m", 1));  // ḿ -> m + 一声 (嘸)

        // 二声 (阳平，调值35，升调) ——————————————————
        m.insert('á', ("a", 2));  // á -> a + 二声
        m.insert('é', ("e", 2));  // é -> e + 二声
        m.insert('í', ("i", 2));  // í -> i + 二声
        m.insert('ó', ("o", 2));  // ó -> o + 二声
        m.insert('ú', ("u", 2));  // ú -> u + 二声
        m.insert('ǘ', ("v", 2));  // ǘ -> v + 二声

        // 三声 (上声，调值214，曲折调) —————————————————
        m.insert('ǎ', ("a", 3));  // ǎ -> a + 三声
        m.insert('ě', ("e", 3));  // ě -> e + 三声
        m.insert('ǐ', ("i", 3));  // ǐ -> i + 三声
        m.insert('ǒ', ("o", 3));  // ǒ -> o + 三声
        m.insert('ǔ', ("u", 3));  // ǔ -> u + 三声
        m.insert('ǚ', ("v", 3));  // ǚ -> v + 三声
        m.insert('ň', ("n", 3));  // ň -> n + 三声 (嗯)

        // 四声 (去声，调值51，降调) ——————————————————
        m.insert('à', ("a", 4));  // à -> a + 四声
        m.insert('è', ("e", 4));  // è -> e + 四声
        m.insert('ì', ("i", 4));  // ì -> i + 四声
        m.insert('ò', ("o", 4));  // ò -> o + 四声
        m.insert('ù', ("u", 4));  // ù -> u + 四声
        m.insert('ǜ', ("v", 4));  // ǜ -> v + 四声
        m.insert('ǹ', ("n", 4));  // ǹ -> n + 四声 (嗯)

        m
    })
}

/// 获取基础字母+声调号到声调符号的反向映射表
///
/// 这是 tone_mark_map 的反向映射，用于将数字声调格式转换为声调符号格式。
///
/// ## 实现说明
/// 通过遍历 tone_mark_map 自动生成反向映射，确保两个映射表数据一致。
///
/// ## 返回
/// 静态引用的 HashMap，键为 (基础字母, 声调号) 元组，值为带声调的 Unicode 字符
fn tone_number_to_mark_map() -> &'static HashMap<(&'static str, u8), char> {
    static MAP: OnceLock<HashMap<(&'static str, u8), char>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = HashMap::new();
        // 遍历正向映射表，构建反向映射
        for (&ch, &(base, tone)) in tone_mark_map().iter() {
            m.insert((base, tone), ch);
        }
        m
    })
}

// ============================================================================
// 公共转换函数
// ============================================================================

/// 移除声调符号，返回纯字母拼音
///
/// 将带声调的拼音转换为纯字母形式，同时将 ü 统一转换为 v。
///
/// ## 参数
/// - `pinyin`: 带声调的拼音字符串
///
/// ## 返回
/// 纯字母拼音字符串
///
/// ## 转换规则
/// - 带声调字符 → 对应基础字母 (ā→a, é→e, ǐ→i, ò→o, ù→u, ǖ→v)
/// - ü/Ü → v (统一表示)
/// - 其他字符保持不变
///
/// ## 示例
/// ```rust,ignore
/// assert_eq!(remove_tone_marks("zhōng"), "zhong");
/// assert_eq!(remove_tone_marks("lǜ"), "lv");
/// assert_eq!(remove_tone_marks("pin"), "pin"); // 无声调则不变
/// ```
pub fn remove_tone_marks(pinyin: &str) -> String {
    let map = tone_mark_map();
    pinyin.chars().map(|c| {
        if let Some(&(base, _)) = map.get(&c) {
            // 带声调字符：提取基础字母
            base.chars().next().unwrap()
        } else if c == 'ü' || c == 'Ü' {
            // ü 统一转换为 v (拼音输入法惯例)
            'v'
        } else {
            // 其他字符保持不变
            c
        }
    }).collect()
}

/// 将带声调拼音转换为数字声调格式
///
/// 声调数字追加在音节末尾，1-4 分别表示四声。
///
/// ## 参数
/// - `syllable`: 带声调符号的拼音音节
///
/// ## 返回
/// 数字声调格式的拼音 (如 "pin1", "guo2")
///
/// ## 转换规则
/// - 提取声调符号对应的声调号
/// - 将声调符号替换为基础字母
/// - 在末尾追加声调数字
/// - 轻声（无声调符号）不追加数字
///
/// ## 示例
/// ```rust,ignore
/// assert_eq!(to_tone_number("pīn"), "pin1");
/// assert_eq!(to_tone_number("guó"), "guo2");
/// assert_eq!(to_tone_number("nǐ"), "ni3");
/// assert_eq!(to_tone_number("shì"), "shi4");
/// assert_eq!(to_tone_number("de"), "de"); // 轻声无数字
/// ```
pub fn to_tone_number(syllable: &str) -> String {
    let map = tone_mark_map();
    // 预分配足够容量（原长度 + 1 个数字）
    let mut result = String::with_capacity(syllable.len() + 1);
    let mut tone_num: u8 = 0; // 记录找到的声调号

    // 遍历每个字符
    for c in syllable.chars() {
        if let Some(&(base, tone)) = map.get(&c) {
            // 这是一个带声调字符
            result.push_str(base); // 添加基础字母
            tone_num = tone;        // 记录声调号
        } else if c == 'ü' || c == 'Ü' {
            // ü 转换为 v
            result.push('v');
        } else {
            // 普通字符直接添加
            result.push(c);
        }
    }

    // 如果找到了声调（1-4），追加到末尾
    if tone_num > 0 {
        result.push((b'0' + tone_num) as char);
    }
    result
}

/// 将数字声调格式转换为带声调符号的拼音
///
/// 识别音节末尾的数字 (1-4)，并在正确的元音位置添加声调符号。
///
/// ## 参数
/// - `syllable`: 数字声调格式的拼音音节 (如 "pin1", "guo2")
///
/// ## 返回
/// 带声调符号的拼音 (如 "pīn", "guó")
///
/// ## 声调标注规则（汉语拼音正词法）
/// 声调符号标注在主元音上，优先级如下：
/// 1. 有 a、o、e 时，标在 a、o、e 上
/// 2. 有 iu 组合时，标在后一个元音上 (liú, guì)
/// 3. 有 ui 组合时，标在后一个元音上 (huí, duì)
/// 4. 其他情况标在第一个元音上
///
/// ## 示例
/// ```rust,ignore
/// assert_eq!(to_tone_mark("pin1"), "pīn");
/// assert_eq!(to_tone_mark("guo2"), "guó");
/// assert_eq!(to_tone_mark("liu2"), "liú");  // iu 标后
/// assert_eq!(to_tone_mark("gui4"), "guì");  // ui 标后
/// assert_eq!(to_tone_mark("de"), "de");     // 无数字不变
/// ```
pub fn to_tone_mark(syllable: &str) -> String {
    // 检查末尾是否有声调数字
    let bytes = syllable.as_bytes();
    if bytes.is_empty() {
        return String::new();
    }

    let last = *bytes.last().unwrap();
    // 声调数字范围: '1' - '4'，'0' 表示轻声（通常不处理）
    if !(b'1'..=b'4').contains(&last) {
        // 没有有效的声调数字，原样返回
        return syllable.to_string();
    }

    // 提取声调号和基础音节
    let tone_num = last - b'0';
    let base_part = &syllable[..syllable.len() - 1];

    // 在基础音节上添加声调符号
    add_tone_mark_to_syllable(base_part, tone_num)
}

/// 在拼音音节的正确位置添加声调符号
///
/// 这是一个内部函数，实现声调符号的精确定位和添加。
///
/// ## 参数
/// - `syllable`: 不带声调的纯字母音节
/// - `tone`: 声调号 (1-4)
///
/// ## 返回
/// 带声调符号的拼音音节
///
/// ## 实现细节
/// 1. 将音节转为小写以统一处理
/// 2. 按优先级查找应该标注的元音位置
/// 3. 在该位置替换为带声调的字符
/// 4. 保持原始大小写
fn add_tone_mark_to_syllable(syllable: &str, tone: u8) -> String {
    // 参数验证
    if syllable.is_empty() || !(1..=4).contains(&tone) {
        return syllable.to_string();
    }

    let map = tone_number_to_mark_map();

    // 元音优先级列表（按标注优先级排序）
    // 注意: v 代表 ü
    let vowels = ['a', 'o', 'e', 'i', 'u', 'v'];

    // 转为小写以便统一查找
    let lower = syllable.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();

    // 确定声调符号应标注的位置
    let mut mark_idx: Option<usize> = None;

    // 特殊规则: iu 组合，标在 u 上（后一个）
    if let Some(pos) = lower.find("iu") {
        mark_idx = Some(pos + 1);
    }
    // 特殊规则: ui 组合，标在 i 上（后一个）
    else if let Some(pos) = lower.find("ui") {
        mark_idx = Some(pos + 1);
    }
    // 一般规则: 按元音优先级查找
    else {
        for v in vowels {
            if let Some(pos) = chars.iter().position(|&c| c == v) {
                mark_idx = Some(pos);
                break;
            }
        }
    }

    // 如果找到了应标注的位置
    if let Some(idx) = mark_idx {
        let base_char = chars[idx];
        // 确定基础字母字符串（用于查找映射表）
        let base_str = if base_char == 'ü' {
            "v"
        } else {
            &lower[idx..idx + base_char.len_utf8()][..1]
        };

        // 在映射表中查找对应的带声调字符
        if let Some(&toned) = map.get(&(base_str, tone)) {
            // 构建结果字符串，保持原始大小写
            let orig_chars: Vec<char> = syllable.chars().collect();
            let mut result = String::with_capacity(syllable.len());

            for (i, &c) in orig_chars.iter().enumerate() {
                if i == idx {
                    // 在标注位置替换为带声调字符
                    // 如果原字符是大写，声调字符也转为大写
                    if c.is_uppercase() {
                        result.extend(toned.to_uppercase());
                    } else {
                        result.push(toned);
                    }
                } else {
                    // 其他位置保持原字符
                    result.push(c);
                }
            }
            return result;
        }
    }

    // 未能添加声调符号，返回原音节
    syllable.to_string()
}

/// 将拼音转换为数字声调末尾格式
///
/// 此函数与 to_tone_number 功能相同，但会先检查输入是否已经是数字声调格式。
/// 如果输入已经是数字声调格式，则直接返回。
///
/// ## 参数
/// - `syllable`: 拼音音节（可以是任意格式）
///
/// ## 返回
/// 数字声调格式的拼音
///
/// ## 示例
/// ```rust,ignore
/// assert_eq!(to_tone_num_end("pīn"), "pin1");    // 声调符号 -> 数字
/// assert_eq!(to_tone_num_end("pin1"), "pin1");   // 已是数字格式，不变
/// assert_eq!(to_tone_num_end("pin"), "pin");     // 无声调，不变
/// ```
pub fn to_tone_num_end(syllable: &str) -> String {
    // 首先检查是否已经是数字声调格式
    let bytes = syllable.as_bytes();
    if !bytes.is_empty() {
        let last = *bytes.last().unwrap();
        // 如果末尾已经是数字 0-4，说明已是数字声调格式
        if (b'0'..=b'4').contains(&last) {
            return syllable.to_string();
        }
    }
    // 否则，从声调符号格式转换为数字格式
    to_tone_number(syllable)
}

// ============================================================================
// 单元测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试移除声调标记功能
    #[test]
    fn test_remove_tone() {
        assert_eq!(remove_tone_marks("pīn"), "pin");
        assert_eq!(remove_tone_marks("yīn"), "yin");
        assert_eq!(remove_tone_marks("zhōng"), "zhong");
        assert_eq!(remove_tone_marks("lǜ"), "lv");  // ǜ -> v
    }

    /// 测试声调符号转数字格式
    #[test]
    fn test_to_tone_number() {
        assert_eq!(to_tone_number("pīn"), "pin1");
        assert_eq!(to_tone_number("yīn"), "yin1");
        assert_eq!(to_tone_number("guó"), "guo2");
        assert_eq!(to_tone_number("nǐ"), "ni3");
        assert_eq!(to_tone_number("shì"), "shi4");
    }

    /// 测试数字格式转声调符号
    #[test]
    fn test_to_tone_mark() {
        assert_eq!(to_tone_mark("pin1"), "pīn");
        assert_eq!(to_tone_mark("guo2"), "guó");
        assert_eq!(to_tone_mark("zhong1"), "zhōng");
        assert_eq!(to_tone_mark("liu2"), "liú");  // iu 组合
        assert_eq!(to_tone_mark("gui4"), "guì");  // ui 组合
    }
}
