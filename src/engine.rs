//! # 拼音转换引擎核心实现
//!
//! 本模块实现了中文到拼音的转换引擎，是整个库的核心。
//!
//! ## 主要功能
//! - 支持四种拼音输出格式（纯字母、带声调、数字声调等）
//! - 基于词库的最长匹配分词算法
//! - 基于上下文的多音字智能消歧
//!
//! ## 设计原则
//! - 词语优先：通过词语词典进行最长匹配，确保常见词语读音正确
//! - 上下文消歧：对于孤立的多音字，通过前后文词语推断正确读音
//! - 默认兜底：无法消歧时使用字典中的第一个读音（通常是最常用读音）
//!
//! ## 使用示例
//! ```rust,ignore
//! let mut engine = Engine::new();
//! engine.load_char_pinyin_file("data/BasicCharacterPinyin.txt")?;
//! engine.load_word_pinyin_file("data/BasicWordPinyin.txt")?;
//! let result = engine.convert("中国人民银行", PinyinStyle::Tone, " ", true, false);
//! // result = "zhōng guó rén mín yín háng"
//! ```

use std::collections::HashMap;

use crate::data_loader::{self, LoadError};
use crate::tone;

// ============================================================================
// 错误类型定义
// ============================================================================

/// 引擎操作过程中可能发生的错误类型
///
/// 这些错误会在数据加载或转换过程中抛出，
/// 上层 C ABI 接口会将其映射为 SpStatus 状态码。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// 文件读取或 IO 操作失败
    /// 可能原因：文件不存在、权限不足、磁盘错误等
    IoError,

    /// UTF-8 编码解析失败
    /// 可能原因：文件不是有效的 UTF-8 编码
    Utf8Error,

    /// 数据格式解析失败
    /// 可能原因：文件内容不符合预期格式
    ParseError,
}

/// 实现从 LoadError 到 EngineError 的自动转换
///
/// 这允许使用 `?` 操作符自动进行错误类型转换
impl From<LoadError> for EngineError {
    fn from(e: LoadError) -> Self {
        match e {
            LoadError::Io(_) => EngineError::IoError,
            LoadError::Parse(_) => EngineError::ParseError,
        }
    }
}

// ============================================================================
// 拼音输出风格枚举
// ============================================================================

/// 拼音输出风格枚举
///
/// 定义了四种不同的拼音表示方式，满足不同应用场景的需求。
/// 这与 C ABI 层的 SpPinyinStyle 枚举一一对应。
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum PinyinStyle {
    /// 纯字母拼音，不带任何声调标记
    ///
    /// 适用场景：搜索索引、拼音排序、简化显示
    /// 示例输出: "zhong guo" (中国)
    #[default]
    Plain,

    /// 带声调符号的拼音（使用 Unicode 声调字符）
    ///
    /// 适用场景：教学软件、正式注音、学习工具
    /// 示例输出: "zhōng guó" (中国)
    Tone,

    /// 数字声调格式，声调数字紧跟在音节后
    ///
    /// 适用场景：输入法引擎、程序处理、ASCII 环境
    /// 示例输出: "zhong1 guo2" (中国)
    ToneNum,

    /// 数字声调末尾格式
    ///
    /// 功能与 ToneNum 相同，但语义更明确，
    /// 保留此枚举值是为了 API 兼容性和语义清晰。
    /// 示例输出: "zhong1 guo2" (中国)
    ToneNumEnd,
}

// ============================================================================
// 拼音转换引擎主结构体
// ============================================================================

/// 拼音转换引擎 - 整个库的核心结构
///
/// ## 概述
/// Engine 负责管理拼音词典数据并执行中文到拼音的转换。
/// 引擎采用词语优先的策略，结合上下文分析实现多音字消歧。
///
/// ## 内部数据结构
/// - `char_pinyin`: 单字拼音映射表，支持多音字（一字多音）
/// - `word_pinyin`: 词语拼音映射表，用于分词和多音字消歧
///
/// ## 转换流程
/// 1. **最长词语匹配**：从当前位置尝试匹配最长的词语
/// 2. **多音字消歧**：通过上下文词语窗口推断正确读音
/// 3. **默认读音兜底**：无法消歧时使用第一个候选读音
///
/// ## 线程安全
/// Engine 本身不是线程安全的。如需多线程使用，请：
/// - 为每个线程创建独立的 Engine 实例，或
/// - 使用 Mutex 等同步原语保护共享实例
#[derive(Default)]
pub struct Engine {
    /// 单字拼音映射表
    ///
    /// - Key: 汉字字符 (char)
    /// - Value: 该字的所有可能读音列表（带声调格式存储）
    ///
    /// 例如: '行' -> ["xíng", "háng", "hàng", "héng"]
    /// 注意: 列表中的第一个读音通常是最常用的读音
    char_pinyin: HashMap<char, Vec<String>>,

