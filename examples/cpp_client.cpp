/**
 * @file cpp_client.cpp
 * @brief C++ API 使用示例
 * 
 * 编译 (MSVC):
 *   cl /EHsc /std:c++17 cpp_client.cpp /I../include /link ../target/release/smart_pinyin_capi.dll.lib
 * 
 * 编译 (GCC/Clang):
 *   g++ -std=c++17 cpp_client.cpp -I../include -L../target/release -lsmart_pinyin_capi -o cpp_client
 */

#include "smart_pinyin.hpp"
#include <iostream>
#include <chrono>

using namespace smart_pinyin;

int main() {
    try {
        std::cout << "=== Smart Pinyin C++ Demo ===" << std::endl;
        std::cout << "Version: " << version() << std::endl << std::endl;
        
        // 初始化
        std::cout << "Initializing..." << std::endl;
        auto start = std::chrono::high_resolution_clock::now();
        init();
        auto end = std::chrono::high_resolution_clock::now();
        auto ms = std::chrono::duration_cast<std::chrono::milliseconds>(end - start).count();
        std::cout << "Init time: " << ms << " ms" << std::endl << std::endl;
        
        // 基本转换
        std::cout << "=== Basic Conversion ===" << std::endl;
        std::cout << "中国人民银行 -> " << convert("中国人民银行") << std::endl;
        std::cout << "北京市海淀区 -> " << convert("北京市海淀区") << std::endl;
        std::cout << std::endl;
        
        // 多音字消歧
        std::cout << "=== Polyphone Disambiguation ===" << std::endl;
        std::cout << "银行 -> " << convert("银行") << " (yín háng)" << std::endl;
        std::cout << "行走 -> " << convert("行走") << " (xíng zǒu)" << std::endl;
        std::cout << "重庆 -> " << convert("重庆") << " (chóng qìng)" << std::endl;
        std::cout << "音乐 -> " << convert("音乐") << " (yīn yuè)" << std::endl;
        std::cout << "长城 -> " << convert("长城") << " (cháng chéng)" << std::endl;
        std::cout << std::endl;
        
        // 不同格式
        std::cout << "=== Different Formats ===" << std::endl;
        std::string text = "中国";
        std::cout << "WithToneMark:   " << convert(text, Format::WithToneMark) << std::endl;
        std::cout << "WithoutTone:    " << convert(text, Format::WithoutTone) << std::endl;
        std::cout << "WithToneNumber: " << convert(text, Format::WithToneNumber) << std::endl;
        std::cout << "FirstLetter:    " << convert(text, Format::FirstLetter) << std::endl;
        std::cout << std::endl;
        
        // 自定义选项
        std::cout << "=== Custom Options ===" << std::endl;
        Options opts;
        opts.format = Format::WithoutTone;
        opts.separator = "-";
        opts.uppercase = true;
        std::cout << "中华人民共和国 (uppercase, dash separator): " 
                  << convert("中华人民共和国", opts) << std::endl;
        std::cout << std::endl;
        
        // 首字母
        std::cout << "=== First Letters ===" << std::endl;
        std::cout << "中华人民共和国 -> " << get_first_letters("中华人民共和国") << std::endl;
        std::cout << "北京大学 -> " << get_first_letters("北京大学") << std::endl;
        std::cout << std::endl;
        
        // 批量转换
        std::cout << "=== Batch Conversion ===" << std::endl;
        std::vector<std::string> cities = {
            "北京", "上海", "广州", "深圳", "杭州",
            "南京", "武汉", "成都", "重庆", "西安"
        };
        
        BatchOptions batch_opts;
        auto result = convert_batch(cities, batch_opts);
        
        std::cout << "Cities pinyin:" << std::endl;
        for (size_t i = 0; i < cities.size(); ++i) {
            std::cout << "  " << cities[i] << " -> " << result.results[i] << std::endl;
        }
        std::cout << "Elapsed: " << result.elapsed_ms << " ms" << std::endl;
        std::cout << std::endl;
        
        // 大批量性能测试
        std::cout << "=== Performance Test ===" << std::endl;
        std::vector<std::string> large_batch;
        for (int i = 0; i < 10000; ++i) {
            large_batch.push_back(cities[i % cities.size()]);
        }
        
        start = std::chrono::high_resolution_clock::now();
        auto perf_result = convert_batch(large_batch);
        end = std::chrono::high_resolution_clock::now();
        ms = std::chrono::duration_cast<std::chrono::milliseconds>(end - start).count();
        
        std::cout << "Batch size: " << large_batch.size() << std::endl;
        std::cout << "Total time: " << ms << " ms" << std::endl;
        std::cout << "Throughput: " << (large_batch.size() * 1000 / (ms > 0 ? ms : 1)) << " items/sec" << std::endl;
        std::cout << std::endl;
        
        // 工具函数
        std::cout << "=== Utility Functions ===" << std::endl;
        std::cout << "is_chinese('中'): " << (is_chinese(U'中') ? "true" : "false") << std::endl;
        std::cout << "is_chinese('A'): " << (is_chinese(U'A') ? "true" : "false") << std::endl;
        std::cout << "count_chinese(\"Hello中国World\"): " << count_chinese("Hello中国World") << std::endl;
        std::cout << "Parallelism: " << get_parallelism() << " threads" << std::endl;
        
        std::cout << std::endl << "=== Done ===" << std::endl;
        
    } catch (const PinyinException& e) {
        std::cerr << "Error: " << e.what() << std::endl;
        return 1;
    }
    
    return 0;
}
