/**
 * @file smart_pinyin.hpp
 * @brief Smart Pinyin C++ API - 现代 C++ 风格封装
 * @version 0.2.0
 * 
 * 基于 C API 的 C++ 封装，提供 RAII、std::string、异常安全等特性。
 * 
 * ## 使用示例
 * ```cpp
 * #include "smart_pinyin.hpp"
 * 
 * int main() {
 *     using namespace smart_pinyin;
 *     
 *     // 简单转换
 *     std::string pinyin = convert("中国人民银行");
 *     std::cout << pinyin << std::endl;  // zhōng guó rén mín yín háng
 *     
 *     // 指定格式
 *     std::string py = convert("中国", Format::WithoutTone);
 *     std::cout << py << std::endl;  // zhong guo
 *     
 *     // 批量转换
 *     std::vector<std::string> texts = {"北京", "上海", "广州"};
 *     auto results = convert_batch(texts);
 *     for (const auto& r : results) {
 *         std::cout << r << std::endl;
 *     }
 *     
 *     // 使用引擎实例
 *     Engine engine;
 *     std::cout << engine.convert("音乐") << std::endl;  // yīn yuè
 *     
 *     return 0;
 * }
 * ```
 */

#ifndef SMART_PINYIN_HPP
#define SMART_PINYIN_HPP

#include "smart_pinyin.h"
#include <string>
#include <vector>
#include <stdexcept>
#include <memory>

namespace smart_pinyin {

// ============================================================================
// 异常类
// ============================================================================

/**
 * @brief 拼音转换异常
 */
class PinyinException : public std::runtime_error {
public:
    explicit PinyinException(SpStatus status, const char* msg = "")
        : std::runtime_error(build_message(status, msg))
        , status_(status) {}
    
    SpStatus status() const noexcept { return status_; }
    
private:
    SpStatus status_;
    
    static std::string build_message(SpStatus status, const char* msg) {
        std::string result = "PinyinError[" + std::to_string(static_cast<int>(status)) + "]";
        if (msg && msg[0]) {
            result += ": ";
            result += msg;
        }
        return result;
    }
};

// ============================================================================
// 枚举包装
// ============================================================================

/**
 * @brief 拼音格式枚举
 */
enum class Format {
    WithToneMark = SP_FORMAT_WITH_TONE_MARK,      ///< 带声调: zhōng guó
    WithoutTone = SP_FORMAT_WITHOUT_TONE,         ///< 不带声调: zhong guo
    WithToneNumber = SP_FORMAT_WITH_TONE_NUMBER,  ///< 数字声调: zhong1 guo2
    FirstLetter = SP_FORMAT_FIRST_LETTER          ///< 首字母: zg
};

// ============================================================================
// 转换选项
// ============================================================================

/**
 * @brief 转换选项
 */
struct Options {
    Format format = Format::WithToneMark;
    std::string separator = " ";
    bool keep_non_chinese = true;
    bool use_word_segmentation = true;
    int max_word_length = 8;
    bool uppercase = false;
    
