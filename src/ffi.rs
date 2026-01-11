//! # C API 接口模块
//!
//! 本模块提供 C 语言兼容的 FFI 接口，用于其他语言调用拼音库。
//!
//! ## 设计原则
//! - 所有函数使用 `extern "C"` 调用约定
//! - 错误通过返回码传递，不使用异常
//! - 内存管理遵循"谁分配谁释放"原则
//! - 字符串使用 UTF-8 编码的 C 字符串

use crate::database::{self, PinyinDatabase};
use crate::pinyin_engine::PinyinEngine;
use crate::types::{ConvertOptions, PinyinFormat};
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::ptr;
use std::sync::Mutex;

use once_cell::sync::Lazy;

// ============================================================================
// 状态码
// ============================================================================

/// API 状态码
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SpStatus {
    /// 成功
    Ok = 0,
    /// 空指针错误
    NullPtr = 1,
    /// UTF-8 编码错误
    Utf8Error = 2,
    /// 内存分配错误
    AllocError = 3,
    /// 无效选项
    InvalidOption = 4,
    /// IO 错误
    IoError = 5,
    /// 解析错误
    ParseError = 6,
    /// 未初始化
    NotInitialized = 7,
}

/// 拼音格式（C API）
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SpPinyinFormat {
    /// 带声调符号
    WithToneMark = 0,
    /// 不带声调
    WithoutTone = 1,
    /// 数字声调
    WithToneNumber = 2,
    /// 仅首字母
    FirstLetter = 3,
}

impl From<SpPinyinFormat> for PinyinFormat {
    fn from(f: SpPinyinFormat) -> Self {
        match f {
            SpPinyinFormat::WithToneMark => PinyinFormat::WithToneMark,
            SpPinyinFormat::WithoutTone => PinyinFormat::WithoutTone,
            SpPinyinFormat::WithToneNumber => PinyinFormat::WithToneNumber,
            SpPinyinFormat::FirstLetter => PinyinFormat::FirstLetter,
        }
    }
}

// ============================================================================
// 转换选项
// ============================================================================

/// 拼音转换选项（C API）
#[repr(C)]
#[derive(Debug, Clone)]
pub struct SpConvertOptions {
    /// 拼音格式
    pub format: SpPinyinFormat,
    /// 分隔符（UTF-8 C 字符串，NULL 表示空格）
    pub separator: *const c_char,
    /// 是否保留非汉字字符 (0/1)
    pub keep_non_chinese: u8,
    /// 是否使用词语分词 (0/1)
    pub use_word_segmentation: u8,
    /// 最大词语长度
    pub max_word_length: c_int,
    /// 是否转为大写 (0/1)
    pub uppercase: u8,
    /// 保留字段
    pub _reserved: [u8; 4],
}

impl Default for SpConvertOptions {
    fn default() -> Self {
        Self {
            format: SpPinyinFormat::WithToneMark,
            separator: ptr::null(),
            keep_non_chinese: 1,
            use_word_segmentation: 1,
            max_word_length: 8,
            uppercase: 0,
            _reserved: [0; 4],
        }
    }
}

impl SpConvertOptions {
    /// 转换为内部选项类型
    unsafe fn to_internal(&self) -> ConvertOptions {
        let separator = if self.separator.is_null() {
            " ".to_string()
        } else {
            CStr::from_ptr(self.separator)
                .to_str()
                .unwrap_or(" ")
                .to_string()
        };

        ConvertOptions {
            format: self.format.into(),
            separator,
            keep_non_chinese: self.keep_non_chinese != 0,
            use_word_segmentation: self.use_word_segmentation != 0,
            max_word_length: self.max_word_length.max(2) as usize,
            uppercase: self.uppercase != 0,
        }
    }
}

// ============================================================================
// 引擎句柄
// ============================================================================

/// 引擎句柄（不透明类型）
pub struct SpEngine {
    database: PinyinDatabase,
}

// ============================================================================
// 全局默认引擎
// ============================================================================

