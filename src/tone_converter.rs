//! # 声调转换模块
//!
//! 本模块实现拼音声调的各种转换操作，对应 C# 项目中的 `EnhancedPinyinConverter`。
//!
//! ## 功能概述
//! - Unicode 声调符号与数字声调之间的相互转换
//! - 移除声调标记生成纯字母拼音
//! - 提取拼音首字母
//! - 支持 ü (v) 的规范化处理
//!
//! ## 设计特点
//! - 使用静态 HashMap 避免重复初始化
//! - 内联优化关键函数
//! - 预分配 String 容量减少内存分配

use once_cell::sync::Lazy;
use std::collections::HashMap;

// ============================================================================
// 声调映射表（静态初始化）
// ============================================================================

/// 声调符号到 (基础字母, 声调号) 的映射
static TONE_MARK_TO_BASE: Lazy<HashMap<char, (&'static str, u8)>> = Lazy::new(|| {
    let mut m = HashMap::with_capacity(32);
    
    // 一声 (阴平，调值55)
    m.insert('ā', ("a", 1));
    m.insert('ē', ("e", 1));
    m.insert('ī', ("i", 1));
    m.insert('ō', ("o", 1));
    m.insert('ū', ("u", 1));
    m.insert('ǖ', ("v", 1));
    m.insert('ń', ("n", 1));
    m.insert('ḿ', ("m", 1));
    
    // 二声 (阳平，调值35)
    m.insert('á', ("a", 2));
    m.insert('é', ("e", 2));
    m.insert('í', ("i", 2));
    m.insert('ó', ("o", 2));
    m.insert('ú', ("u", 2));
    m.insert('ǘ', ("v", 2));
    
    // 三声 (上声，调值214)
    m.insert('ǎ', ("a", 3));
    m.insert('ě', ("e", 3));
    m.insert('ǐ', ("i", 3));
    m.insert('ǒ', ("o", 3));
    m.insert('ǔ', ("u", 3));
    m.insert('ǚ', ("v", 3));
    m.insert('ň', ("n", 3));
    
    // 四声 (去声，调值51)
    m.insert('à', ("a", 4));
    m.insert('è', ("e", 4));
    m.insert('ì', ("i", 4));
    m.insert('ò', ("o", 4));
    m.insert('ù', ("u", 4));
    m.insert('ǜ', ("v", 4));
    m.insert('ǹ', ("n", 4));
    
    m
});

/// (基础字母, 声调号) 到声调符号的反向映射
static BASE_TO_TONE_MARK: Lazy<HashMap<(&'static str, u8), char>> = Lazy::new(|| {
    let mut m = HashMap::with_capacity(32);
    for (&ch, &(base, tone)) in TONE_MARK_TO_BASE.iter() {
        m.insert((base, tone), ch);
    }
    m
});

/// 轻声常见词汇（用于判断是否为轻声）
static NEUTRAL_TONE_SYLLABLES: Lazy<std::collections::HashSet<&'static str>> = Lazy::new(|| {
    ["de", "le", "me", "ne", "ge", "zi", "zhe", "ma", "ba", "la", "a", "ya", "wa", "na"]
        .iter()
        .copied()
        .collect()
});

// ============================================================================
// 公共转换函数
// ============================================================================

/// 移除声调符号，返回纯字母拼音
///
/// ## 转换规则
/// - 带声调字符 → 对应基础字母 (ā→a, é→e)
/// - ü/Ü → v
/// - 其他字符保持不变
///
/// ## 示例
/// ```rust,ignore
/// assert_eq!(remove_tone_marks("zhōng guó"), "zhong guo");
/// assert_eq!(remove_tone_marks("lǜ"), "lv");
/// ```
pub fn remove_tone_marks(pinyin: &str) -> String {
    let mut result = String::with_capacity(pinyin.len());
    
    for c in pinyin.chars() {
        if let Some(&(base, _)) = TONE_MARK_TO_BASE.get(&c) {
            result.push_str(base);
        } else if c == 'ü' || c == 'Ü' {
            result.push('v');
        } else {
            result.push(c);
        }
    }
    
    result
}

/// 将带声调拼音转换为数字声调格式（单个音节）
///
/// ## 示例
/// ```rust,ignore
/// assert_eq!(to_tone_number("zhōng"), "zhong1");
/// assert_eq!(to_tone_number("guó"), "guo2");
/// assert_eq!(to_tone_number("de"), "de"); // 轻声无数字
/// ```
pub fn to_tone_number(syllable: &str) -> String {
    let mut result = String::with_capacity(syllable.len() + 1);
    let mut tone_num: u8 = 0;
    
    for c in syllable.chars() {
        if let Some(&(base, tone)) = TONE_MARK_TO_BASE.get(&c) {
            result.push_str(base);
            tone_num = tone;
        } else if c == 'ü' || c == 'Ü' {
            result.push('v');
        } else {
            result.push(c);
        }
    }
    
    // 有声调则追加数字
    if tone_num > 0 {
        result.push((b'0' + tone_num) as char);
    }
    
    result
}

