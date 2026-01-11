/**
 * @file smart_pinyin.h
 * @brief Smart Pinyin C API - 高性能中文拼音转换库
 * @version 0.2.0
 * 
 * ## 概述
 * 本库提供高效的中文到拼音转换功能，支持多种输出格式和智能多音字消歧。
 * 
 * ## 功能特性
 * - 四种拼音格式：带声调、不带声调、数字声调、首字母
 * - 基于词库的最长匹配分词
 * - 基于上下文的多音字智能消歧
 * - 预编译二进制数据，毫秒级启动
 * 
 * ## 使用示例
 * ```c
 * #include "smart_pinyin.h"
 * 
 * int main() {
 *     // 方式1：使用全局 API（推荐简单场景）
 *     sp_init();
 *     
 *     char* result = NULL;
 *     SpConvertOptions opts = sp_options_default();
 *     
 *     if (sp_convert("中国", &opts, &result) == SP_STATUS_OK) {
 *         printf("%s\n", result);  // zhōng guó
 *         sp_string_free(result);
 *     }
 *     
 *     // 方式2：使用引擎实例（推荐复杂场景）
 *     SpEngine* engine = sp_engine_new_from_files(
 *         "data/BasicCharacterPinyin.txt",
 *         "data/BasicWordPinyin.txt"
 *     );
 *     
 *     if (engine) {
 *         opts.format = SP_FORMAT_WITHOUT_TONE;
 *         if (sp_engine_convert(engine, "银行", &opts, &result) == SP_STATUS_OK) {
 *             printf("%s\n", result);  // yin hang
 *             sp_string_free(result);
 *         }
 *         sp_engine_free(engine);
 *     }
 *     
 *     return 0;
 * }
 * ```
 */

#ifndef SMART_PINYIN_H
#define SMART_PINYIN_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ============================================================================
 * 状态码
 * ============================================================================ */

/**
 * @brief API 状态码枚举
 */
typedef enum SpStatus {
    SP_STATUS_OK = 0,              /**< 成功 */
    SP_STATUS_NULL_PTR = 1,        /**< 空指针错误 */
    SP_STATUS_UTF8_ERROR = 2,      /**< UTF-8 编码错误 */
    SP_STATUS_ALLOC_ERROR = 3,     /**< 内存分配错误 */
    SP_STATUS_INVALID_OPTION = 4,  /**< 无效选项 */
    SP_STATUS_IO_ERROR = 5,        /**< IO 错误 */
    SP_STATUS_PARSE_ERROR = 6,     /**< 解析错误 */
    SP_STATUS_NOT_INITIALIZED = 7  /**< 未初始化 */
} SpStatus;

/* ============================================================================
 * 拼音格式
 * ============================================================================ */

/**
 * @brief 拼音输出格式枚举
 */
typedef enum SpPinyinFormat {
    SP_FORMAT_WITH_TONE_MARK = 0,  /**< 带声调符号: zhōng guó */
    SP_FORMAT_WITHOUT_TONE = 1,    /**< 不带声调: zhong guo */
    SP_FORMAT_WITH_TONE_NUMBER = 2,/**< 数字声调: zhong1 guo2 */
    SP_FORMAT_FIRST_LETTER = 3     /**< 仅首字母: zg */
} SpPinyinFormat;

/* ============================================================================
 * 转换选项
 * ============================================================================ */

/**
 * @brief 拼音转换选项结构体
 * 
 * 使用 sp_options_default() 等函数创建预配置的选项，
 * 或者手动初始化各字段。
 */
typedef struct SpConvertOptions {
    SpPinyinFormat format;      /**< 拼音格式 */
    const char* separator;      /**< 分隔符（NULL 表示空格） */
    uint8_t keep_non_chinese;   /**< 是否保留非汉字字符 (0/1) */
    uint8_t use_word_segmentation; /**< 是否使用词语分词 (0/1) */
    int32_t max_word_length;    /**< 最大词语长度 */
    uint8_t uppercase;          /**< 是否转为大写 (0/1) */
    uint8_t _reserved[4];       /**< 保留字段 */
} SpConvertOptions;

