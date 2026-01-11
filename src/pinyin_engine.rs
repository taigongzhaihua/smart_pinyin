//! # 拼音转换引擎
//!
//! 本模块实现了完整的中文转拼音引擎，参照 C# 项目的 `PinyinService` 和 `PinyinTextProcessor`。
//!
//! ## 核心功能
//! - 词语优先的最长匹配分词
//! - 基于上下文的多音字智能消歧
//! - 支持四种拼音输出格式
//! - 高效的批量处理
//!
//! ## 设计理念
//! 1. 词语优先：通过词语词典进行最长匹配，确保常见词语读音正确
//! 2. 上下文消歧：对于孤立的多音字，通过前后文词语推断正确读音
//! 3. 默认兜底：无法消歧时使用字典中的第一个读音（通常是最常用读音）

use crate::database::PinyinDatabase;
use crate::tone_converter;
use crate::types::{chinese, ConvertOptions, PinyinFormat};
use std::collections::HashMap;

// ============================================================================
// 辅助函数：运行时格式转换
// ============================================================================

/// 将带声调拼音转换为指定格式
///
/// 数据库只存储带声调拼音（如 "zhōng guó"），其他格式在运行时计算
#[inline]
fn convert_pinyin_format(with_tone_mark: &str, format: PinyinFormat) -> String {
    match format {
        PinyinFormat::WithToneMark => with_tone_mark.to_string(),
        PinyinFormat::WithoutTone => tone_converter::remove_tone_marks(with_tone_mark),
        PinyinFormat::WithToneNumber => tone_converter::to_tone_number_multi(with_tone_mark),
        PinyinFormat::FirstLetter => tone_converter::get_first_letters(with_tone_mark),
    }
}

// ============================================================================
// 拼音转换引擎
// ============================================================================

/// 拼音转换引擎 - 核心转换逻辑
///
/// ## 使用示例
/// ```rust,ignore
/// let engine = PinyinEngine::new(&database);
/// let result = engine.convert("中国人民银行", &ConvertOptions::default());
/// assert_eq!(result, "zhōng guó rén mín yín háng");
/// ```
pub struct PinyinEngine<'a> {
    /// 拼音数据库引用
    db: &'a PinyinDatabase,
}

impl<'a> PinyinEngine<'a> {
    /// 创建新的引擎实例
    pub fn new(db: &'a PinyinDatabase) -> Self {
        Self { db }
    }

    /// 将中文文本转换为拼音
    ///
    /// ## 参数
    /// - `text`: 输入的中文文本
    /// - `options`: 转换选项
    ///
    /// ## 返回
    /// 转换后的拼音字符串
    pub fn convert(&self, text: &str, options: &ConvertOptions) -> String {
        if text.is_empty() {
            return String::new();
        }

        let chars: Vec<char> = text.chars().collect();
        let mut result = Vec::with_capacity(chars.len());
        let mut i = 0;
        let mut need_separator = false; // 用于丢弃非中文时标记需要分隔

        while i < chars.len() {
            let c = chars[i];

            if chinese::is_chinese(c) {
                // 如果之前跳过了非中文字符，添加分隔标记
                if need_separator && !result.is_empty() {
                    result.push("\x00".to_string()); // 特殊标记，表示需要分隔
                    need_separator = false;
                }

                // 尝试词语最长匹配
                if options.use_word_segmentation {
                    if let Some((word_pinyin, word_len)) = 
                        self.try_match_word(&chars, i, options.max_word_length, options.format) 
                    {
                        result.push(word_pinyin);
                        i += word_len;
                        continue;
                    }
                }

                // 单字处理（可能需要多音字消歧）
                let pinyin = if options.use_word_segmentation {
                    self.resolve_polyphone(&chars, i, options.format)
                } else {
                    self.get_char_pinyin_default(c, options.format)
                };
                result.push(pinyin);
                i += 1;
            } else {
                // 非汉字字符：收集连续的非中文字符作为一个整体
                if options.keep_non_chinese {
                    let start = i;
                    while i < chars.len() && !chinese::is_chinese(chars[i]) {
                        i += 1;
                    }
                    let non_chinese: String = chars[start..i].iter().collect();
                    result.push(non_chinese);
                } else {
                    // 丢弃非中文时，标记后面需要分隔
                    need_separator = true;
                    i += 1;
                }
            }
        }

        // 后处理：应用分隔符和大小写
        let joined = self.join_pinyin_result(&result, &options.separator, options.keep_non_chinese);
        
        if options.uppercase {
            joined.to_uppercase()
        } else {
            joined
        }
    }