    /// 转换为 C 结构体
    SpConvertOptions to_c() const {
        SpConvertOptions opts = sp_options_default();
        opts.format = static_cast<SpPinyinFormat>(format);
        opts.separator = separator.empty() ? nullptr : separator.c_str();
        opts.keep_non_chinese = keep_non_chinese ? 1 : 0;
        opts.use_word_segmentation = use_word_segmentation ? 1 : 0;
        opts.max_word_length = max_word_length;
        opts.uppercase = uppercase ? 1 : 0;
        return opts;
    }
};

// ============================================================================
// 全局初始化
// ============================================================================

/**
 * @brief 初始化全局引擎
 * @throws PinyinException 初始化失败时抛出
 */
inline void init() {
    SpStatus status = sp_init();
    if (status != SP_STATUS_OK) {
        throw PinyinException(status, "Failed to initialize global engine");
    }
}

/**
 * @brief 从文件初始化全局引擎
 * @param char_file 单字拼音文件路径
 * @param word_file 词语拼音文件路径
 * @throws PinyinException 初始化失败时抛出
 */
inline void init_from_files(const std::string& char_file, const std::string& word_file) {
    SpStatus status = sp_init_from_files(char_file.c_str(), word_file.c_str());
    if (status != SP_STATUS_OK) {
        throw PinyinException(status, "Failed to load pinyin data files");
    }
}

// ============================================================================
// 便捷转换函数
// ============================================================================

/**
 * @brief 将文本转换为拼音
 * @param text 输入文本
 * @param format 拼音格式
 * @return 拼音字符串
 * @throws PinyinException 转换失败时抛出
 */
inline std::string convert(const std::string& text, Format format = Format::WithToneMark) {
    Options opts;
    opts.format = format;
    SpConvertOptions c_opts = opts.to_c();
    
    char* result = nullptr;
    SpStatus status = sp_convert(text.c_str(), &c_opts, &result);
    
    if (status != SP_STATUS_OK) {
        throw PinyinException(status, "Conversion failed");
    }
    
    std::string output(result);
    sp_string_free(result);
    return output;
}

/**
 * @brief 将文本转换为拼音（带完整选项）
 * @param text 输入文本
 * @param options 转换选项
 * @return 拼音字符串
 * @throws PinyinException 转换失败时抛出
 */
inline std::string convert(const std::string& text, const Options& options) {
    SpConvertOptions c_opts = options.to_c();
    
    char* result = nullptr;
    SpStatus status = sp_convert(text.c_str(), &c_opts, &result);
    
    if (status != SP_STATUS_OK) {
        throw PinyinException(status, "Conversion failed");
    }
    
    std::string output(result);
    sp_string_free(result);
    return output;
}

/**
 * @brief 获取文本首字母
 * @param text 输入文本
 * @param separator 分隔符
 * @return 首字母字符串
 * @throws PinyinException 转换失败时抛出
 */
inline std::string get_first_letters(const std::string& text, const std::string& separator = "") {
    char* result = nullptr;
    SpStatus status = sp_get_first_letters(text.c_str(), separator.c_str(), &result);
    
    if (status != SP_STATUS_OK) {
        throw PinyinException(status, "Get first letters failed");
    }
    
    std::string output(result);
    sp_string_free(result);
    return output;
}

// ============================================================================
// 批量转换
// ============================================================================

/**
 * @brief 批量转换结果
 */
struct BatchResult {
    std::vector<std::string> results;   ///< 转换结果
    int64_t elapsed_ms;                 ///< 耗时(毫秒)
    size_t unique_count;                ///< 唯一输入数量
};

/**
 * @brief 批量转换选项
 */
struct BatchOptions {
    Options convert;                    ///< 转换选项
    bool dedupe = false;                ///< 是否启用去重优化
    
    /// 转换为 C 结构体
    SpBatchOptions to_c() const {
        SpBatchOptions opts = sp_batch_options_default();
        opts.format = static_cast<SpPinyinFormat>(convert.format);
        opts.separator = convert.separator.empty() ? nullptr : convert.separator.c_str();
        opts.keep_non_chinese = convert.keep_non_chinese ? 1 : 0;
        opts.use_word_segmentation = convert.use_word_segmentation ? 1 : 0;
        opts.max_word_length = convert.max_word_length;
        opts.uppercase = convert.uppercase ? 1 : 0;
        opts.enable_dedup = dedupe ? 1 : 0;
        return opts;
    }
};

/**
 * @brief 批量转换文本
 * @param texts 输入文本列表
 * @param options 批量转换选项
 * @return 批量转换结果
 * @throws PinyinException 转换失败时抛出
 */
inline BatchResult convert_batch(const std::vector<std::string>& texts, 
                                  const BatchOptions& options = BatchOptions()) {
    // 构建 C 字符串数组
    std::vector<const char*> c_texts;
    c_texts.reserve(texts.size());
    for (const auto& t : texts) {
        c_texts.push_back(t.c_str());
    }
    
    SpBatchOptions c_opts = options.to_c();
    SpBatchResult c_result;
    
    SpStatus status = sp_convert_batch(c_texts.data(), c_texts.size(), &c_opts, &c_result);
    
    if (status != SP_STATUS_OK) {
        throw PinyinException(status, "Batch conversion failed");
    }
    
    // 转换结果
    BatchResult result;
    result.results.reserve(c_result.count);
    for (size_t i = 0; i < c_result.count; ++i) {
        result.results.emplace_back(c_result.results[i]);
    }
    result.elapsed_ms = c_result.elapsed_ms;
    result.unique_count = c_result.unique_count;
    
    sp_batch_result_free(&c_result);
    return result;
}

// ============================================================================
// 引擎类 (RAII)
// ============================================================================

/**
 * @brief 拼音引擎类 - RAII 封装
 * 
 * 管理引擎实例的生命周期，析构时自动释放资源。
 */
class Engine {
public:
    /**
     * @brief 创建空引擎
     */
    Engine() : engine_(sp_engine_new()) {
        if (!engine_) {
            throw PinyinException(SP_STATUS_ALLOC_ERROR, "Failed to create engine");
        }
    }
    