/// 将带声调拼音转换为数字声调格式（处理多个音节）
///
/// ## 示例
/// ```rust,ignore
/// assert_eq!(to_tone_number_multi("zhōng guó"), "zhong1 guo2");
/// ```
pub fn to_tone_number_multi(pinyin: &str) -> String {
    if !pinyin.contains(' ') {
        return to_tone_number(pinyin);
    }
    
    pinyin
        .split(' ')
        .map(to_tone_number)
        .collect::<Vec<_>>()
        .join(" ")
}

/// 将数字声调拼音转换为带声调符号格式（单个音节）
///
/// ## 示例
/// ```rust,ignore
/// assert_eq!(to_tone_mark("zhong1"), "zhōng");
/// assert_eq!(to_tone_mark("guo2"), "guó");
/// ```
pub fn to_tone_mark(syllable: &str) -> String {
    // 检查末尾是否有数字
    let bytes = syllable.as_bytes();
    if bytes.is_empty() {
        return String::new();
    }
    
    let last = *bytes.last().unwrap();
    if !last.is_ascii_digit() || last == b'0' {
        // 无声调或轻声，直接返回（v→ü 的转换）
        return syllable.replace('v', "ü").replace('V', "Ü");
    }
    
    let tone = (last - b'0') as u8;
    let word = &syllable[..syllable.len() - 1];
    
    add_tone_mark_to_syllable(word, tone)
}

/// 将数字声调拼音转换为带声调符号格式（处理多个音节）
pub fn to_tone_mark_multi(pinyin: &str) -> String {
    if !pinyin.contains(' ') {
        return to_tone_mark(pinyin);
    }
    
    pinyin
        .split(' ')
        .map(to_tone_mark)
        .collect::<Vec<_>>()
        .join(" ")
}

/// 在音节上添加声调标记
///
/// ## 声调标注规则
/// 1. 有 a 或 e，标在 a 或 e 上
/// 2. 有 ou，标在 o 上
/// 3. 其他情况标在后一个元音上
fn add_tone_mark_to_syllable(syllable: &str, tone: u8) -> String {
    if tone < 1 || tone > 4 {
        return syllable.replace('v', "ü").replace('V', "Ü");
    }
    
    let syllable_lower = syllable.to_lowercase();
    let chars: Vec<char> = syllable.chars().collect();
    let chars_lower: Vec<char> = syllable_lower.chars().collect();
    
    // 查找应该标注声调的元音位置
    let vowel_pos = find_tone_vowel_position(&chars_lower);
    
    if let Some(pos) = vowel_pos {
        let mut result = String::with_capacity(syllable.len() + 2);
        
        for (i, &c) in chars.iter().enumerate() {
            if i == pos {
                // 获取基础元音
                let base_vowel = if chars_lower[i] == 'v' || chars_lower[i] == 'ü' {
                    "v"
                } else {
                    match chars_lower[i] {
                        'a' => "a",
                        'e' => "e",
                        'i' => "i",
                        'o' => "o",
                        'u' => "u",
                        _ => {
                            result.push(c);
                            continue;
                        }
                    }
                };
                
                // 查找对应的声调字符
                if let Some(&toned) = BASE_TO_TONE_MARK.get(&(base_vowel, tone)) {
                    // 保持原有大小写
                    if c.is_uppercase() {
                        result.push(toned.to_uppercase().next().unwrap_or(toned));
                    } else {
                        result.push(toned);
                    }
                } else {
                    result.push(c);
                }
            } else if c == 'v' {
                result.push('ü');
            } else if c == 'V' {
                result.push('Ü');
            } else {
                result.push(c);
            }
        }
        
        result
    } else {
        syllable.replace('v', "ü").replace('V', "Ü")
    }
}