    /// 词语拼音映射表
    ///
    /// - Key: 词语字符串
    /// - Value: 各字对应的拼音音节列表（带声调格式存储）
    ///
    /// 例如: "银行" -> ["yín", "háng"]
    /// 注意: 词语词典是多音字消歧的核心数据，词库越丰富效果越好
    word_pinyin: HashMap<String, Vec<String>>,
}

impl Engine {
    /// 创建一个新的空引擎实例
    ///
    /// 新创建的引擎不包含任何拼音数据，需要通过 `load_*` 系列方法加载词典文件。
    /// 在调用 `convert()` 之前，至少需要加载单字拼音文件。
    ///
    /// ## 示例
    /// ```rust,ignore
    /// let mut engine = Engine::new();
    /// engine.load_char_pinyin_file("data/BasicCharacterPinyin.txt")?;
    /// ```
    pub fn new() -> Self {
        Self::default()
    }

    // ========================================================================
    // 数据加载方法
    // ========================================================================

    /// 加载单字拼音文件
    ///
    /// 文件格式为 pinyin-data 项目的标准格式：
    /// ```text
    /// U+4E2D: zhōng,zhòng  # 中
    /// U+56FD: guó  # 国
    /// ```
    ///
    /// 格式说明：
    /// - `U+XXXX`: Unicode 码点（十六进制）
    /// - 冒号后为拼音列表，逗号分隔，支持多音字
    /// - `#` 后为注释，通常是汉字本身
    ///
    /// ## 参数
    /// - `path`: 文件路径（支持相对路径和绝对路径）
    ///
    /// ## 返回
    /// - `Ok(())`: 加载成功
    /// - `Err(EngineError)`: 加载失败（文件不存在、格式错误等）
    ///
    /// ## 注意
    /// 多次调用此方法会合并数据，后加载的数据会覆盖先前的同字条目
    pub fn load_char_pinyin_file(&mut self, path: &str) -> Result<(), EngineError> {
        let map = data_loader::load_char_pinyin_file(path)?;
        // 使用 extend 合并数据，重复的 key 会被新值覆盖
        self.char_pinyin.extend(map);
        Ok(())
    }

    /// 加载词语拼音文件
    ///
    /// 文件格式为 phrase-pinyin-data 项目的标准格式：
    /// ```text
    /// 中国: zhōng guó
    /// 银行: yín háng
    /// 中国人民银行: zhōng guó rén mín yín háng
    /// ```
    ///
    /// 格式说明：
    /// - 冒号前为词语
    /// - 冒号后为空格分隔的拼音音节，与词语各字一一对应
    ///
    /// ## 重要性
    /// 词语词典是多音字消歧的核心数据源！
    /// - "银行"在词典中读作 "yín háng"，不会误读为 "yín xíng"
    /// - 词库越丰富，多音字识别越准确
    ///
    /// ## 参数
    /// - `path`: 文件路径
    ///
    /// ## 返回
    /// - `Ok(())`: 加载成功
    /// - `Err(EngineError)`: 加载失败
    pub fn load_word_pinyin_file(&mut self, path: &str) -> Result<(), EngineError> {
        let map = data_loader::load_word_pinyin_file(path)?;
        self.word_pinyin.extend(map);
        Ok(())
    }

    /// 加载 TSV 格式词典（兼容旧版格式）
    ///
    /// 文件格式：制表符分隔的词语和拼音
    /// ```text
    /// 中国	zhōng guó
    /// 银行	yín háng
    /// ```
    ///
    /// ## 参数
    /// - `path`: 文件路径
    ///
    /// ## 注意
    /// 此方法主要用于兼容旧版数据文件，新项目建议使用标准的冒号分隔格式
    pub fn load_phrase_dict_tsv(&mut self, path: &str) -> Result<(), EngineError> {
        // 读取整个文件内容
        let bytes = std::fs::read(path).map_err(|_| EngineError::IoError)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| EngineError::Utf8Error)?;

