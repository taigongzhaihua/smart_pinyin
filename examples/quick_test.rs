use smart_pinyin_capi::database;
use smart_pinyin_capi::pinyin_engine::PinyinEngine;
use smart_pinyin_capi::types::ConvertOptions;

fn main() {
    let db = database::get_default_database();
    
    // 检查词典
    println!("词典检查:");
    println!("  人参 存在: {}", db.contains_word("人参"));
    println!("  参加 存在: {}", db.contains_word("参加"));
    
    if let Some(p) = db.get_word_pinyin_with_tone("人参") {
        println!("  人参 -> {}", p);
    }
    if let Some(p) = db.get_word_pinyin_with_tone("参加") {
        println!("  参加 -> {}", p);
    }
    
    let engine = PinyinEngine::new(db);
    
    println!("\n测试:");
    println!("  多人参加 -> {}", engine.convert("多人参加", &ConvertOptions::default()));
    println!("  人参加   -> {}", engine.convert("人参加", &ConvertOptions::default()));
    println!("  参加会议 -> {}", engine.convert("参加会议", &ConvertOptions::default()));
}