/// 全局默认引擎（懒加载）
static GLOBAL_ENGINE: Lazy<Mutex<Option<PinyinDatabase>>> = Lazy::new(|| {
    #[cfg(feature = "embedded-data")]
    {
        let db = database::get_default_database().clone();
        Mutex::new(Some(db))
    }
    #[cfg(not(feature = "embedded-data"))]
    {
        Mutex::new(None)
    }
});

// ============================================================================
// 全局 API
// ============================================================================

/// 初始化全局引擎（使用内嵌数据）
///
/// 如果启用了 `embedded-data` 特性，此函数会自动加载内嵌数据。
/// 可以多次调用，只有第一次有效。
///
/// ## 返回值
/// - `SP_STATUS_OK`: 成功
/// - `SP_STATUS_NOT_INITIALIZED`: 数据未内嵌
#[unsafe(no_mangle)]
pub extern "C" fn sp_init() -> SpStatus {
    #[cfg(feature = "embedded-data")]
    {
        SpStatus::Ok
    }
    #[cfg(not(feature = "embedded-data"))]
    {
        SpStatus::NotInitialized
    }
}

/// 从文件初始化全局引擎
///
/// ## 参数
/// - `char_file`: 单字拼音文件路径（UTF-8）
/// - `word_file`: 词语拼音文件路径（UTF-8）
///
/// ## 返回值
/// - `SP_STATUS_OK`: 成功
/// - `SP_STATUS_NULL_PTR`: 参数为空
/// - `SP_STATUS_IO_ERROR`: 文件读取失败
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sp_init_from_files(
    char_file: *const c_char,
    word_file: *const c_char,
) -> SpStatus {
    if char_file.is_null() || word_file.is_null() {
        return SpStatus::NullPtr;
    }

    let char_path = match CStr::from_ptr(char_file).to_str() {
        Ok(s) => s,
        Err(_) => return SpStatus::Utf8Error,
    };

    let word_path = match CStr::from_ptr(word_file).to_str() {
        Ok(s) => s,
        Err(_) => return SpStatus::Utf8Error,
    };

    match database::build_database_from_txt(char_path, word_path) {
        Ok(db) => {
            let mut guard = GLOBAL_ENGINE.lock().unwrap();
            *guard = Some(db);
            SpStatus::Ok
        }
        Err(_) => SpStatus::IoError,
    }
}

/// 将文本转换为拼音（使用全局引擎）
///
/// ## 参数
/// - `text`: 输入文本（UTF-8）
/// - `options`: 转换选项（可为 NULL 使用默认值）
/// - `result`: 输出结果指针
///
/// ## 返回值
/// - `SP_STATUS_OK`: 成功
/// - `SP_STATUS_NULL_PTR`: 参数为空
/// - `SP_STATUS_NOT_INITIALIZED`: 引擎未初始化
///
/// ## 注意
/// 调用者需要使用 `sp_string_free` 释放结果字符串
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sp_convert(
    text: *const c_char,
    options: *const SpConvertOptions,
    result: *mut *mut c_char,
) -> SpStatus {
    if text.is_null() || result.is_null() {
        return SpStatus::NullPtr;
    }

    let guard = GLOBAL_ENGINE.lock().unwrap();
    let db = match guard.as_ref() {
        Some(db) => db,
        None => return SpStatus::NotInitialized,
    };

    let input = match CStr::from_ptr(text).to_str() {
        Ok(s) => s,
        Err(_) => return SpStatus::Utf8Error,
    };

    let opts = if options.is_null() {
        ConvertOptions::default()
    } else {
        (*options).to_internal()
    };

    let engine = PinyinEngine::new(db);
    let output = engine.convert(input, &opts);

    match CString::new(output) {
        Ok(cstr) => {
            *result = cstr.into_raw();
            SpStatus::Ok
        }
        Err(_) => SpStatus::AllocError,
    }
}