        // 逐行解析
        for line in text.lines() {
            let line = line.trim();
            // 跳过空行和注释行（以 # 开头）
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            // 按制表符分割：词语\t拼音
            let mut it = line.split('\t');
            let phrase = it.next().unwrap_or("").trim();
            let pinyin = it.next().unwrap_or("").trim();

            // 有效条目才添加
            if !phrase.is_empty() && !pinyin.is_empty() {
                self.add_phrase(phrase, pinyin)?;
            }
        }
        Ok(())
    }

    /// 加载多音字规则文件（已废弃，保留兼容接口）
    ///
    /// 新版本通过词库自动进行多音字消歧，不再需要单独的规则文件。
    /// 此方法保留仅为 API 兼容性，实际不执行任何操作。
    ///
    /// ## 历史
    /// 旧版本使用规则文件指定多音字在特定上下文中的读音，
    /// 但维护成本高且覆盖面有限。新版本改用词库驱动的消歧策略。
    pub fn load_polyphone_rules_tsv(&mut self, _path: &str) -> Result<(), EngineError> {
        // 新版本不再需要单独的规则文件
        // 多音字消歧已整合到 resolve_polyphone() 方法中
        Ok(())
    }

    // ========================================================================
    // 运行时数据添加方法
    // ========================================================================

    /// 手动添加或更新词语映射
    ///
    /// 适用于运行时动态扩展词库，或修正词典中的错误条目。
    /// 新添加的词语会立即生效，参与后续的转换。
    ///
    /// ## 参数
    /// - `phrase`: 词语（如 "银行"）
    /// - `pinyin_spaced`: 空格分隔的拼音（如 "yín háng"）
    ///
    /// ## 返回
    /// - `Ok(())`: 添加成功
    /// - `Err(ParseError)`: 参数无效（词语或拼音为空）
    ///
    /// ## 示例
    /// ```rust,ignore
    /// // 添加专业术语
    /// engine.add_phrase("程序员", "chéng xù yuán")?;
    /// // 修正读音
    /// engine.add_phrase("骑行", "qí xíng")?;
    /// ```
    pub fn add_phrase(&mut self, phrase: &str, pinyin_spaced: &str) -> Result<(), EngineError> {
        let phrase = phrase.trim();
        if phrase.is_empty() {
            return Err(EngineError::ParseError);
        }

        // 将空格分隔的拼音字符串拆分为音节向量
        let syllables: Vec<String> = pinyin_spaced
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();

        if syllables.is_empty() {
            return Err(EngineError::ParseError);
        }

        // 插入或更新词语映射
        self.word_pinyin.insert(phrase.to_string(), syllables);
        Ok(())
    }

    /// 手动添加或更新单字映射
    ///
    /// 用于运行时添加生僻字或自定义读音。
    ///
    /// ## 参数
    /// - `ch`: 汉字字符
    /// - `pinyins`: 该字的所有读音列表（可包含多个多音字读音）
    ///
    /// ## 示例
    /// ```rust,ignore
    /// // 添加多音字
    /// engine.add_char('行', &["xíng", "háng", "hàng", "héng"]);
    /// // 添加生僻字
    /// engine.add_char('龘', &["dá"]);
    /// ```
    #[allow(dead_code)]
    pub fn add_char(&mut self, ch: char, pinyins: &[&str]) {
        self.char_pinyin.insert(
            ch,
            pinyins.iter().map(|s| s.to_string()).collect(),
        );
    }

    // ========================================================================
    // 核心转换方法
    // ========================================================================

    /// 将中文文本转换为拼音 - 引擎的核心方法
    ///
    /// 此方法实现了完整的中文转拼音流程，包括分词、多音字消歧和格式化输出。
    ///
    /// ## 转换算法流程
    /// ```text
    /// ┌─────────────────────────────────────────────────────────┐
    /// │  输入: "中国人民银行欢迎您"                              │
    /// └─────────────────────────────────────────────────────────┘
    ///                          ↓
    /// ┌─────────────────────────────────────────────────────────┐
    /// │  步骤1: 词语最长匹配                                     │
    /// │  - 从当前位置尝试匹配最长词语（最多16字）                 │
    /// │  - 找到"中国人民银行" → 直接输出词典中的拼音              │
    /// └─────────────────────────────────────────────────────────┘
    ///                          ↓
    /// ┌─────────────────────────────────────────────────────────┐
    /// │  步骤2: 单字处理（无词语匹配时）                          │
    /// │  - 汉字: 查单字词典，多音字进行上下文消歧                 │
    /// │  - 非汉字: 根据 keep_non_hanzi 决定保留或丢弃            │
    /// └─────────────────────────────────────────────────────────┘
    ///                          ↓
    /// ┌─────────────────────────────────────────────────────────┐
    /// │  输出: "zhōng guó rén mín yín háng huān yíng nín"       │
    /// └─────────────────────────────────────────────────────────┘
    /// ```
    ///
    /// ## 参数
    /// - `input`: 输入的中文文本（UTF-8 编码）
    /// - `style`: 拼音输出风格（Plain/Tone/ToneNum/ToneNumEnd）
    /// - `separator`: 音节之间的分隔符（通常为空格 " "）
    /// - `keep_non_hanzi`: 是否保留非汉字字符
    ///   - true: 保留字母、数字、标点等
    ///   - false: 只输出汉字的拼音
    /// - `uppercase`: 是否将拼音转为大写
    ///
    /// ## 返回
    /// 转换后的拼音字符串
    ///
    /// ## 示例
    /// ```rust,ignore
    /// // 基本转换
    /// let result = engine.convert("中国", PinyinStyle::Tone, " ", true, false);
    /// assert_eq!(result, "zhōng guó");
    ///
    /// // 保留非汉字
    /// let result = engine.convert("Hello中国", PinyinStyle::Plain, " ", true, false);
    /// assert_eq!(result, "H e l l o zhong guo");
    ///
    /// // 过滤非汉字
    /// let result = engine.convert("Hello中国", PinyinStyle::Plain, " ", false, false);
    /// assert_eq!(result, "zhong guo");
    /// ```
    pub fn convert(
        &self,
        input: &str,
        style: PinyinStyle,
        separator: &str,
        keep_non_hanzi: bool,
        uppercase: bool,
    ) -> String {
        // 将输入字符串转换为字符数组，便于按索引随机访问
        let chars: Vec<char> = input.chars().collect();
        // 存储转换结果的各个部分（每个音节或字符一个元素）
        let mut out: Vec<String> = Vec::new();

        // 主循环：遍历所有字符
        let mut i = 0;
        while i < chars.len() {
            // ----------------------------------------------------------------
            // 步骤1: 尝试词语最长匹配
            // ----------------------------------------------------------------
            // 最长匹配策略：优先匹配更长的词语，确保词语边界正确
            // 例如对于"中国人"：
            // - 如果词典中有"中国人"，匹配整个词
            // - 否则可能匹配"中国"+"人"
            let mut best_match: Option<(usize, &Vec<String>)> = None;
            // 限制最大词语长度为16字（超长词语在中文中极为罕见）
            let max_len = (chars.len() - i).min(16);

            // 从长到短尝试匹配，找到第一个匹配就停止（最长匹配）
            for len in (2..=max_len).rev() {
                // 提取当前窗口的字符串
                let phrase: String = chars[i..i + len].iter().collect();
                // 在词语词典中查找
                if let Some(pinyins) = self.word_pinyin.get(&phrase) {
                    best_match = Some((len, pinyins));
                    break; // 找到最长匹配，立即停止搜索
                }
            }

            // 如果找到词语匹配，输出该词语的所有音节
            if let Some((len, pinyins)) = best_match {
                for py in pinyins {
                    out.push(format_pinyin(py, style, uppercase));
                }
                i += len; // 跳过已处理的字符
                continue; // 继续处理下一个位置
            }

            // ----------------------------------------------------------------
            // 步骤2: 单字符处理（没有词语匹配时）
            // ----------------------------------------------------------------
            let ch = chars[i];

            if is_cjk(ch) {
                // 当前字符是汉字
                if let Some(pinyins) = self.char_pinyin.get(&ch) {
                    // 在单字词典中找到该字
                    let resolved = if pinyins.len() > 1 {
                        // 这是一个多音字，需要进行消歧
                        // 通过分析上下文（前后4字窗口）来推断正确读音
                        self.resolve_polyphone(&chars, i, pinyins)
                    } else {
                        // 单音字：直接使用唯一读音
                        pinyins.first().map(|s| s.as_str())
                    };

                    if let Some(py) = resolved {
                        out.push(format_pinyin(py, style, uppercase));
                    } else {
                        // 无法获取拼音（理论上不应该发生），原样保留汉字
                        out.push(ch.to_string());
                    }
                } else {
                    // 字典中没有该字（可能是生僻字或新造字）
                    // 原样保留该字符
                    out.push(ch.to_string());
                }
            } else {
                // 当前字符不是汉字（字母、数字、标点、空格等）
                if keep_non_hanzi {
                    // 保留非汉字字符
                    out.push(ch.to_string());
                }
                // 如果 keep_non_hanzi 为 false，直接跳过该字符
            }

            i += 1; // 移动到下一个字符
        }

        // 用指定的分隔符连接所有结果部分
        out.join(separator)
    }

    // ========================================================================
    // 多音字消歧方法
    // ========================================================================

    /// 基于上下文的多音字消歧
    ///
    /// 当遇到多音字时，尝试通过查找包含该字的词语来确定其正确读音。
    /// 这是一种基于词典的消歧策略，效果取决于词库的覆盖面。
    ///
    /// ## 消歧算法
    /// ```text
    /// 原文: "我去银行取钱"
    /// 目标: 确定 "行" 的读音
    ///
    /// 步骤1: 构建上下文窗口（前后各4字）
    ///   窗口: "我去银行取钱" （实际只有这么长）
    ///
    /// 步骤2: 枚举所有包含 "行" 的子串
    ///   - "银行" ← 在词典中找到！
    ///   - 词典记录: "银行" → ["yín", "háng"]
    ///   - "行" 在词语中的位置是第2个字 → 取 "háng"
    ///
    /// 步骤3: 验证 "háng" 是否在候选读音中
    ///   - '行' 的候选: ["xíng", "háng", "hàng"]
    ///   - "háng" 匹配 → 返回 "háng"
    /// ```
    ///
    /// ## 参数
    /// - `chars`: 完整的输入字符数组
    /// - `pos`: 目标多音字在数组中的位置
    /// - `candidates`: 该字的所有候选读音列表
    ///
    /// ## 返回
    /// - 消歧后的正确读音
    /// - 如果消歧失败，返回第一个候选（默认读音）
    fn resolve_polyphone<'a>(
        &self,
        chars: &[char],
        pos: usize,
        candidates: &'a [String],
    ) -> Option<&'a str> {
        // 确定上下文搜索窗口的范围
        // saturating_sub 防止减法下溢（pos < 4 时从0开始）
        let start = pos.saturating_sub(4); // 向前最多取4字
        let end = (pos + 5).min(chars.len()); // 向后最多取4字（+1是当前字）

        // 枚举所有可能包含目标字的词语窗口
        // win_start: 窗口起始位置，从 start 到 pos（必须包含目标字）
        // win_end: 窗口结束位置，从 pos+1 到 end（必须包含目标字）
        for win_start in start..=pos {
            for win_end in (pos + 1)..=end {
                // 提取窗口内的字符组成词语字符串
                let phrase: String = chars[win_start..win_end].iter().collect();

                // 在词语词典中查找这个字符串
                if let Some(word_pinyins) = self.word_pinyin.get(&phrase) {
                    // 找到匹配的词语！
                    // 计算目标字在词语中的位置索引
                    let char_idx = pos - win_start;

                    // 确保索引有效（词语长度应与拼音数量匹配）
                    if char_idx < word_pinyins.len() {
                        let target_py = &word_pinyins[char_idx];

                        // 验证这个拼音是否在候选列表中
                        // （防止词典数据不一致导致返回非法读音）
                        for c in candidates {
                            if pinyin_matches(c, target_py) {
                                // 找到匹配的候选读音，返回
                                return Some(c.as_str());
                            }
                        }
                    }
                }
            }
        }

        // 所有窗口都没有匹配到词语，返回第一个候选作为默认读音
        // 词典中第一个读音通常是该字最常用的读音
        candidates.first().map(|s| s.as_str())
    }
}

