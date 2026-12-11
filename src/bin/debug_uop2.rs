use ardor_converter::loader::uop::UopParser;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "/Users/lai/Game/Ultima Online Classic/map0LegacyMUL.uop";
    let parser = UopParser::from_path(path)?;
    let hashes = parser.hashes();
    println!("總條目數: {}", hashes.len());
    // 計算前 10 個索引的預期哈希值
    for i in 0..10 {
        let hash = UopParser::hash_for_entry("map0legacymul", i, ".dat");
        println!("索引 {} 的預期哈希值: {:016x}", i, hash);
        if let Some(entry) = parser.get_entry(hash) {
            println!("  找到條目 offset={}, compressed_len={}", entry.offset, entry.compressed_length);
        } else {
            println!("  未找到條目");
        }
    }
    // 檢查實際條目是否對應於某個索引
    let mut sorted: Vec<u64> = hashes.iter().copied().collect();
    sorted.sort();
    for (i, hash) in sorted.iter().take(10).enumerate() {
        println!("實際條目 {}: {:016x}", i, hash);
    }
    // 嘗試計算反向映射：猜測索引
    for i in 0..100 {
        let hash = UopParser::hash_for_entry("map0legacymul", i, ".dat");
        if parser.get_entry(hash).is_some() {
            println!("索引 {} 對應於哈希值 {:016x}", i, hash);
        }
    }
    Ok(())
}
