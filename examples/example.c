/**
 * @file example.c
 * @brief Smart Pinyin C API 使用示例
 * 
 * 编译命令（Windows）:
 *   cl example.c /I../include /link ../target/release/smart_pinyin_capi.dll.lib
 * 
 * 编译命令（Linux/macOS）:
 *   gcc example.c -I../include -L../target/release -lsmart_pinyin_capi -o example
 */

#include <stdio.h>
#include <stdlib.h>
#include "smart_pinyin.h"

void print_separator(const char* title) {
    printf("\n========== %s ==========\n", title);
}

int main() {
    SpStatus status;
    char* result = NULL;
    
    printf("Smart Pinyin C API 示例\n");
    printf("版本: %s\n", sp_version());
    
    // ========================================
    // 方式1: 使用全局 API
    // ========================================
    print_separator("全局 API");
    
    // 从文件初始化
    status = sp_init_from_files(
        "../data/BasicCharacterPinyin.txt",
        "../data/BasicWordPinyin.txt"
    );
    
    if (status != SP_STATUS_OK) {
        printf("初始化失败: %d\n", status);
        printf("尝试使用内嵌数据...\n");
        status = sp_init();
        if (status != SP_STATUS_OK) {
            printf("内嵌数据也不可用，请检查数据文件\n");
            return 1;
        }
    }
    printf("初始化成功!\n");
    
    // 测试不同格式
    const char* test_text = "中国人民银行欢迎您";
    printf("\n原文: %s\n", test_text);
    
    // 带声调
    SpConvertOptions opts = sp_options_with_tone_mark();
    if (sp_convert(test_text, &opts, &result) == SP_STATUS_OK) {
        printf("带声调: %s\n", result);
        sp_string_free(result);
    }
    
    // 不带声调
    opts = sp_options_without_tone();
    if (sp_convert(test_text, &opts, &result) == SP_STATUS_OK) {
        printf("不带声调: %s\n", result);
        sp_string_free(result);
    }
    
    // 数字声调
    opts = sp_options_with_tone_number();
    if (sp_convert(test_text, &opts, &result) == SP_STATUS_OK) {
        printf("数字声调: %s\n", result);
        sp_string_free(result);
    }
    
    // 首字母
    opts = sp_options_first_letter();
    if (sp_convert(test_text, &opts, &result) == SP_STATUS_OK) {
        printf("首字母: %s\n", result);
        sp_string_free(result);
    }
    
    // ========================================
    // 方式2: 使用引擎实例
    // ========================================
    print_separator("引擎实例 API");
    
    SpEngine* engine = sp_engine_new_from_files(
        "../data/BasicCharacterPinyin.txt",
        "../data/BasicWordPinyin.txt"
    );
    
    if (engine) {
        // 获取统计信息
        int32_t char_count, word_count, max_word_len;
        sp_engine_get_stats(engine, &char_count, &word_count, &max_word_len);
        printf("单字数量: %d\n", char_count);
        printf("词语数量: %d\n", word_count);
        printf("最大词语长度: %d\n", max_word_len);
        
        // 多音字消歧测试
        print_separator("多音字消歧");
        
        const char* polyphone_tests[] = {
            "银行",      // yín háng (不是 yín xíng)
            "行动",      // xíng dòng
            "行列",      // háng liè
            "重要",      // zhòng yào
            "重复",      // chóng fù
            "长大",      // zhǎng dà
            "长度",      // cháng dù
            NULL
        };
        
        opts = sp_options_with_tone_mark();
        for (int i = 0; polyphone_tests[i]; i++) {
            if (sp_engine_convert(engine, polyphone_tests[i], &opts, &result) == SP_STATUS_OK) {
                printf("%s -> %s\n", polyphone_tests[i], result);
                sp_string_free(result);
            }
        }
        
        sp_engine_free(engine);
    } else {
        printf("创建引擎实例失败\n");
    }
    
    // ========================================
    // 工具函数
    // ========================================
    print_separator("工具函数");
    
    // 中文检测
    printf("'中' 是中文: %s\n", sp_is_chinese(0x4E2D) ? "是" : "否");
    printf("'A' 是中文: %s\n", sp_is_chinese('A') ? "是" : "否");
    
    // 中文计数
    const char* mixed_text = "Hello中国World世界";
    printf("'%s' 中的中文字符数: %d\n", mixed_text, sp_count_chinese(mixed_text));
    
    // 首字母提取
    if (sp_get_first_letters("中华人民共和国", "", &result) == SP_STATUS_OK) {
        printf("'中华人民共和国' 首字母: %s\n", result);
        sp_string_free(result);
    }
    
    printf("\n示例运行完成!\n");
    return 0;
}