    /**
     * @brief 从文件创建引擎
     * @param char_file 单字拼音文件路径
     * @param word_file 词语拼音文件路径
     */
    Engine(const std::string& char_file, const std::string& word_file)
        : engine_(sp_engine_new_from_files(char_file.c_str(), word_file.c_str())) {
        if (!engine_) {
            throw PinyinException(SP_STATUS_IO_ERROR, "Failed to load data files");
        }
    }
    
    /// 禁用拷贝
    Engine(const Engine&) = delete;
    Engine& operator=(const Engine&) = delete;
    
    /// 支持移动
    Engine(Engine&& other) noexcept : engine_(other.engine_) {
        other.engine_ = nullptr;
    }
    
    Engine& operator=(Engine&& other) noexcept {
        if (this != &other) {
            if (engine_) sp_engine_free(engine_);
            engine_ = other.engine_;
            other.engine_ = nullptr;
        }
        return *this;
    }
    
    /// 析构
    ~Engine() {
        if (engine_) {
            sp_engine_free(engine_);
        }
    }
    
    /**
     * @brief 转换文本为拼音
     * @param text 输入文本
     * @param format 拼音格式
     * @return 拼音字符串
     */
    std::string convert(const std::string& text, Format format = Format::WithToneMark) const {
        Options opts;
        opts.format = format;
        return convert(text, opts);
    }
    
    /**
     * @brief 转换文本为拼音（带完整选项）
     * @param text 输入文本
     * @param options 转换选项
     * @return 拼音字符串
     */
    std::string convert(const std::string& text, const Options& options) const {
        SpConvertOptions c_opts = options.to_c();
        
        char* result = nullptr;
        SpStatus status = sp_engine_convert(engine_, text.c_str(), &c_opts, &result);
        
        if (status != SP_STATUS_OK) {
            throw PinyinException(status, "Engine conversion failed");
        }
        
        std::string output(result);
        sp_string_free(result);
        return output;
    }
    
    /**
     * @brief 获取统计信息
     */
    struct Stats {
        int32_t char_count;
        int32_t word_count;
        int32_t max_word_length;
    };
    
    Stats stats() const {
        Stats s;
        SpStatus status = sp_engine_get_stats(engine_, &s.char_count, &s.word_count, &s.max_word_length);
        if (status != SP_STATUS_OK) {
            throw PinyinException(status, "Failed to get stats");
        }
        return s;
    }
    
    /// 获取底层 C 句柄（高级用法）
    SpEngine* handle() const noexcept { return engine_; }
    
private:
    SpEngine* engine_;
};

// ============================================================================
// 工具函数
// ============================================================================

/**
 * @brief 获取库版本号
 */
inline std::string version() {
    return sp_version();
}

/**
 * @brief 检查字符是否为中文
 */
inline bool is_chinese(char32_t codepoint) {
    return sp_is_chinese(static_cast<uint32_t>(codepoint)) != 0;
}

/**
 * @brief 统计文本中的中文字符数
 */
inline int32_t count_chinese(const std::string& text) {
    return sp_count_chinese(text.c_str());
}

/**
 * @brief 获取并行线程数
 */
inline size_t get_parallelism() {
    return sp_get_parallelism();
}

} // namespace smart_pinyin

#endif // SMART_PINYIN_HPP