/// 获取文本首字母（使用全局引擎）
///
/// ## 参数
/// - `text`: 输入文本（UTF-8）
/// - `separator`: 分隔符（可为 NULL 表示无分隔符）
/// - `result`: 输出结果指针
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sp_get_first_letters(
    text: *const c_char,
    separator: *const c_char,
    result: *mut *mut c_char,
) -> SpStatus {
    if text.is_null() || result.is_null() {
        return SpStatus::NullPtr;
    }

    let guard = GLOBAL_ENGINE.lock().unwrap();
    let db = match guard.as_ref() {
        Some(db) => db,
        None => return SpStatus::NotInitialized,
    };

    let input = match CStr::from_ptr(text).to_str() {
        Ok(s) => s,
        Err(_) => return SpStatus::Utf8Error,
    };

    let sep = if separator.is_null() {
        ""
    } else {
        match CStr::from_ptr(separator).to_str() {
            Ok(s) => s,
            Err(_) => return SpStatus::Utf8Error,
        }
    };

    let engine = PinyinEngine::new(db);
    let output = engine.get_first_letters(input, sep);

    match CString::new(output) {
        Ok(cstr) => {
            *result = cstr.into_raw();
            SpStatus::Ok
        }
        Err(_) => SpStatus::AllocError,
    }
}

// ============================================================================
// 实例化 API
// ============================================================================

/// 创建新的引擎实例
///
/// ## 返回值
/// 引擎句柄，失败返回 NULL
#[unsafe(no_mangle)]
pub extern "C" fn sp_engine_new() -> *mut SpEngine {
    let engine = Box::new(SpEngine {
        database: PinyinDatabase::new(),
    });
    Box::into_raw(engine)
}

/// 从文件创建引擎实例
///
/// ## 参数
/// - `char_file`: 单字拼音文件路径
/// - `word_file`: 词语拼音文件路径
///
/// ## 返回值
/// 引擎句柄，失败返回 NULL
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sp_engine_new_from_files(
    char_file: *const c_char,
    word_file: *const c_char,
) -> *mut SpEngine {
    if char_file.is_null() || word_file.is_null() {
        return ptr::null_mut();
    }

    let char_path = match CStr::from_ptr(char_file).to_str() {
        Ok(s) => s,
        Err(_) => return ptr::null_mut(),
    };

    let word_path = match CStr::from_ptr(word_file).to_str() {
        Ok(s) => s,
        Err(_) => return ptr::null_mut(),
    };

    match database::build_database_from_txt(char_path, word_path) {
        Ok(db) => {
            let engine = Box::new(SpEngine { database: db });
            Box::into_raw(engine)
        }
        Err(_) => ptr::null_mut(),
    }
}

/// 使用引擎实例转换文本
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sp_engine_convert(
    engine: *const SpEngine,
    text: *const c_char,
    options: *const SpConvertOptions,
    result: *mut *mut c_char,
) -> SpStatus {
    if engine.is_null() || text.is_null() || result.is_null() {
        return SpStatus::NullPtr;
    }

    let engine_ref = &*engine;
    let input = match CStr::from_ptr(text).to_str() {
        Ok(s) => s,
        Err(_) => return SpStatus::Utf8Error,
    };

    let opts = if options.is_null() {
        ConvertOptions::default()
    } else {
        (*options).to_internal()
    };

    let pinyin_engine = PinyinEngine::new(&engine_ref.database);
    let output = pinyin_engine.convert(input, &opts);

    match CString::new(output) {
        Ok(cstr) => {
            *result = cstr.into_raw();
            SpStatus::Ok
        }
        Err(_) => SpStatus::AllocError,
    }
}

/// 释放引擎实例
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sp_engine_free(engine: *mut SpEngine) {
    if !engine.is_null() {
        drop(Box::from_raw(engine));
    }
}

/// 获取引擎统计信息
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sp_engine_get_stats(
    engine: *const SpEngine,
    char_count: *mut c_int,
    word_count: *mut c_int,
    max_word_length: *mut c_int,
) -> SpStatus {
    if engine.is_null() {
        return SpStatus::NullPtr;
    }

    let engine_ref = &*engine;
    let stats = engine_ref.database.stats();

    if !char_count.is_null() {
        *char_count = stats.char_count as c_int;
    }
    if !word_count.is_null() {
        *word_count = stats.word_count as c_int;
    }
    if !max_word_length.is_null() {
        *max_word_length = stats.max_word_length as c_int;
    }

    SpStatus::Ok
}