/* ============================================================================
 * 引擎句柄
 * ============================================================================ */

/**
 * @brief 引擎不透明句柄类型
 */
typedef struct SpEngine SpEngine;

/* ============================================================================
 * 全局 API
 * ============================================================================ */

/**
 * @brief 初始化全局引擎（使用内嵌数据）
 * 
 * 如果库编译时包含了内嵌数据，此函数立即返回成功。
 * 否则需要使用 sp_init_from_files() 加载数据文件。
 * 
 * @return SP_STATUS_OK 成功，SP_STATUS_NOT_INITIALIZED 数据未内嵌
 */
SpStatus sp_init(void);

/**
 * @brief 从文件初始化全局引擎
 * 
 * @param char_file 单字拼音文件路径（UTF-8）
 * @param word_file 词语拼音文件路径（UTF-8）
 * @return SP_STATUS_OK 成功，其他值表示错误
 */
SpStatus sp_init_from_files(const char* char_file, const char* word_file);

/**
 * @brief 将文本转换为拼音（使用全局引擎）
 * 
 * @param text 输入文本（UTF-8）
 * @param options 转换选项（可为 NULL 使用默认值）
 * @param result 输出结果指针，需要用 sp_string_free() 释放
 * @return SP_STATUS_OK 成功，其他值表示错误
 */
SpStatus sp_convert(const char* text, const SpConvertOptions* options, char** result);

/**
 * @brief 获取文本首字母（使用全局引擎）
 * 
 * @param text 输入文本（UTF-8）
 * @param separator 分隔符（可为 NULL 表示无分隔符）
 * @param result 输出结果指针，需要用 sp_string_free() 释放
 * @return SP_STATUS_OK 成功，其他值表示错误
 */
SpStatus sp_get_first_letters(const char* text, const char* separator, char** result);

/* ============================================================================
 * 实例化 API
 * ============================================================================ */

/**
 * @brief 创建空的引擎实例
 * 
 * @return 引擎句柄，失败返回 NULL
 */
SpEngine* sp_engine_new(void);

/**
 * @brief 从文件创建引擎实例
 * 
 * @param char_file 单字拼音文件路径
 * @param word_file 词语拼音文件路径
 * @return 引擎句柄，失败返回 NULL
 */
SpEngine* sp_engine_new_from_files(const char* char_file, const char* word_file);

/**
 * @brief 使用引擎实例转换文本
 * 
 * @param engine 引擎句柄
 * @param text 输入文本
 * @param options 转换选项
 * @param result 输出结果指针
 * @return SP_STATUS_OK 成功，其他值表示错误
 */
SpStatus sp_engine_convert(
    const SpEngine* engine,
    const char* text,
    const SpConvertOptions* options,
    char** result
);

/**
 * @brief 获取引擎统计信息
 * 
 * @param engine 引擎句柄
 * @param char_count 输出单字数量（可为 NULL）
 * @param word_count 输出词语数量（可为 NULL）
 * @param max_word_length 输出最大词语长度（可为 NULL）
 * @return SP_STATUS_OK 成功，其他值表示错误
 */
SpStatus sp_engine_get_stats(
    const SpEngine* engine,
    int32_t* char_count,
    int32_t* word_count,
    int32_t* max_word_length
);

/**
 * @brief 释放引擎实例
 * 
 * @param engine 引擎句柄
 */
void sp_engine_free(SpEngine* engine);

/* ============================================================================
 * 内存管理
 * ============================================================================ */

/**
 * @brief 释放由 API 分配的字符串
 * 
 * @param s 字符串指针
 */
void sp_string_free(char* s);

/* ============================================================================
 * 工具函数
 * ============================================================================ */

/**
 * @brief 获取库版本号
 * 
 * @return 版本号字符串（静态分配，无需释放）
 */
const char* sp_version(void);

/**
 * @brief 检查 Unicode 码点是否为中文
 * 
 * @param codepoint Unicode 码点
 * @return 1 是中文，0 不是中文
 */