    /// 尝试最长词语匹配
    ///
    /// 从当前位置开始，尝试匹配最长的词语
    fn try_match_word(
        &self,
        chars: &[char],
        start: usize,
        max_len: usize,
        format: PinyinFormat,
    ) -> Option<(String, usize)> {
        let remaining = chars.len() - start;
        let max_check = std::cmp::min(max_len, remaining);

        // 从最长开始尝试
        for len in (2..=max_check).rev() {
            let word: String = chars[start..start + len].iter().collect();
            
            if let Some(with_tone) = self.db.get_word_pinyin_with_tone(&word) {
                let converted = convert_pinyin_format(with_tone, format);
                return Some((converted, len));
            }
        }

        None
    }

    /// 多音字消歧 - 基于上下文推断正确读音
    ///
    /// ## 消歧策略
    /// 1. 检查前后文组成的词语是否在词典中
    /// 2. 如果找到匹配词语，使用词语中对应位置的拼音
    /// 3. 如果没找到，使用第一个（最常用）读音
    fn resolve_polyphone(&self, chars: &[char], pos: usize, format: PinyinFormat) -> String {
        let c = chars[pos];

        // 先检查是否为多音字
        let entry = match self.db.get_char(c) {
            Some(e) if e.is_polyphone() => e,
            Some(e) => {
                // 非多音字，直接返回第一个读音
                if let Some(with_tone) = e.first_with_tone() {
                    return convert_pinyin_format(with_tone, format);
                }
                return "?".to_string();
            }
            None => return c.to_string(), // 未知字符
        };

        // 尝试通过上下文词语消歧
        let max_context = std::cmp::min(8, self.db.max_word_length);

        // 尝试不同的上下文窗口
        for context_len in (2..=max_context).rev() {
            // 向前扩展
            for offset in 0..context_len {
                if pos < offset {
                    continue;
                }
                let start = pos - offset;
                let end = start + context_len;
                
                if end > chars.len() {
                    continue;
                }

                // 检查这个窗口是否全是中文
                if !chars[start..end].iter().all(|&c| chinese::is_chinese(c)) {
                    continue;
                }

                let word: String = chars[start..end].iter().collect();
                
                // 使用带声调的拼音进行查询
                if let Some(word_pinyin_with_tone) = self.db.get_word_pinyin_with_tone(&word) {
                    // 从词语拼音中提取当前字的拼音（先用带声调的，再转换格式）
                    let syllables: Vec<&str> = word_pinyin_with_tone.split_whitespace().collect();
                    let char_index = offset;
                    
                    if char_index < syllables.len() {
                        return convert_pinyin_format(syllables[char_index], format);
                    }
                }
            }
        }

        // 未找到上下文匹配，使用默认（第一个）读音
        if let Some(with_tone) = entry.first_with_tone() {
            convert_pinyin_format(with_tone, format)
        } else {
            "?".to_string()
        }
    }

    /// 获取单字的默认拼音（第一个读音）
    fn get_char_pinyin_default(&self, c: char, format: PinyinFormat) -> String {
        if let Some(with_tone) = self.db.get_char_first_pinyin_with_tone(c) {
            convert_pinyin_format(with_tone, format)
        } else {
            "?".to_string()
        }
    }

