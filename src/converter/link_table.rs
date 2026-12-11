//! 適配索引表（鏈接表）定義與生成邏輯。
//!
//! 根據《Ardor-UO 資源包兼容性補充方案 (v2026.5)》，轉換器在生成 `.rpx` 資源包時
//! 必須同步產生對應的「適配索引表」，以實現服務端內部高效結構與舊版客戶端二進制通訊格式的兼容。

use std::path::Path;

/// 地圖區塊地址映射項目（用於 `world-map.rpx`）。
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapTranslationEntry {
    /// 對應 RPX 內的哪一個 Zstd 塊（0‑based）。
    pub rpx_chunk_index: u32,
    /// 在該解壓塊內的偏移量（單位：位元組）。
    pub offset_in_chunk: u16,
}

/// ID 回溯映射項目（用於 `mob_registry.rpx`）。
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdTranslationEntry {
    /// 客戶端本地文件能識別的原始 ID。
    pub original_client_id: u16,
    /// 標識該 ID 是生物、物品還是容器。
    pub client_type_flags: u8,
}

/// 物理特徵同步表項目（用於 `physics-traits.rpx`）。
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraitSyncEntry {
    /// 內部合併後的 ItemID。
    pub internal_item_id: u32,
    /// 客戶端對應的原始 ItemID。
    pub client_item_id: u32,
    /// 屬性標誌位（可通行、可攀爬等）。
    pub trait_flags: u64,
}

/// 編碼轉換快照項目（用於 `string_table.rpx`）。
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodingLookupEntry {
    /// Cliloc ID。
    pub cliloc_id: u32,
    /// 原始編碼字串在 RPX 中的偏移量。
    pub raw_offset: u64,
    /// 原始編碼字串長度（單位：位元組）。
    pub raw_len: u32,
    /// 編碼識別碼（0: CP950, 1: GBK, 2: UTF‑8）。
    pub encoding_id: u8,
}

/// 鏈接表生成器。
pub struct LinkTable;

impl LinkTable {
    /// 生成地圖區塊地址映射檔案（`.map.idx`）。
    ///
    /// # 參數
    /// - `output_path`: 輸出 `.rpx` 檔案路徑。
    /// - `entries`: 映射項目列表（若為空則產生空檔案）。
    ///
    /// # 返回
    /// 生成的映射檔案路徑（將 `.rpx` 副檔名替換為 `.map.idx`）。
    pub fn generate_map_lookup(
        output_path: &Path,
        entries: &[MapTranslationEntry],
    ) -> std::io::Result<std::path::PathBuf> {
        let mut lookup_path = output_path.to_path_buf();
        lookup_path.set_extension("map.idx");
        if entries.is_empty() {
            log::warn!("地圖鏈接表為空，將生成 0 位元組檔案");
        }
        let bytes = unsafe {
            std::slice::from_raw_parts(
                entries.as_ptr() as *const u8,
                entries.len() * std::mem::size_of::<MapTranslationEntry>(),
            )
        };
        std::fs::write(&lookup_path, bytes)?;
        Ok(lookup_path)
    }

    /// 生成 ID 回溯表檔案（`.id_revert.bin`）。
    ///
    /// # 參數
    /// - `output_path`: 輸出 `.rpx` 檔案路徑。
    /// - `entries`: 回溯項目列表（若為空則產生空檔案）。
    ///
    /// # 返回
    /// 生成的映射檔案路徑（將 `.rpx` 副檔名替換為 `.id_revert.bin`）。
    pub fn generate_id_revert(
        output_path: &Path,
        entries: &[IdTranslationEntry],
    ) -> std::io::Result<std::path::PathBuf> {
        let mut lookup_path = output_path.to_path_buf();
        lookup_path.set_extension("id_revert.bin");
        if entries.is_empty() {
            log::warn!("ID 回溯表為空，將生成 0 位元組檔案");
        }
        let bytes = unsafe {
            std::slice::from_raw_parts(
                entries.as_ptr() as *const u8,
                entries.len() * std::mem::size_of::<IdTranslationEntry>(),
            )
        };
        std::fs::write(&lookup_path, bytes)?;
        Ok(lookup_path)
    }

    /// 生成物理特徵同步表檔案（`.trait_sync.bin`）。
    ///
    /// # 參數
    /// - `output_path`: 輸出 `.rpx` 檔案路徑。
    /// - `entries`: 同步項目列表（若為空則產生空檔案）。
    ///
    /// # 返回
    /// 生成的映射檔案路徑（將 `.rpx` 副檔名替換為 `.trait_sync.bin`）。
    pub fn generate_trait_sync(
        output_path: &Path,
        entries: &[TraitSyncEntry],
    ) -> std::io::Result<std::path::PathBuf> {
        let mut lookup_path = output_path.to_path_buf();
        lookup_path.set_extension("trait_sync.bin");
        if entries.is_empty() {
            log::warn!("物理特徵同步表為空，將生成 0 位元組檔案");
        }
        let bytes = unsafe {
            std::slice::from_raw_parts(
                entries.as_ptr() as *const u8,
                entries.len() * std::mem::size_of::<TraitSyncEntry>(),
            )
        };
        std::fs::write(&lookup_path, bytes)?;
        Ok(lookup_path)
    }

    /// 生成編碼轉換快照檔案（`.encoding_lookup.bin`）。
    ///
    /// # 參數
    /// - `output_path`: 輸出 `.rpx` 檔案路徑。
    /// - `entries`: 快照項目列表（若為空則產生空檔案）。
    ///
    /// # 返回
    /// 生成的映射檔案路徑（將 `.rpx` 副檔名替換為 `.encoding_lookup.bin`）。
    pub fn generate_encoding_lookup(
        output_path: &Path,
        entries: &[EncodingLookupEntry],
    ) -> std::io::Result<std::path::PathBuf> {
        let mut lookup_path = output_path.to_path_buf();
        lookup_path.set_extension("encoding_lookup.bin");
        if entries.is_empty() {
            log::warn!("編碼轉換快照表為空，將生成 0 位元組檔案");
        }
        let bytes = unsafe {
            std::slice::from_raw_parts(
                entries.as_ptr() as *const u8,
                entries.len() * std::mem::size_of::<EncodingLookupEntry>(),
            )
        };
        std::fs::write(&lookup_path, bytes)?;
        Ok(lookup_path)
    }
}
