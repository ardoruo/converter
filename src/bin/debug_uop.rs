use ardor_converter::loader::uop::UopParser;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "/Users/lai/Game/Ultima Online Classic/map0LegacyMUL.uop";
    let parser = UopParser::from_path(path)?;
    let hashes = parser.hashes();
    println!("總條目數: {}", hashes.len());
    // 排序哈希值以查看順序
    let mut sorted: Vec<u64> = hashes.iter().copied().collect();
    sorted.sort();
    for (i, hash) in sorted.iter().take(10).enumerate() {
        let _entry = parser.get_entry(*hash).unwrap();
        println!("{}: hash={:016x}, offset={}, compressed_len={}, flag={}", i, hash, _entry.offset, _entry.compressed_length, _entry.flag);
    }
    // 計算前幾個區塊的預期哈希值
    for block_index in 0..5 {
        let hash = UopParser::hash_for_entry("map0legacymul", block_index, ".dat");
        println!("區塊 {} 的預期哈希值: {:016x}", block_index, hash);
        if let Some(_entry) = parser.get_entry(hash) {
            println!("  找到條目 offset={}", _entry.offset);
        } else {
            println!("  未找到條目");
        }
    }
    // 計算總資料大小
    let mut total_size = 0;
    for hash in hashes {
        if let Some(_entry) = parser.get_entry(hash) {
            total_size += _entry.compressed_length as usize;
        }
    }
    println!("總壓縮大小: {} 位元組", total_size);
    // 嘗試讀取前幾個區塊的資料
    for block_index in 0..3 {
        let hash = UopParser::hash_for_entry("map0legacymul", block_index, ".dat");
        if let Some(_entry) = parser.get_entry(hash) {
            match parser.read_file(hash) {
                Ok(data) => println!("區塊 {} 資料大小: {} 位元組", block_index, data.len()),
                Err(e) => println!("區塊 {} 讀取錯誤: {}", block_index, e),
            }
        }
    }
    Ok(())
}
