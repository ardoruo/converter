//! MUL 檔案格式解析器。
//!
//! 支援 MUL 索引檔案（.idx）與資料檔案（.mul）的配對讀取。
//! 參考 ServUO 的 `FileIndex.cs` 實現。

use crate::loader::LoaderError;
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// MUL 索引條目。
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct MulEntry {
    /// 資料在 MUL 檔案中的偏移量（若為負數表示無效）。
    pub lookup: i32,
    /// 資料長度（最高位表示是否為補丁）。
    pub length: i32,
    /// 額外資訊（例如高度）。
    pub extra: i32,
}

impl MulEntry {
    /// 檢查條目是否有效。
    pub fn is_valid(&self) -> bool {
        self.lookup >= 0 && self.length >= 0
    }

    /// 取得實際資料長度（清除最高位）。
    pub fn data_length(&self) -> usize {
        (self.length & 0x7FFF_FFFF) as usize
    }

    /// 是否為補丁條目。
    #[allow(dead_code)]
    pub fn is_patched(&self) -> bool {
        (self.length & (1 << 31)) != 0
    }
}

/// MUL 索引與資料載入器。
pub struct MulLoader {
    /// 索引條目陣列。
    entries: Vec<MulEntry>,
    /// 資料檔案內容（記憶體映射）。
    data: Vec<u8>,
}

impl MulLoader {
    /// 從索引檔案與資料檔案建立載入器。
    pub fn from_paths<P: AsRef<Path>>(idx_path: P, mul_path: P) -> Result<Self, LoaderError> {
        let mut idx_file = File::open(idx_path).map_err(LoaderError::OpenFile)?;
        let mut mul_file = File::open(mul_path).map_err(LoaderError::OpenFile)?;

        // 讀取索引檔案（每個條目 12 位元組）
        let mut idx_data = Vec::new();
        idx_file.read_to_end(&mut idx_data).map_err(LoaderError::OpenFile)?;
        let entry_count = idx_data.len() / 12;

        let mut entries = Vec::with_capacity(entry_count);
        for i in 0..entry_count {
            let offset = i * 12;
            let lookup = i32::from_le_bytes([
                idx_data[offset],
                idx_data[offset + 1],
                idx_data[offset + 2],
                idx_data[offset + 3],
            ]);
            let length = i32::from_le_bytes([
                idx_data[offset + 4],
                idx_data[offset + 5],
                idx_data[offset + 6],
                idx_data[offset + 7],
            ]);
            let extra = i32::from_le_bytes([
                idx_data[offset + 8],
                idx_data[offset + 9],
                idx_data[offset + 10],
                idx_data[offset + 11],
            ]);
            entries.push(MulEntry {
                lookup,
                length,
                extra,
            });
        }

        // 讀取資料檔案
        let mut data = Vec::new();
        mul_file.read_to_end(&mut data).map_err(LoaderError::OpenFile)?;

        Ok(Self { entries, data })
    }

    /// 取得條目數量。
    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 檢查是否為空。
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 取得指定索引的條目（若存在）。
    #[allow(dead_code)]
    pub fn get_entry(&self, index: usize) -> Option<&MulEntry> {
        self.entries.get(index)
    }

    /// 讀取指定索引的資料。
    pub fn read_data(&self, index: usize) -> Result<&[u8], LoaderError> {
        let entry = self.entries.get(index).ok_or(LoaderError::OutOfBounds)?;
        if !entry.is_valid() {
            return Err(LoaderError::InvalidFormat(format!(
                "條目 {} 無效",
                index
            )));
        }
        let start = entry.lookup as usize;
        let len = entry.data_length();
        if start + len > self.data.len() {
            return Err(LoaderError::OutOfBounds);
        }
        Ok(&self.data[start..start + len])
    }

    /// 檢查索引是否有效（包含邊界檢查）。
    pub fn is_index_valid(&self, index: usize) -> bool {
        if let Some(entry) = self.entries.get(index) {
            if !entry.is_valid() {
                return false;
            }
            let start = entry.lookup as usize;
            let len = entry.data_length();
            start + len <= self.data.len()
        } else {
            false
        }
    }

    /// 取得所有有效條目的索引。
    pub fn valid_indices(&self) -> Vec<usize> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(i, _)| self.is_index_valid(*i))
            .map(|(i, _)| i)
            .collect()
    }
}

/// 原始 MUL 檔案載入器（無索引）。
pub struct RawMulLoader {
    data: Vec<u8>,
}

impl RawMulLoader {
    /// 從檔案路徑建立原始載入器。
    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<Self, LoaderError> {
        let mut file = File::open(path).map_err(LoaderError::OpenFile)?;
        let mut data = Vec::new();
        file.read_to_end(&mut data).map_err(LoaderError::OpenFile)?;
        Ok(Self { data })
    }

    /// 取得整個檔案的唯讀切片。
    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    /// 取得檔案大小。
    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// 檢查是否為空。
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn test_parse_real_mul() {
        // 使用真實的 anim.idx 與 anim.mul 檔案進行測試
        let idx_path = "/Users/lai/Game/Ultima Online Classic/anim.idx";
        let mul_path = "/Users/lai/Game/Ultima Online Classic/anim.mul";

        let loader = MulLoader::from_paths(idx_path, mul_path).expect("載入失敗");
        assert!(!loader.is_empty());
        assert_eq!(loader.len(), 1785720 / 12); // 預期條目數量

        // 檢查前幾個有效條目
        let valid = loader.valid_indices();
        assert!(!valid.is_empty());

        // 嘗試讀取第一個有效條目的資料
        let first_idx = valid[0];
        let data = loader.read_data(first_idx).expect("讀取資料失敗");
        assert!(!data.is_empty());

        // 驗證條目屬性
        let entry = loader.get_entry(first_idx).unwrap();
        assert!(entry.is_valid());
        assert_eq!(entry.data_length(), data.len());
        println!("成功解析 MUL 檔案，條目數量: {}", loader.len());
    }
}
