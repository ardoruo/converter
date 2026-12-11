use std::io::Read;

fn main() -> anyhow::Result<()> {
    // 創建一個測試數據（模擬地圖數據）
    let mut original_data = Vec::with_capacity(1024 * 1024);
    for i in 0..1024 * 256 {
        // 每個地圖塊是 3 字節（地形 ID + 高度）
        original_data.push((i % 256) as u8); // 地形 ID 低字節
        original_data.push(((i / 256) % 256) as u8); // 地形 ID 高字節
        original_data.push((i % 128) as u8); // 高度
    }

    // 使用 zstd 壓縮
    let compressed_data = zstd::encode_all(&original_data[..], 3)?;

    // 解壓縮並驗證
    let mut decoder = zstd::Decoder::new(&compressed_data[..])?;
    let mut decompressed = Vec::new();
    decoder.read_to_end(&mut decompressed)?;

    // 輸出結果
    println!("原始大小: {} 位元組", original_data.len());
    println!("壓縮後大小: {} 位元組", compressed_data.len());
    println!("壓縮率: {:.2}%", (compressed_data.len() as f64 / original_data.len() as f64) * 100.0);
    println!("解壓縮後大小: {} 位元組", decompressed.len());
    println!("解壓縮後數據與原始數據相同: {}", decompressed == original_data);

    Ok(())
}
