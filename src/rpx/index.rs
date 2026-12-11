//! RPX 索引表定義。

use std::io::{Read, Write};

/// 索引表項目，包含偏移量與大小（符合 RPX 統一資源封裝規範 v2026.4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IndexEntry {
    /// 壓縮後資料在檔案中的偏移量（從檔案開頭計算）。
    pub compressed_offset: u64,
    /// 壓縮後資料的長度（單位：位元組）。
    pub compressed_len: u32,
    /// 原始資料的長度（單位：位元組）。
    pub raw_len: u32,
}

/// 索引表，支援 O(1) 定址。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IndexTable {
    entries: Vec<IndexEntry>,
}

impl IndexTable {
    /// 從資料區塊建立索引表。
    pub fn from_payloads(payloads: &[super::Payload]) -> Self {
        let mut entries = Vec::with_capacity(payloads.len());

        // 標頭大小（32 位元組）+ 索引表大小
        let header_size = 32; // 新版 Header 固定為 32 位元組
        let index_table_size = (payloads.len() * 16) as u64; // 每個 IndexEntry 16 位元組
        let mut current_offset = header_size as u64 + index_table_size;

        for payload in payloads {
            let raw_len = payload.data.len() as u32;
            let compressed_len = payload.compressed_data.len() as u32;
            entries.push(IndexEntry {
                compressed_offset: current_offset,
                compressed_len,
                raw_len,
            });
            current_offset += compressed_len as u64;
        }
        Self { entries }
    }

    /// 取得索引項目數量。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 檢查是否為空。
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 取得指定索引的項目。
    #[allow(dead_code)]
    pub fn get(&self, index: usize) -> Option<&IndexEntry> {
        self.entries.get(index)
    }

    /// 取得所有索引項目的切片。
    pub fn entries(&self) -> &[IndexEntry] {
        &self.entries
    }

    /// 寫入索引表到寫入器。
    pub fn write<W: Write>(&self, writer: &mut W) -> anyhow::Result<()> {
        for entry in &self.entries {
            writer.write_all(&entry.compressed_offset.to_le_bytes())?;
            writer.write_all(&entry.compressed_len.to_le_bytes())?;
            writer.write_all(&entry.raw_len.to_le_bytes())?;
        }
        Ok(())
    }

    /// 從讀取器讀取索引表。
    pub fn read<R: Read>(reader: &mut R, num_payloads: u32) -> anyhow::Result<Self> {
        let mut entries = Vec::with_capacity(num_payloads as usize);
        for _ in 0..num_payloads {
            let mut offset_buf = [0u8; 8];
            reader.read_exact(&mut offset_buf)?;
            let compressed_offset = u64::from_le_bytes(offset_buf);

            let mut comp_buf = [0u8; 4];
            reader.read_exact(&mut comp_buf)?;
            let compressed_len = u32::from_le_bytes(comp_buf);

            let mut raw_buf = [0u8; 4];
            reader.read_exact(&mut raw_buf)?;
            let raw_len = u32::from_le_bytes(raw_buf);

            entries.push(IndexEntry {
                compressed_offset,
                compressed_len,
                raw_len,
            });
        }
        Ok(Self { entries })
    }
}