// ============================================================================
// 内存管理
// ============================================================================

/// 释放由 API 分配的字符串
///
/// ## 参数
/// - `s`: 由 `sp_convert` 等函数返回的字符串
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sp_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

// ============================================================================
// 工具函数
// ============================================================================

/// 获取库版本号
#[unsafe(no_mangle)]
pub extern "C" fn sp_version() -> *const c_char {
    static VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");
    VERSION.as_ptr() as *const c_char
}

/// 检查字符是否为中文
#[unsafe(no_mangle)]
pub extern "C" fn sp_is_chinese(c: u32) -> c_int {
    match char::from_u32(c) {
        Some(ch) if crate::types::chinese::is_chinese(ch) => 1,
        _ => 0,
    }
}

/// 统计文本中的中文字符数
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sp_count_chinese(text: *const c_char) -> c_int {
    if text.is_null() {
        return 0;
    }

    match CStr::from_ptr(text).to_str() {
        Ok(s) => crate::types::chinese::count_chinese(s) as c_int,
        Err(_) => 0,
    }
}

// ============================================================================
// 默认选项构造函数
// ============================================================================

/// 创建默认转换选项
#[unsafe(no_mangle)]
pub extern "C" fn sp_options_default() -> SpConvertOptions {
    SpConvertOptions::default()
}

/// 创建带声调格式选项
#[unsafe(no_mangle)]
pub extern "C" fn sp_options_with_tone_mark() -> SpConvertOptions {
    SpConvertOptions {
        format: SpPinyinFormat::WithToneMark,
        ..Default::default()
    }
}

/// 创建不带声调格式选项
#[unsafe(no_mangle)]
pub extern "C" fn sp_options_without_tone() -> SpConvertOptions {
    SpConvertOptions {
        format: SpPinyinFormat::WithoutTone,
        ..Default::default()
    }
}

/// 创建数字声调格式选项
#[unsafe(no_mangle)]
pub extern "C" fn sp_options_with_tone_number() -> SpConvertOptions {
    SpConvertOptions {
        format: SpPinyinFormat::WithToneNumber,
        ..Default::default()
    }
}

/// 创建首字母格式选项
#[unsafe(no_mangle)]
pub extern "C" fn sp_options_first_letter() -> SpConvertOptions {
    SpConvertOptions {
        format: SpPinyinFormat::FirstLetter,
        separator: ptr::null(),
        keep_non_chinese: 0,
        use_word_segmentation: 0,
        ..Default::default()
    }
}

// ============================================================================
// 批量转换 API
// ============================================================================

/// 批量转换选项（C API）
#[repr(C)]
#[derive(Debug, Clone)]
pub struct SpBatchOptions {
    /// 基本转换选项
    pub convert: SpConvertOptions,
    /// 是否启用去重优化 (0/1)
    pub dedupe: u8,
    /// 保留字段
    pub _reserved: [u8; 7],
}

impl Default for SpBatchOptions {
    fn default() -> Self {
        Self {
            convert: SpConvertOptions::default(),
            dedupe: 0,
            _reserved: [0; 7],
        }
    }
}

/// 批量转换结果（C API）
#[repr(C)]
pub struct SpBatchResult {
    /// 结果数组（每个元素是一个 C 字符串）
    pub results: *mut *mut c_char,
    /// 结果数量
    pub count: usize,
    /// 处理的总字符数
    pub total_chars: usize,
    /// 状态码
    pub status: SpStatus,
}

/// 创建默认批量选项
#[unsafe(no_mangle)]
pub extern "C" fn sp_batch_options_default() -> SpBatchOptions {
    SpBatchOptions::default()
}

