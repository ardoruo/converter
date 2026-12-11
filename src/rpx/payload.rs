//! RPX 資料區塊定義。

use std::io::{Read, Write};

/// 資料區塊，包含原始資料與壓縮後資料。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Payload {
    /// 原始資料（未壓縮）。
    pub data: Vec<u8>,
    /// 壓縮後資料（若未壓縮則與 data 相同）。
    pub compressed_data: Vec<u8>,
}

impl Payload {
    /// 建立新的資料區塊，根據壓縮演算法進行壓縮。
    pub fn new(
        data: Vec<u8>,
        compression: super::CompressionAlgorithm,
        level: u8,
    ) -> anyhow::Result<Self> {
        let compressed_data = match compression {
            super::CompressionAlgorithm::None => {
                log::info!("使用無壓縮模式，資料大小: {} 位元組", data.len());
                data.clone()
            },
            super::CompressionAlgorithm::Zstd => {
                log::info!("使用 Zstd 壓縮，原始大小: {} 位元組，等級: {}", data.len(), level);
                let compressed = zstd::encode_all(&data[..], level as i32)?;
                log::info!("壓縮後大小: {} 位元組，壓縮率: {:.2}%", 
                    compressed.len(), 
                    (compressed.len() as f64 / data.len() as f64) * 100.0
                );
                
                // 如果壓縮後的大小大於或等於原始大小，則使用原始數據
                if compressed.len() >= data.len() {
                    log::warn!("壓縮無效，使用原始數據");
                    data.clone()
                } else {
                    compressed
                }
            }
        };
        Ok(Self {
            data,
            compressed_data,
        })
    }

    /// 解壓縮資料（若需要）。
    pub fn decompress(&self, compression: super::CompressionAlgorithm) -> anyhow::Result<Vec<u8>> {
        match compression {
            super::CompressionAlgorithm::None => Ok(self.compressed_data.clone()),
            super::CompressionAlgorithm::Zstd => {
                let mut decoder = zstd::Decoder::new(&self.compressed_data[..])?;
                let mut decompressed = Vec::new();
                decoder.read_to_end(&mut decompressed)?;
                Ok(decompressed)
            }
        }
    }

    /// 寫入資料區塊到寫入器（僅寫入壓縮後資料）。
    pub fn write<W: Write>(&self, writer: &mut W) -> anyhow::Result<()> {
        writer.write_all(&self.compressed_data)?;
        Ok(())
    }

    /// 從讀取器讀取資料區塊（僅讀取壓縮後資料）。
    pub fn read<R: Read>(reader: &mut R) -> anyhow::Result<Self> {
        let mut compressed_data = Vec::new();
        reader.read_to_end(&mut compressed_data)?;
        // 預設為未壓縮，實際解壓縮需依賴標頭中的壓縮演算法。
        Ok(Self {
            data: compressed_data.clone(),
            compressed_data,
        })
    }
}