/// 查找应该标注声调的元音位置
fn find_tone_vowel_position(chars: &[char]) -> Option<usize> {
    let vowels = ['a', 'o', 'e', 'i', 'u', 'v', 'ü'];
    
    // 规则1: 找 a 或 e
    for (i, &c) in chars.iter().enumerate() {
        if c == 'a' || c == 'e' {
            return Some(i);
        }
    }
    
    // 规则2: 找 ou，标在 o 上
    for i in 0..chars.len().saturating_sub(1) {
        if chars[i] == 'o' && chars[i + 1] == 'u' {
            return Some(i);
        }
    }
    
    // 规则3: 找最后一个元音
    let mut last_vowel_pos = None;
    for (i, &c) in chars.iter().enumerate() {
        if vowels.contains(&c) {
            last_vowel_pos = Some(i);
        }
    }
    
    last_vowel_pos
}

/// 获取拼音的首字母
///
/// ## 示例
/// ```rust,ignore
/// assert_eq!(get_first_letters("zhōng guó"), "zg");
/// assert_eq!(get_first_letters("zhong1 guo2"), "zg");
/// ```
pub fn get_first_letters(pinyin: &str) -> String {
    let without_tone = remove_tone_marks(pinyin);
    
    without_tone
        .split_whitespace()
        .filter_map(|s| s.chars().next())
        .collect()
}

/// 获取拼音的首字母（带分隔符）
pub fn get_first_letters_with_separator(pinyin: &str, separator: &str) -> String {
    let without_tone = remove_tone_marks(pinyin);
    
    without_tone
        .split_whitespace()
        .filter_map(|s| s.chars().next())
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(separator)
}

/// 首字母大写
pub fn capitalize(pinyin: &str) -> String {
    if pinyin.is_empty() {
        return String::new();
    }
    
    let mut chars = pinyin.chars();
    let first = chars.next().unwrap().to_uppercase().to_string();
    first + chars.as_str()
}

/// 每个音节首字母大写
pub fn capitalize_each(pinyin: &str) -> String {
    pinyin
        .split(' ')
        .map(capitalize)
        .collect::<Vec<_>>()
        .join(" ")
}

/// 检查是否为轻声音节
#[inline]
pub fn is_neutral_tone(syllable: &str) -> bool {
    let plain = remove_tone_marks(syllable).to_lowercase();
    NEUTRAL_TONE_SYLLABLES.contains(plain.as_str())
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_remove_tone_marks() {
        assert_eq!(remove_tone_marks("zhōng"), "zhong");
        assert_eq!(remove_tone_marks("guó"), "guo");
        assert_eq!(remove_tone_marks("nǐ"), "ni");
        assert_eq!(remove_tone_marks("hǎo"), "hao");
        assert_eq!(remove_tone_marks("lǜ"), "lv");
        assert_eq!(remove_tone_marks("zhōng guó"), "zhong guo");
        assert_eq!(remove_tone_marks("hello"), "hello");
    }
    
    #[test]
    fn test_to_tone_number() {
        assert_eq!(to_tone_number("zhōng"), "zhong1");
        assert_eq!(to_tone_number("guó"), "guo2");
        assert_eq!(to_tone_number("nǐ"), "ni3");
        assert_eq!(to_tone_number("hǎo"), "hao3");
        assert_eq!(to_tone_number("shì"), "shi4");
        assert_eq!(to_tone_number("de"), "de"); // 轻声
        assert_eq!(to_tone_number("lǜ"), "lv4");
    }
    
    #[test]
    fn test_to_tone_number_multi() {
        assert_eq!(to_tone_number_multi("zhōng guó"), "zhong1 guo2");
        assert_eq!(to_tone_number_multi("nǐ hǎo"), "ni3 hao3");
    }
    
    #[test]
    fn test_to_tone_mark() {
        assert_eq!(to_tone_mark("zhong1"), "zhōng");
        assert_eq!(to_tone_mark("guo2"), "guó");
        assert_eq!(to_tone_mark("ni3"), "nǐ");
        assert_eq!(to_tone_mark("hao3"), "hǎo");
        assert_eq!(to_tone_mark("shi4"), "shì");
        assert_eq!(to_tone_mark("lv4"), "lǜ");
    }
    
    #[test]
    fn test_to_tone_mark_multi() {
        assert_eq!(to_tone_mark_multi("zhong1 guo2"), "zhōng guó");
        assert_eq!(to_tone_mark_multi("ni3 hao3"), "nǐ hǎo");
    }
    
    #[test]
    fn test_get_first_letters() {
        assert_eq!(get_first_letters("zhōng guó"), "zg");
        assert_eq!(get_first_letters("zhong1 guo2"), "zg");
        assert_eq!(get_first_letters("nǐ hǎo"), "nh");
    }
    
    #[test]
    fn test_capitalize() {
        assert_eq!(capitalize("zhōng"), "Zhōng");
        assert_eq!(capitalize_each("zhōng guó"), "Zhōng Guó");
    }
}
