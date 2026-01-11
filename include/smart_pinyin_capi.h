#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Status codes returned by this DLL.
// Keep values in sync with Rust `SpStatus`.
typedef enum SpStatus {
    SP_OK = 0,
    SP_NULL_PTR = 1,
    SP_UTF8_ERROR = 2,
    SP_ALLOC_ERROR = 3,
    SP_INVALID_OPTION = 4,
    SP_IO_ERROR = 5,
    SP_PARSE_ERROR = 6,
} SpStatus;

typedef enum SpPinyinStyle {
    SP_PINYIN_PLAIN = 0,
    SP_PINYIN_TONE = 1,
    SP_PINYIN_TONE_NUM = 2,
    SP_PINYIN_TONE_NUM_END = 3,
} SpPinyinStyle;

// Options for pinyin conversion.
// Notes:
// - All strings are UTF-8.
// - `separator_utf8` and `heteronym_delim_utf8` can be NULL to use defaults.
typedef struct SpPinyinOptions {
    SpPinyinStyle style;
    const char* separator_utf8;
    uint8_t keep_non_hanzi;
    uint8_t heteronym;
    const char* heteronym_delim_utf8;
    uint8_t uppercase;
    uint8_t _reserved[5];
} SpPinyinOptions;

// Opaque engine handle.
typedef struct SpEngine SpEngine;

SpEngine* sp_engine_new(void);
void sp_engine_free(SpEngine* engine);

// phrase dict TSV: phrase<TAB>py py py
int32_t sp_engine_load_phrase_dict_utf8(SpEngine* engine, const char* path_utf8);

// character pinyin file (pinyin-data format: U+XXXX: pīn,yīn # 字)
int32_t sp_engine_load_char_pinyin_utf8(SpEngine* engine, const char* path_utf8);

// word pinyin file (phrase-pinyin-data format: 词语: pīn yīn)
int32_t sp_engine_load_word_pinyin_utf8(SpEngine* engine, const char* path_utf8);

// polyphone rules TSV: char<TAB>left<TAB>right<TAB>pinyin
int32_t sp_engine_load_polyphone_rules_utf8(SpEngine* engine, const char* path_utf8);

// Add/override a phrase mapping at runtime.
int32_t sp_engine_add_phrase_utf8(SpEngine* engine, const char* phrase_utf8, const char* pinyin_spaced_utf8);

// Returns ABI version of this library.
uint32_t sp_version(void);

// Returns a pointer to a static UTF-8 string. Do NOT free.
const char* sp_hello_utf8(void);

// Allocates a new UTF-8 C string containing a copy of `input`.
// On success: returns SP_OK and writes to *output.
// Caller must free *output via sp_string_free.
int32_t sp_echo_utf8(const char* input, char** output);

// Converts Chinese UTF-8 text to pinyin.
// - `options` may be NULL for defaults.
// - On success, caller must free *output via sp_string_free.
int32_t sp_pinyin_utf8(const char* input, const SpPinyinOptions* options, char** output);

// Same conversion, but using the provided engine.
int32_t sp_engine_pinyin_utf8(SpEngine* engine, const char* input, const SpPinyinOptions* options, char** output);

// Frees strings returned from this library.
void sp_string_free(char* ptr);

#ifdef __cplusplus
}
#endif
