use ardor_converter::loader::uop::UopParser;
use std::collections::HashSet;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "/Users/lai/Game/Ultima Online Classic/map0LegacyMUL.uop";
    let parser = UopParser::from_path(path)?;
    let hashes: HashSet<u64> = parser.hashes().iter().copied().collect();
    println!("總條目數: {}", hashes.len());
    
    // 計算所有可能的索引（0..2000）並檢查匹配
    let mut matches = Vec::new();
    for i in 0..2000 {
        let hash = UopParser::hash_for_entry("map0legacymul", i, ".dat");
        if hashes.contains(&hash) {
            matches.push((i, hash));
        }
    }
    println!("找到 {} 個匹配的索引", matches.len());
    for (i, hash) in matches.iter().take(20) {
        println!("索引 {} -> 雜湊值 {:016x}", i, hash);
    }
    
    // 如果沒有匹配，可能是模式錯誤。讓我們嘗試其他模式。
    // 嘗試 "map0" 或 "map0legacymul" 但副檔名可能不同。
    // 在 ServUO 中，他們使用 ".dat" 作為副檔名。
    // 但我們也可以嘗試無副檔名。
    let patterns = vec![
        "map0legacymul",
        "map0",
        "map0legacy",
        "map0legacymul.dat",
    ];
    let extensions = vec![".dat", ""];
    for pattern in patterns {
        for ext in &extensions {
            let mut found = 0;
            for i in 0..2000 {
                let filename = format!("build/{}/{}{}", pattern, format!("{:08}", i), ext);
                let hash = UopParser::hash_filename(&filename);
                if hashes.contains(&hash) {
                    found += 1;
                }
            }
            if found > 0 {
                println!("模式 '{}' 副檔名 '{}' 找到 {} 個匹配", pattern, ext, found);
            }
        }
    }
    
    // 讓我們也計算第一個實際雜湊值的雜湊值，看看它對應於哪個索引。
    let first_hash = *hashes.iter().next().unwrap();
    println!("第一個實際雜湊值: {:016x}", first_hash);
    // 暴力搜尋索引 0..10000 以查看是否有任何雜湊值匹配。
    for i in 0..10000 {
        let hash = UopParser::hash_for_entry("map0legacymul", i, ".dat");
        if hash == first_hash {
            println!("  匹配索引 {}", i);
            break;
        }
    }
    
    Ok(())
}