    /// 连接拼音结果
    ///
    /// 智能处理中文拼音和非中文字符之间的分隔
    fn join_pinyin_result(&self, parts: &[String], separator: &str, keep_non_chinese: bool) -> String {
        if parts.is_empty() {
            return String::new();
        }

        let mut result = String::with_capacity(parts.len() * 5);
        let mut force_separator = false; // 强制下一个添加分隔符

        for (i, part) in parts.iter().enumerate() {
            if part.is_empty() {
                continue;
            }

            // 检查是否是特殊分隔标记
            if part == "\x00" {
                force_separator = true;
                continue;
            }

            // 判断当前部分是否是纯拼音（包括空格分隔的多音节拼音）
            let is_pinyin = part.chars().all(|c| c.is_ascii_alphabetic() || c == 'ü' || is_tone_mark(c) || c == ' ');

            if i > 0 && !result.is_empty() {
                // 强制分隔（丢弃非中文字符后）
                if force_separator && is_pinyin {
                    result.push_str(separator);
                    force_separator = false;
                    result.push_str(part);
                    continue;
                }
                force_separator = false;

                let prev_char = result.chars().last().unwrap();
                let curr_first = part.chars().next().unwrap();
                
                // 如果前面或当前已经是空白，跳过添加分隔符
                if prev_char.is_whitespace() || curr_first.is_whitespace() {
                    result.push_str(part);
                    continue;
                }

                // 判断前一个部分的性质
                let prev_is_letter_or_tone = prev_char.is_ascii_alphabetic() || is_tone_mark(prev_char);
                let prev_is_alphanumeric = prev_char.is_ascii_alphanumeric() || is_tone_mark(prev_char);
                let curr_is_alphanumeric = curr_first.is_ascii_alphanumeric();
                
                if is_pinyin && prev_is_letter_or_tone {
                    // 拼音接拼音，用分隔符
                    result.push_str(separator);
                } else if is_pinyin && !prev_is_letter_or_tone && keep_non_chinese {
                    // 非字母后面跟拼音，检查是否需要空格
                    // 数字后面跟拼音需要空格
                    if prev_char.is_ascii_digit() {
                        result.push(' ');
                    } else if !is_cjk_punctuation(prev_char) && !prev_char.is_ascii_punctuation() {
                        result.push(' ');
                    }
                } else if !is_pinyin && prev_is_alphanumeric && keep_non_chinese {
                    // 拼音/数字后面跟非拼音非数字，检查是否需要空格
                    if !is_cjk_punctuation(curr_first) && !curr_first.is_ascii_punctuation() && curr_is_alphanumeric {
                        result.push(' ');
                    }
                }
            }

            result.push_str(part);
        }

        result
    }

    /// 获取单个汉字的所有拼音（运行时转换格式）
    pub fn get_char_pinyins(&self, c: char, format: PinyinFormat) -> Option<Vec<String>> {
        self.db.get_char_pinyins_with_tone(c).map(|pinyins| {
            pinyins.iter().map(|p| convert_pinyin_format(p, format)).collect()
        })
    }

    /// 批量获取多个汉字的拼音
    pub fn get_chars_pinyin_batch(
        &self,
        chars: &[char],
        format: PinyinFormat,
    ) -> HashMap<char, Vec<String>> {
        let mut result = HashMap::with_capacity(chars.len());
        
        for &c in chars {
            if let Some(pinyins) = self.get_char_pinyins(c, format) {
                result.insert(c, pinyins);
            }
        }
        
        result
    }

    /// 获取文本的首字母
    pub fn get_first_letters(&self, text: &str, separator: &str) -> String {
        let options = ConvertOptions {
            format: PinyinFormat::FirstLetter,
            separator: separator.to_string(),
            keep_non_chinese: false,
            use_word_segmentation: false,
            ..Default::default()
        };
        
        self.convert(text, &options)
    }

    /// 检查字符是否为多音字
    pub fn is_polyphone(&self, c: char) -> bool {
        self.db
            .get_char(c)
            .map_or(false, |e| e.is_polyphone())
    }

    /// 获取数据库统计信息
    pub fn stats(&self) -> crate::database::DatabaseStats {
        self.db.stats()
    }
}

/// 检查是否为声调符号
#[inline]
fn is_tone_mark(c: char) -> bool {
    matches!(
        c,
        'ā' | 'á' | 'ǎ' | 'à' |
        'ē' | 'é' | 'ě' | 'è' |
        'ī' | 'í' | 'ǐ' | 'ì' |
        'ō' | 'ó' | 'ǒ' | 'ò' |
        'ū' | 'ú' | 'ǔ' | 'ù' |
        'ǖ' | 'ǘ' | 'ǚ' | 'ǜ' |
        'ń' | 'ň' | 'ǹ' | 'ḿ'
    )
}

/// 检查是否为中日韩标点符号
#[inline]
fn is_cjk_punctuation(c: char) -> bool {
    matches!(
        c,
        '，' | '。' | '！' | '？' | '；' | '：' | '\u{201C}' | '\u{201D}' | '\u{2018}' | '\u{2019}' |
        '（' | '）' | '【' | '】' | '《' | '》' | '、' | '…' | '—' | '～' |
        '｛' | '｝' | '［' | '］' | '〈' | '〉' | '「' | '」' | '『' | '』'
    )
}

// ============================================================================
// 便捷函数
// ============================================================================

/// 快速转换文本为拼音（使用默认数据库）
#[cfg(feature = "embedded-data")]
pub fn convert(text: &str, format: PinyinFormat) -> String {
    let db = crate::database::get_default_database();
    let engine = PinyinEngine::new(db);
    let options = ConvertOptions {
        format,
        ..Default::default()
    };
    engine.convert(text, &options)
}

