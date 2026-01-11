#include "../include/smart_pinyin_capi.h"

#include <stdio.h>
#include <string.h>

void test_style(SpEngine* eng, const char* text, SpPinyinStyle style, const char* style_name) {
    char* out = NULL;
    SpPinyinOptions opts;
    memset(&opts, 0, sizeof(opts));
    opts.style = style;
    opts.separator_utf8 = " ";
    opts.keep_non_hanzi = 1;
    opts.uppercase = 0;

    int32_t status = sp_engine_pinyin_utf8(eng, text, &opts, &out);
    if (status != SP_OK) {
        printf("  %s: ERROR %d\n", style_name, status);
        return;
    }
    printf("  %s: %s\n", style_name, out);
    sp_string_free(out);
}

int main(void) {
    printf("=== Smart Pinyin C API Demo ===\n");
    printf("sp_version=%u\n", sp_version());
    printf("sp_hello=%s\n\n", sp_hello_utf8());

    // Create engine
    SpEngine* eng = sp_engine_new();
    if (!eng) {
        printf("sp_engine_new failed\n");
        return 1;
    }

    // Load dictionaries from C# project resources (if available)
    // sp_engine_load_char_pinyin_utf8(eng, "../TGZH.Pinyin/Resources/BasicCharacterPinyin.txt");
    // sp_engine_load_word_pinyin_utf8(eng, "../TGZH.Pinyin/Resources/BasicWordPinyin.txt");

    // Add test data manually
    sp_engine_add_phrase_utf8(eng, "中国", "zhōng guó");
    sp_engine_add_phrase_utf8(eng, "人民", "rén mín");
    sp_engine_add_phrase_utf8(eng, "银行", "yín háng");
    sp_engine_add_phrase_utf8(eng, "行走", "xíng zǒu");
    sp_engine_add_phrase_utf8(eng, "中", "zhōng");
    sp_engine_add_phrase_utf8(eng, "国", "guó");
    sp_engine_add_phrase_utf8(eng, "人", "rén");
    sp_engine_add_phrase_utf8(eng, "行", "xíng");

    // Test 4 output styles
    const char* test_text = "中国人民银行";
    printf("Input: %s\n", test_text);

    test_style(eng, test_text, SP_PINYIN_PLAIN, "Plain");
    test_style(eng, test_text, SP_PINYIN_TONE, "Tone");
    test_style(eng, test_text, SP_PINYIN_TONE_NUM, "ToneNum");
    test_style(eng, test_text, SP_PINYIN_TONE_NUM_END, "ToneNumEnd");

    // Test polyphone disambiguation
    printf("\n=== Polyphone Test ===\n");
    const char* poly_text1 = "银行";
    const char* poly_text2 = "行走";
    printf("'%s' -> ", poly_text1);
    test_style(eng, poly_text1, SP_PINYIN_TONE, "");
    printf("'%s' -> ", poly_text2);
    test_style(eng, poly_text2, SP_PINYIN_TONE, "");

    // Test mixed text
    printf("\n=== Mixed Text Test ===\n");
    const char* mixed = "Hello中国World";
    printf("Input: %s\n", mixed);
    test_style(eng, mixed, SP_PINYIN_PLAIN, "Plain");

    sp_engine_free(eng);
    printf("\nDone!\n");
    return 0;
}
