//! # 测试程序 - 拼音转换功能测试
//!
//! 运行方式:
//!   cargo run --bin test_pinyin --features embedded-data

use smart_pinyin_capi::database;
use smart_pinyin_capi::pinyin_engine::PinyinEngine;
use smart_pinyin_capi::types::ConvertOptions;

fn main() {
    println!("Smart Pinyin 测试程序");
    println!("====================\n");

    // 加载数据库
    println!("正在加载拼音数据库...");
    let start = std::time::Instant::now();
    
    // 优先使用内嵌数据，否则从 TXT 加载
    #[cfg(feature = "embedded-data")]
    let db = {
        println!("  [使用内嵌二进制数据]");
        database::get_default_database()
    };
    
    #[cfg(not(feature = "embedded-data"))]
    let db = {
        println!("  [从 TXT 文件加载]");
        match database::build_database_from_txt(
            "data/BasicCharacterPinyin.txt",
            "data/BasicWordPinyin.txt",
        ) {
            Ok(db) => Box::leak(Box::new(db)),
            Err(e) => {
                eprintln!("加载数据库失败: {}", e);
                return;
            }
        }
    };
    
    let load_time = start.elapsed();
    let stats = db.stats();
    println!("  单字条目: {}", stats.char_count);
    println!("  词语条目: {}", stats.word_count);
    println!("  多音字数: {}", stats.polyphone_count);
    println!("  最大词语长度: {}", stats.max_word_length);
    println!("  加载耗时: {:?}", load_time);
    println!();

    let engine = PinyinEngine::new(db);

    // 基本转换测试
    println!("【基本转换测试】");
    let test_cases = vec![
        "中国",
        "中华人民共和国",
        "银行",
        "Hello世界",
        "2024年新年快乐",
    ];

    for text in &test_cases {
        println!("\n原文: {}", text);

        // 四种格式
        let formats = vec![
            ("带声调", ConvertOptions::with_tone_mark()),
            ("不带声调", ConvertOptions::without_tone()),
            ("数字声调", ConvertOptions::with_tone_number()),
            ("首字母", ConvertOptions::first_letter()),
        ];

        for (name, opts) in formats {
            let result = engine.convert(text, &opts);
            println!("  {}: {}", name, result);
        }
    }

    // 多音字消歧测试
    println!("\n【多音字消歧测试】");
    let polyphone_tests = vec![
        ("银行", "yín háng (金融机构)"),
        ("行动", "xíng dòng (行为)"),
        ("行列", "háng liè (队列)"),
        ("重要", "zhòng yào (重要性)"),
        ("重复", "chóng fù (再次)"),
        ("长大", "zhǎng dà (成长)"),
        ("长度", "cháng dù (距离)"),
        ("中国人民银行", "多音字连续"),
    ];

    let opts = ConvertOptions::with_tone_mark();
    for (text, desc) in polyphone_tests {
        let result = engine.convert(text, &opts);
        println!("  {} ({}) -> {}", text, desc, result);
    }

    // 特殊字符测试
    println!("\n【特殊字符处理测试】");
    let special_tests = vec![
        "Hello，中国！",
        "测试123测试",
        "A B C 中文 D E F",
        "（括号）【方括号】",
    ];

    let mut opts_keep = ConvertOptions::with_tone_mark();
    opts_keep.keep_non_chinese = true;

    let mut opts_drop = ConvertOptions::with_tone_mark();
    opts_drop.keep_non_chinese = false;

    for text in special_tests {
        println!("\n  原文: {}", text);
        println!("  保留非中文: {}", engine.convert(text, &opts_keep));
        println!("  丢弃非中文: {}", engine.convert(text, &opts_drop));
    }

    // 性能测试
    println!("\n【单线程性能测试】");
    let long_text = "中华人民共和国是工人阶级领导的以工农联盟为基础的人民民主专政的社会主义国家".repeat(100);
    
    let start = std::time::Instant::now();
    for _ in 0..100 {
        let _ = engine.convert(&long_text, &ConvertOptions::default());
    }
    let elapsed = start.elapsed();
    
    println!(
        "  {} 字符 x 100 次 = {:?}",
        long_text.chars().count(),
        elapsed
    );
    println!(
        "  平均每次: {:?}",
        elapsed / 100
    );

    // 批量转换性能测试
    println!("\n【批量转换性能测试】");
    use smart_pinyin_capi::{convert_batch, BatchOptions, num_cpus};
    
    // 生成更真实的随机测试数据
    let base_words = vec![
        "中国", "人民", "银行", "北京", "上海", "广州", "深圳", "成都", "重庆", "杭州",
        "大学", "学院", "公司", "集团", "科技", "网络", "信息", "技术", "发展", "改革",
        "经济", "文化", "教育", "医疗", "交通", "建设", "工程", "项目", "管理", "服务",
        "社会", "国家", "政府", "市场", "企业", "产业", "创新", "研究", "开发", "应用",
        "系统", "平台", "中心", "基地", "园区", "商务", "贸易", "金融", "投资", "保险",
        "股份", "有限", "责任", "合作", "联合", "国际", "世界", "全球", "亚洲", "欧洲",
        "数字", "智能", "新型", "现代", "高端", "先进", "绿色", "低碳", "环保", "生态",
    ];
    
    // 生成50000个随机组合的字符串（使用更好的随机算法）
    let batch_size = 50000;
    let mut batch_input: Vec<String> = Vec::with_capacity(batch_size);
    
    // 使用线性同余生成器模拟随机
    let mut seed: u64 = 12345;
    let a: u64 = 1103515245;
    let c: u64 = 12345;
    let m: u64 = 2147483648;
    
    for _ in 0..batch_size {
        seed = (a.wrapping_mul(seed).wrapping_add(c)) % m;
        let num_words = 2 + (seed % 4) as usize; // 2-5个词
        
        let mut s = String::new();
        for _ in 0..num_words {
            seed = (a.wrapping_mul(seed).wrapping_add(c)) % m;
            let idx = (seed as usize) % base_words.len();
            s.push_str(base_words[idx]);
        }
        batch_input.push(s);
    }
    
    // 转换为 &str 切片
    let batch_refs: Vec<&str> = batch_input.iter().map(|s| s.as_str()).collect();
    
    // 统计唯一字符串数
    let unique_count = {
        let set: std::collections::HashSet<&str> = batch_refs.iter().copied().collect();
        set.len()
    };
    
    let total_chars: usize = batch_refs.iter().map(|s| s.chars().count()).sum();
    let avg_len = total_chars as f64 / batch_size as f64;
    
    println!("  测试数据: {} 条字符串", batch_size);
    println!("  唯一字符串: {} 条 ({:.1}% 唯一率)", 
             unique_count, 
             unique_count as f64 / batch_size as f64 * 100.0);
    println!("  总字符数: {}, 平均长度: {:.1} 字符", total_chars, avg_len);
    println!("  并行线程数: {}", num_cpus());
    
    // 单线程基准
    println!("\n  --- 单线程模式 ---");
    let start = std::time::Instant::now();
    let opts = ConvertOptions::default();
    let _results: Vec<String> = batch_refs.iter()
        .map(|s| engine.convert(s, &opts))
        .collect();
    let single_elapsed = start.elapsed();
    println!("  耗时: {:?}", single_elapsed);
    println!("  吞吐量: {:.0} 条/秒", batch_size as f64 / single_elapsed.as_secs_f64());
    
    // 多线程模式
    println!("\n  --- 多线程模式 ---");
    let start = std::time::Instant::now();
    let result = convert_batch(&batch_refs, &BatchOptions::default());
    let multi_elapsed = start.elapsed();
    println!("  耗时: {:?}", multi_elapsed);
    println!("  吞吐量: {:.0} 条/秒", result.count as f64 / multi_elapsed.as_secs_f64());
    println!("  加速比: {:.2}x", single_elapsed.as_secs_f64() / multi_elapsed.as_secs_f64());
    
    // 多线程 + 去重模式（对于高唯一率数据，去重可能反而更慢）
    println!("\n  --- 多线程 + 去重模式 ---");
    println!("  (适用于重复数据多的场景，如地址、城市名等)");
    let start = std::time::Instant::now();
    let result = convert_batch(&batch_refs, &BatchOptions::default().with_dedupe());
    let dedupe_elapsed = start.elapsed();
    println!("  耗时: {:?}", dedupe_elapsed);
    println!("  吞吐量: {:.0} 条/秒", result.count as f64 / dedupe_elapsed.as_secs_f64());
    
    // 高重复率场景测试（模拟真实业务：城市列表、分类标签等）
    println!("\n  --- 高重复率场景 (模拟城市/标签数据) ---");
    let high_dup_words = vec![
        "北京市", "上海市", "广州市", "深圳市", "成都市",
        "杭州市", "武汉市", "西安市", "南京市", "天津市",
    ];
    let high_dup_input: Vec<&str> = (0..batch_size)
        .map(|i| high_dup_words[i % high_dup_words.len()])
        .collect();
    
    println!("  数据特点: {} 个不同值, 重复 {} 次", 
             high_dup_words.len(), 
             batch_size / high_dup_words.len());
    
    let start = std::time::Instant::now();
    let _ = convert_batch(&high_dup_input, &BatchOptions::default());
    let no_dedupe = start.elapsed();
    
    let start = std::time::Instant::now();
    let _ = convert_batch(&high_dup_input, &BatchOptions::default().with_dedupe());
    let with_dedupe = start.elapsed();
    
    println!("  多线程(不去重): {:?}", no_dedupe);
    println!("  多线程(去重):   {:?}", with_dedupe);
    println!("  去重额外加速: {:.1}x", no_dedupe.as_secs_f64() / with_dedupe.as_secs_f64());

    println!("\n测试完成！");
}