/// 快速获取文本首字母
#[cfg(feature = "embedded-data")]
pub fn get_first_letters(text: &str) -> String {
    let db = crate::database::get_default_database();
    let engine = PinyinEngine::new(db);
    engine.get_first_letters(text, "")
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::PinyinDatabase;
    use crate::types::{CharPinyinEntry, WordPinyinEntry};

    fn create_test_database() -> PinyinDatabase {
        let mut db = PinyinDatabase::new();

        // 添加测试数据 - 单字（精简格式：只存储带声调拼音）
        let mut zhong = CharPinyinEntry::new('中' as u32);
        zhong.with_tone_mark = vec!["zhōng".to_string(), "zhòng".to_string()];
        db.char_map.insert('中', zhong);

        let mut guo = CharPinyinEntry::new('国' as u32);
        guo.with_tone_mark = vec!["guó".to_string()];
        db.char_map.insert('国', guo);

        let mut hang = CharPinyinEntry::new('行' as u32);
        hang.with_tone_mark = vec!["xíng".to_string(), "háng".to_string()];
        db.char_map.insert('行', hang);

        let mut yin = CharPinyinEntry::new('银' as u32);
        yin.with_tone_mark = vec!["yín".to_string()];
        db.char_map.insert('银', yin);

        // 添加测试数据 - 词语（精简格式：只存储带声调拼音）
        db.word_map.insert("中国".to_string(), WordPinyinEntry::new("zhōng guó".to_string()));
        db.word_map.insert("银行".to_string(), WordPinyinEntry::new("yín háng".to_string()));

        db.max_word_length = 2;
        db
    }

    #[test]
    fn test_basic_conversion() {
        let db = create_test_database();
        let engine = PinyinEngine::new(&db);

        let result = engine.convert("中国", &ConvertOptions::default());
        assert_eq!(result, "zhōng guó");
    }

    #[test]
    fn test_polyphone_disambiguation() {
        let db = create_test_database();
        let engine = PinyinEngine::new(&db);

        // "银行"应该读作 "yín háng" 而不是 "yín xíng"
        let result = engine.convert("银行", &ConvertOptions::default());
        assert_eq!(result, "yín háng");
    }

    #[test]
    fn test_different_formats() {
        let db = create_test_database();
        let engine = PinyinEngine::new(&db);

        // 带声调
        let result = engine.convert("中国", &ConvertOptions::with_tone_mark());
        assert_eq!(result, "zhōng guó");

        // 不带声调
        let result = engine.convert("中国", &ConvertOptions::without_tone());
        assert_eq!(result, "zhong guo");

        // 数字声调
        let result = engine.convert("中国", &ConvertOptions::with_tone_number());
        assert_eq!(result, "zhong1 guo2");

        // 首字母
        let result = engine.convert("中国", &ConvertOptions::first_letter());
        assert_eq!(result, "zg");
    }

    #[test]
    fn test_keep_non_chinese() {
        let db = create_test_database();
        let engine = PinyinEngine::new(&db);

        let mut options = ConvertOptions::default();
        options.keep_non_chinese = true;

        // 保留非中文
        // let result = engine.convert("Hello中国", &options);
        // 注意：这个测试需要更多字符数据

        options.keep_non_chinese = false;
        let result = engine.convert("中国", &options);
        assert_eq!(result, "zhōng guó");
    }

    #[test]
    fn test_first_letters() {
        let db = create_test_database();
        let engine = PinyinEngine::new(&db);

        let result = engine.get_first_letters("中国", "");
        assert_eq!(result, "zg");
    }

    #[test]
    fn test_is_polyphone() {
        let db = create_test_database();
        let engine = PinyinEngine::new(&db);

        assert!(engine.is_polyphone('中')); // 中 是多音字
        assert!(engine.is_polyphone('行')); // 行 是多音字
        assert!(!engine.is_polyphone('国')); // 国 不是多音字
    }
    
    #[test]
    fn test_runtime_format_conversion() {
        // 测试运行时格式转换函数
        assert_eq!(convert_pinyin_format("zhōng guó", PinyinFormat::WithToneMark), "zhōng guó");
        assert_eq!(convert_pinyin_format("zhōng guó", PinyinFormat::WithoutTone), "zhong guo");
        assert_eq!(convert_pinyin_format("zhōng guó", PinyinFormat::WithToneNumber), "zhong1 guo2");
        assert_eq!(convert_pinyin_format("zhōng guó", PinyinFormat::FirstLetter), "zg");
    }
}