/// 批量转换文本为拼音（多线程并行）
///
/// ## 参数
/// - `texts`: 输入文本数组（UTF-8 C 字符串数组）
/// - `count`: 文本数量
/// - `options`: 批量转换选项（可为 NULL 使用默认值）
/// - `result`: 输出结果结构体指针
///
/// ## 返回值
/// - `SP_STATUS_OK`: 成功
/// - `SP_STATUS_NULL_PTR`: 参数为空
/// - `SP_STATUS_NOT_INITIALIZED`: 引擎未初始化
///
/// ## 注意
/// 调用者需要使用 `sp_batch_result_free` 释放结果
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sp_convert_batch(
    texts: *const *const c_char,
    count: usize,
    options: *const SpBatchOptions,
    result: *mut SpBatchResult,
) -> SpStatus {
    use rayon::prelude::*;
    
    if texts.is_null() || result.is_null() || count == 0 {
        return SpStatus::NullPtr;
    }

    let guard = GLOBAL_ENGINE.lock().unwrap();
    let db = match guard.as_ref() {
        Some(db) => db,
        None => return SpStatus::NotInitialized,
    };

    // 解析输入字符串
    let mut inputs: Vec<&str> = Vec::with_capacity(count);
    for i in 0..count {
        let text_ptr = *texts.add(i);
        if text_ptr.is_null() {
            return SpStatus::NullPtr;
        }
        match CStr::from_ptr(text_ptr).to_str() {
            Ok(s) => inputs.push(s),
            Err(_) => return SpStatus::Utf8Error,
        }
    }

    // 解析选项
    let opts = if options.is_null() {
        ConvertOptions::default()
    } else {
        (*options).convert.to_internal()
    };
    
    let dedupe = if options.is_null() { false } else { (*options).dedupe != 0 };

    // 计算总字符数
    let total_chars: usize = inputs.iter().map(|s| s.len()).sum();

    // 并行转换
    let outputs: Vec<String> = if dedupe && count > 100 {
        use std::collections::HashMap;
        let unique: std::collections::HashSet<&str> = inputs.iter().copied().collect();
        
        let cache: HashMap<&str, String> = unique
            .par_iter()
            .map(|&s| {
                let engine = PinyinEngine::new(db);
                (s, engine.convert(s, &opts))
            })
            .collect();
        
        inputs.iter().map(|s| cache[s].clone()).collect()
    } else {
        inputs
            .par_iter()
            .map(|text| {
                let engine = PinyinEngine::new(db);
                engine.convert(text, &opts)
            })
            .collect()
    };

    // 分配结果数组
    let results_array = match std::alloc::Layout::array::<*mut c_char>(count) {
        Ok(layout) => std::alloc::alloc(layout) as *mut *mut c_char,
        Err(_) => return SpStatus::AllocError,
    };

    if results_array.is_null() {
        return SpStatus::AllocError;
    }

    // 填充结果
    for (i, output) in outputs.into_iter().enumerate() {
        match CString::new(output) {
            Ok(cstr) => {
                *results_array.add(i) = cstr.into_raw();
            }
            Err(_) => {
                // 清理已分配的字符串
                for j in 0..i {
                    let _ = CString::from_raw(*results_array.add(j));
                }
                std::alloc::dealloc(
                    results_array as *mut u8,
                    std::alloc::Layout::array::<*mut c_char>(count).unwrap(),
                );
                return SpStatus::AllocError;
            }
        }
    }

    // 设置结果
    (*result).results = results_array;
    (*result).count = count;
    (*result).total_chars = total_chars;
    (*result).status = SpStatus::Ok;

    SpStatus::Ok
}

/// 释放批量转换结果
///
/// ## 参数
/// - `result`: 批量转换结果指针
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sp_batch_result_free(result: *mut SpBatchResult) {
    if result.is_null() {
        return;
    }

    let res = &*result;
    if !res.results.is_null() && res.count > 0 {
        // 释放每个字符串
        for i in 0..res.count {
            let str_ptr = *res.results.add(i);
            if !str_ptr.is_null() {
                let _ = CString::from_raw(str_ptr);
            }
        }
        
        // 释放数组
        if let Ok(layout) = std::alloc::Layout::array::<*mut c_char>(res.count) {
            std::alloc::dealloc(res.results as *mut u8, layout);
        }
    }

    // 重置结果
    (*result).results = ptr::null_mut();
    (*result).count = 0;
    (*result).total_chars = 0;
}

/// 获取当前并行线程数
#[unsafe(no_mangle)]
pub extern "C" fn sp_get_parallelism() -> c_int {
    rayon::current_num_threads() as c_int
}
