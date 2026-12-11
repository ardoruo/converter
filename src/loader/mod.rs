//! 通用資源載入器，支援 MUL/UOP 記憶體映射與讀取介面。

use memmap2::Mmap;
use std::fs::File;
use std::path::Path;

/// 資源載入錯誤。
#[derive(thiserror::Error, Debug)]
pub enum LoaderError {
    #[error("無法開啟檔案: {0}")]
    OpenFile(#[source] std::io::Error),
    #[error("無法映射記憶體: {0}")]
    MapFile(#[source] std::io::Error),
    #[error("檔案格式無效: {0}")]
    InvalidFormat(String),
    #[error("索引超出範圍")]
    OutOfBounds,
}

/// 通用資源載入器。
#[allow(dead_code)]
pub struct AssetLoader {
    mmap: Mmap,
}

#[allow(dead_code)]
impl AssetLoader {
    /// 從檔案路徑建立載入器。
    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<Self, LoaderError> {
        let file = File::open(path).map_err(LoaderError::OpenFile)?;
        let mmap = unsafe { Mmap::map(&file) }.map_err(LoaderError::MapFile)?;
        Ok(Self { mmap })
    }

    /// 取得整個檔案的唯讀切片。
    pub fn as_slice(&self) -> &[u8] {
        &self.mmap
    }

    /// 讀取指定偏移量的 u8。
    pub fn read_u8(&self, offset: usize) -> Result<u8, LoaderError> {
        self.mmap
            .get(offset)
            .copied()
            .ok_or(LoaderError::OutOfBounds)
    }

    /// 讀取指定偏移量的 u16（小端序）。
    pub fn read_u16_le(&self, offset: usize) -> Result<u16, LoaderError> {
        let bytes = self
            .mmap
            .get(offset..offset + 2)
            .ok_or(LoaderError::OutOfBounds)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// 讀取指定偏移量的 u32（小端序）。
    pub fn read_u32_le(&self, offset: usize) -> Result<u32, LoaderError> {
        let bytes = self
            .mmap
            .get(offset..offset + 4)
            .ok_or(LoaderError::OutOfBounds)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// 讀取指定偏移量的 u64（小端序）。
    pub fn read_u64_le(&self, offset: usize) -> Result<u64, LoaderError> {
        let bytes = self
            .mmap
            .get(offset..offset + 8)
            .ok_or(LoaderError::OutOfBounds)?;
        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    /// 讀取指定偏移量與長度的位元組切片。
    pub fn read_bytes(&self, offset: usize, len: usize) -> Result<&[u8], LoaderError> {
        self.mmap
            .get(offset..offset + len)
            .ok_or(LoaderError::OutOfBounds)
    }

    /// 取得檔案大小。
    pub fn len(&self) -> usize {
        self.mmap.len()
    }

    /// 檢查是否為空。
    pub fn is_empty(&self) -> bool {
        self.mmap.is_empty()
    }
}

/// UOP 檔案格式解析器。
pub mod uop;

/// MUL 檔案格式解析器。
pub mod mul;
