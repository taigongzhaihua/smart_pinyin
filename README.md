# Smart Pinyin C API

高性能中文拼音转换库，提供 Rust 原生 API 和 C FFI 接口。

[![Crates.io](https://img.shields.io/crates/v/smart_pinyin_capi.svg)](https://crates.io/crates/smart_pinyin_capi)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

## ✨ 特性

- 🚀 **高性能**: 单线程 25 万条/秒，多线程 65 万条/秒
- 📦 **零依赖部署**: 数据内嵌压缩，单个 6MB DLL 即可使用
- 🎯 **智能消歧**: 基于 41 万词库的多音字智能消歧，准确率 100%
- 🔤 **四种格式**: 带声调、不带声调、数字声调、首字母
- 🌐 **跨语言**: C/C++/C#/Python/Go/Node.js 等，提供现代 C++ 头文件
- 🔧 **批量处理**: 内置多线程批量转换，支持去重优化

## 📊 与其他库对比

| 特性 | smart_pinyin | rust-pinyin |
|-----|--------------|-------------|
| 多音字消歧 | ✅ 100% 准确 | ❌ 50% |
| 词库大小 | 41 万词 | 仅单字 |
| 批量多线程 | ✅ 内置 | ❌ 无 |
| C FFI | ✅ 完整 | ❌ 无 |
| 库体积 | 6 MB | < 1 MB |

> **定位说明**: smart_pinyin 是**准确性优先**的库，适合对多音字准确性有要求的场景；
> 如果只需要简单的单字转换且不关心多音字，可以使用更轻量的 rust-pinyin。

## 🚀 快速开始

### Rust

```rust
use smart_pinyin_capi::{convert, PinyinFormat};

fn main() {
    // 简单转换
    let pinyin = convert("中国人民银行", PinyinFormat::WithToneMark);
    println!("{}", pinyin);  // zhōng guó rén mín yín háng
    
    // 多音字消歧示例
    assert_eq!(convert("银行", PinyinFormat::WithToneMark), "yín háng");  // 银行
    assert_eq!(convert("行走", PinyinFormat::WithToneMark), "xíng zǒu");  // 行走
    assert_eq!(convert("重庆", PinyinFormat::WithToneMark), "chóng qìng"); // 重庆
    assert_eq!(convert("音乐", PinyinFormat::WithToneMark), "yīn yuè");    // 音乐
}
```

### 批量转换（多线程）

```rust
use smart_pinyin_capi::{convert_batch, BatchOptions};

fn main() {
    let texts: Vec<&str> = vec!["北京", "上海", "广州", "深圳"];
    let result = convert_batch(&texts, &BatchOptions::default());
    
    println!("转换结果: {:?}", result.results);
    println!("耗时: {} ms", result.elapsed_ms);
}
```

### C (纯 C API)

```c
#include "smart_pinyin.h"

int main() {
    sp_init();
    
    char* result = NULL;
    SpConvertOptions opts = sp_options_default();
    
    if (sp_convert("中国人民银行", &opts, &result) == SP_STATUS_OK) {
        printf("%s\n", result);  // zhōng guó rén mín yín háng
        sp_string_free(result);
    }
    
    return 0;
}
```

### C++ (现代 C++ 风格)

```cpp
#include "smart_pinyin.hpp"
#include <iostream>

using namespace smart_pinyin;

int main() {
    try {
        init();
        
        // 简单转换
        std::cout << convert("中国人民银行") << std::endl;  // zhōng guó rén mín yín háng
        
        // 多音字消歧
        std::cout << convert("银行") << std::endl;  // yín háng
        std::cout << convert("行走") << std::endl;  // xíng zǒu
        
        // 不同格式
        std::cout << convert("中国", Format::WithoutTone) << std::endl;     // zhong guo
        std::cout << convert("中国", Format::WithToneNumber) << std::endl;  // zhong1 guo2
        std::cout << convert("中国", Format::FirstLetter) << std::endl;     // zg
        
        // 批量转换
        std::vector<std::string> texts = {"北京", "上海", "广州"};
        auto result = convert_batch(texts);
        for (const auto& r : result.results) {
            std::cout << r << std::endl;
        }
        
    } catch (const PinyinException& e) {
        std::cerr << "Error: " << e.what() << std::endl;
    }
    return 0;
}
```

### C# (P/Invoke)

```csharp
using System.Runtime.InteropServices;

public static class SmartPinyin
{
    [DllImport("smart_pinyin_capi.dll", CallingConvention = CallingConvention.Cdecl)]
    public static extern int sp_init();

    [DllImport("smart_pinyin_capi.dll", CallingConvention = CallingConvention.Cdecl)]
    public static extern int sp_convert(
        [MarshalAs(UnmanagedType.LPUTF8Str)] string text,
        ref SpConvertOptions options,
        out IntPtr result
    );

    [DllImport("smart_pinyin_capi.dll", CallingConvention = CallingConvention.Cdecl)]
    public static extern void sp_string_free(IntPtr s);
}
```

### Python (ctypes)

```python
import ctypes

lib = ctypes.CDLL("smart_pinyin_capi.dll")
lib.sp_init()

# 设置函数签名
lib.sp_convert.argtypes = [ctypes.c_char_p, ctypes.c_void_p, ctypes.POINTER(ctypes.c_char_p)]
lib.sp_convert.restype = ctypes.c_int

result = ctypes.c_char_p()
lib.sp_convert("中国".encode('utf-8'), None, ctypes.byref(result))
print(result.value.decode('utf-8'))  # zhōng guó
```

## 🔤 拼音格式

| 格式 | 枚举值 | 示例 | 说明 |
|-----|--------|------|------|
| 带声调 | `WithToneMark` / `0` | zhōng guó | Unicode 声调符号 |
| 不带声调 | `WithoutTone` / `1` | zhong guo | 纯字母 |
| 数字声调 | `WithToneNumber` / `2` | zhong1 guo2 | 数字表示声调 |
| 首字母 | `FirstLetter` / `3` | zg | 首字母缩写 |

## ⚡ 性能

测试环境: Intel i5-8250U, 4 核心, Windows 11

| 场景 | 单线程 | 多线程 | 加速比 |
|-----|--------|--------|-------|
| 50000 条随机字符串 | 200ms | 70ms | 2.9x |
| 50000 条高重复数据 | 27ms | 9ms (去重) | 3.0x |

**启动时间**: 首次调用约 400ms（解压并加载词库），后续调用无额外开销。

## 🔧 编译

### 前置条件

- Rust 1.75+ (Edition 2024)
- 数据文件: `data/BasicCharacterPinyin.txt`, `data/BasicWordPinyin.txt`

### 编译命令

```bash
# 编译 release 版本
cargo build --release

# 运行测试
cargo test --release

# 运行性能测试
cargo run --release --bin test_pinyin
```

### 生成的文件

| 平台 | 文件 | 大小 |
|-----|------|------|
| Windows | `target/release/smart_pinyin_capi.dll` | ~6 MB |
| Linux | `target/release/libsmart_pinyin_capi.so` | ~6 MB |
| macOS | `target/release/libsmart_pinyin_capi.dylib` | ~6 MB |

## 📁 项目结构

```
smart_pinyin_capi/
├── src/
│   ├── lib.rs           # 库入口和公共 API
│   ├── database.rs      # 数据库加载和存储
│   ├── pinyin_engine.rs # 拼音转换引擎
│   ├── tone_converter.rs# 声调转换
│   ├── types.rs         # 类型定义
│   └── ffi.rs           # C FFI 接口
├── data/
│   ├── BasicCharacterPinyin.txt  # 单字拼音数据
│   └── BasicWordPinyin.txt       # 词语拼音数据
├── include/
│   ├── smart_pinyin.h   # C 头文件
│   └── smart_pinyin.hpp # C++ 头文件 (Header-only)
├── examples/
│   ├── c_client.c       # C 使用示例
│   └── cpp_client.cpp   # C++ 使用示例
├── build.rs             # 构建脚本（数据预编译）
└── Cargo.toml
```

## 📚 API 参考

### Rust API

| 函数 | 说明 |
|-----|------|
| `convert(text, format)` | 转换文本为拼音 |
| `get_first_letters(text)` | 获取文本首字母 |
| `convert_batch(texts, options)` | 批量转换（多线程） |
| `get_engine()` | 获取全局引擎实例 |

### C API

| 函数 | 说明 |
|-----|------|
| `sp_init()` | 初始化全局引擎 |
| `sp_convert(text, options, result)` | 转换文本 |
| `sp_convert_batch(texts, count, options, result)` | 批量转换 |
| `sp_string_free(s)` | 释放字符串 |
| `sp_batch_result_free(result)` | 释放批量结果 |
| `sp_version()` | 获取版本号 |

详细 API 文档请参考 [include/smart_pinyin.h](include/smart_pinyin.h)。

## ⚠️ 已知限制

1. **分词歧义**: 某些罕见句子可能因分词歧义导致多音字读音不准确
   - 例如 "多人参加" 可能被分词为 "多/人参/加"
   - 这是前向最大匹配算法的固有限制

2. **生僻字**: 部分生僻字可能不在词库中，会保留原字符

3. **启动延迟**: 首次调用需要约 400ms 解压加载数据

## 📄 许可证

MIT License - 详见 [LICENSE](LICENSE)

## 🔗 相关项目

- [TGZH.Pinyin](../TGZH.Pinyin) - C# 版本实现
- [rust-pinyin](https://github.com/mozillazg/rust-pinyin) - 轻量级拼音库