// ============================================================================
// 辅助函数
// ============================================================================

/// 根据指定风格格式化单个拼音音节
///
/// 将内部存储的带声调拼音转换为用户请求的输出格式。
///
/// ## 参数
/// - `pinyin`: 输入拼音（内部存储格式：带 Unicode 声调符号）
/// - `style`: 目标输出风格
/// - `uppercase`: 是否转为大写
///
/// ## 返回
/// 格式化后的拼音字符串
///
/// ## 转换示例
/// | 输入      | 风格        | 输出      |
/// |-----------|-------------|-----------|
/// | "zhōng"   | Plain       | "zhong"   |
/// | "zhōng"   | Tone        | "zhōng"   |
/// | "zhōng"   | ToneNum     | "zhong1"  |
/// | "zhōng"   | ToneNumEnd  | "zhong1"  |
fn format_pinyin(pinyin: &str, style: PinyinStyle, uppercase: bool) -> String {
    let result = match style {
        // Plain: 移除所有声调符号，返回纯字母
        PinyinStyle::Plain => tone::remove_tone_marks(pinyin),
        // Tone: 保持原样（内部已是带声调格式）
        PinyinStyle::Tone => pinyin.to_string(),
        // ToneNum: 将声调符号转换为数字后缀
        PinyinStyle::ToneNum => tone::to_tone_number(pinyin),
        // ToneNumEnd: 与 ToneNum 相同
        PinyinStyle::ToneNumEnd => tone::to_tone_num_end(pinyin),
    };

    // 根据需要进行大小写转换
    if uppercase {
        result.to_uppercase()
    } else {
        result
    }
}