int32_t sp_is_chinese(uint32_t codepoint);

/**
 * @brief 统计文本中的中文字符数
 * 
 * @param text 输入文本（UTF-8）
 * @return 中文字符数量
 */
int32_t sp_count_chinese(const char* text);

/* ============================================================================
 * 选项构造函数
 * ============================================================================ */

/**
 * @brief 创建默认转换选项
 * 
 * 默认配置：
 * - 格式：带声调符号
 * - 分隔符：空格
 * - 保留非汉字：是
 * - 使用分词：是
 * - 最大词语长度：8
 * - 大写：否
 */
SpConvertOptions sp_options_default(void);

/**
 * @brief 创建带声调格式选项
 */
SpConvertOptions sp_options_with_tone_mark(void);

/**
 * @brief 创建不带声调格式选项
 */
SpConvertOptions sp_options_without_tone(void);

/**
 * @brief 创建数字声调格式选项
 */
SpConvertOptions sp_options_with_tone_number(void);

/**
 * @brief 创建首字母格式选项
 */
SpConvertOptions sp_options_first_letter(void);

/* ============================================================================
 * 批量转换 API
 * ============================================================================ */

/**
 * @brief 批量转换选项结构体
 */
typedef struct SpBatchOptions {
    SpPinyinFormat format;      /**< 拼音格式 */
    const char* separator;      /**< 分隔符（NULL 表示空格） */
    uint8_t keep_non_chinese;   /**< 是否保留非汉字字符 (0/1) */
    uint8_t use_word_segmentation; /**< 是否使用词语分词 (0/1) */
    int32_t max_word_length;    /**< 最大词语长度 */
    uint8_t uppercase;          /**< 是否转为大写 (0/1) */
    uint8_t enable_dedup;       /**< 是否启用去重优化 (0/1) - 适用于高重复输入 */
    uint8_t _reserved[3];       /**< 保留字段 */
} SpBatchOptions;

/**
 * @brief 批量转换结果结构体
 */
typedef struct SpBatchResult {
    char** results;             /**< 结果数组，每个元素对应一个输入 */
    uintptr_t count;            /**< 结果数量 */
    int64_t elapsed_ms;         /**< 处理耗时（毫秒） */
    uintptr_t unique_count;     /**< 去重模式下的唯一输入数量 */
} SpBatchResult;

/**
 * @brief 创建默认批量转换选项
 */
SpBatchOptions sp_batch_options_default(void);

/**
 * @brief 批量将多个文本转换为拼音（使用全局引擎）
 * 
 * 自动使用多线程加速处理。输入量大于 100 条时会启用并行处理。
 * 
 * @param texts 输入文本数组（UTF-8）
 * @param count 文本数量
 * @param options 批量转换选项（可为 NULL 使用默认值）
 * @param result 输出结果指针，需要用 sp_batch_result_free() 释放
 * @return SP_STATUS_OK 成功，其他值表示错误
 * 
 * @example
 * ```c
 * const char* texts[] = {"北京", "上海", "广州"};
 * SpBatchResult result;
 * SpBatchOptions opts = sp_batch_options_default();
 * 
 * if (sp_convert_batch(texts, 3, &opts, &result) == SP_STATUS_OK) {
 *     for (uintptr_t i = 0; i < result.count; i++) {
 *         printf("%s\n", result.results[i]);
 *     }
 *     printf("Elapsed: %lld ms\n", result.elapsed_ms);
 *     sp_batch_result_free(&result);
 * }
 * ```
 */
SpStatus sp_convert_batch(
    const char* const* texts,
    uintptr_t count,
    const SpBatchOptions* options,
    SpBatchResult* result
);

/**
 * @brief 释放批量转换结果
 * 
 * @param result 结果指针
 */
void sp_batch_result_free(SpBatchResult* result);

/**
 * @brief 获取并行处理线程数
 * 
 * @return 当前配置的线程数
 */
uintptr_t sp_get_parallelism(void);

#ifdef __cplusplus
}
#endif

#endif /* SMART_PINYIN_H */