/// 比较两个拼音是否匹配（忽略声调格式差异）
///
/// 由于词典中的数据可能使用不同的声调表示格式存储，
/// 比较时需要先统一转换为纯字母格式再进行比较。
///
/// ## 参数
/// - `a`: 第一个拼音
/// - `b`: 第二个拼音
///
/// ## 返回
/// 如果两个拼音的基础字母相同（忽略声调和大小写），返回 true
///
/// ## 示例
/// ```rust,ignore
/// assert!(pinyin_matches("hàng", "háng")); // true (都是 hang)
/// assert!(pinyin_matches("ZHONG", "zhōng")); // true (忽略大小写)
/// assert!(!pinyin_matches("xing", "hang")); // false
/// ```
fn pinyin_matches(a: &str, b: &str) -> bool {
    // 移除声调标记，转换为纯字母
    let a_plain = tone::remove_tone_marks(a);
    let b_plain = tone::remove_tone_marks(b);
    // 忽略大小写比较
    a_plain.eq_ignore_ascii_case(&b_plain)
}

/// 判断字符是否为 CJK（中日韩）汉字
///
/// 此函数覆盖 Unicode 标准中定义的所有汉字区块，
/// 包括基本汉字和各扩展区。
///
/// ## Unicode 汉字区块说明
/// | 区块名称                | 范围                   | 字数    | 说明                    |
/// |------------------------|------------------------|---------|------------------------|
/// | 基本汉字               | U+4E00 - U+9FFF        | 20,992  | 最常用汉字             |
/// | 扩展 A 区              | U+3400 - U+4DBF        | 6,592   | 较少用汉字             |
/// | 扩展 B 区              | U+20000 - U+2A6DF      | 42,720  | 罕用汉字、古字         |
/// | 扩展 C 区              | U+2A700 - U+2B73F      | 4,153   | 历史文献用字           |
/// | 扩展 D 区              | U+2B740 - U+2B81F      | 222     | 历史文献用字           |
/// | 扩展 E 区              | U+2B820 - U+2CEAF      | 5,762   | 历史文献用字           |
/// | 扩展 F 区              | U+2CEB0 - U+2EBEF      | 7,473   | 历史文献用字           |
/// | 扩展 G 区              | U+30000 - U+3134F      | 4,939   | 2020年新增用字         |
/// | 兼容汉字               | U+F900 - U+FAFF        | 472     | 兼容性字符（韩国、日本）|
///
/// ## 参数
/// - `ch`: 要检查的字符
///
/// ## 返回
/// 如果是 CJK 汉字返回 true，否则返回 false
fn is_cjk(ch: char) -> bool {
    // 获取字符的 Unicode 码点
    let cp = ch as u32;
    // 使用 matches! 宏进行范围匹配
    matches!(cp,
        0x4E00..=0x9FFF |   // CJK Unified Ideographs（基本汉字）
        0x3400..=0x4DBF |   // CJK Unified Ideographs Extension A（扩展A区）
        0x20000..=0x2A6DF | // CJK Unified Ideographs Extension B（扩展B区）
        0x2A700..=0x2B73F | // CJK Unified Ideographs Extension C（扩展C区）
        0x2B740..=0x2B81F | // CJK Unified Ideographs Extension D（扩展D区）
        0x2B820..=0x2CEAF | // CJK Unified Ideographs Extension E（扩展E区）
        0x2CEB0..=0x2EBEF | // CJK Unified Ideographs Extension F（扩展F区）
        0x30000..=0x3134F | // CJK Unified Ideographs Extension G（扩展G区）
        0xF900..=0xFAFF     // CJK Compatibility Ideographs（兼容汉字）
    )
}
