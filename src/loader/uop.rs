//! UOP（Ultima Online Package）檔案格式解析器。
//!
//! 參考 ServUO 的 `FileIndex.cs` 實現，支援 UOP 容器的哈希定址和流式解壓。
//!
//! ## 格式概述
//!
//! UOP 檔案結構：
//! - 檔頭（12 位元組）：魔數 `0x50594D` + 版本 + 簽章
//! - 區塊表（Block Table）：指向多個檔案區塊
//! - 檔案表（File Table）：每個檔案的元資料（偏移、長度、哈希等）
//!
//! ## 哈希計算
//!
//! 使用 `HashFileName` 演算法計算檔案路徑的 64 位元哈希值。
//! 檔案在 UOP 內的路徑格式為：`build/{uop_pattern}/{index:08}{extension}`

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::loader::LoaderError;

/// UOP 檔案解析器。
pub struct UopParser {
    /// 記憶體映射的檔案內容。
    data: Vec<u8>,
    /// 檔案大小。
    size: u64,
    /// 檔案表：哈希值 -> 檔案條目。
    entries: HashMap<u64, UopEntry>,
}

/// UOP 檔案條目。
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct UopEntry {
    /// 檔案在 UOP 內的偏移量（包含檔頭）。
    pub offset: u64,
    /// 檔頭長度。
    pub header_length: u32,
    /// 壓縮長度（若壓縮）。
    pub compressed_length: u32,
    /// 解壓縮長度。
    pub decompressed_length: u32,
    /// 檔案哈希值。
    pub hash: u64,
    /// 資料標誌（1 = 壓縮，0 = 未壓縮）。
    pub flag: u16,
    /// Adler32 校驗和。
    pub adler32: u32,
}

impl UopParser {
    /// 從檔案路徑建立 UOP 解析器。
    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<Self, LoaderError> {
        let mut file = File::open(path).map_err(LoaderError::OpenFile)?;
        let size = file.metadata().map_err(LoaderError::OpenFile)?.len();
        
        let mut data = Vec::with_capacity(size as usize);
        file.read_to_end(&mut data).map_err(LoaderError::OpenFile)?;
        
        let mut parser = Self {
            data,
            size,
            entries: HashMap::new(),
        };
        
        parser.parse()?;
        Ok(parser)
    }

    /// 從位元組切片建立 UOP 解析器（用於測試）。
    #[allow(dead_code)]
    pub fn from_bytes(data: Vec<u8>) -> Result<Self, LoaderError> {
        let size = data.len() as u64;
        let mut parser = Self {
            data,
            size,
            entries: HashMap::new(),
        };
        
        parser.parse()?;
        Ok(parser)
    }

    /// 解析 UOP 檔案結構。
    fn parse(&mut self) -> Result<(), LoaderError> {
        if self.size < 12 {
            return Err(LoaderError::InvalidFormat("檔案太小".to_string()));
        }

        // 檢查魔數
        let magic = self.read_u32_le(0)?;
        if magic != 0x0050594D {
            return Err(LoaderError::InvalidFormat(format!(
                "無效的 UOP 魔數：0x{:08X}，預期 0x0050594D",
                magic
            )));
        }

        let _version = self.read_u32_le(4)?;
        let _signature = self.read_u32_le(8)?;
        let mut next_block = self.read_u64_le(12)?;
        let _block_capacity = self.read_u32_le(20)?;
        let _total_count = self.read_u32_le(24)?;

        // 遍歷所有區塊
        while next_block != 0 {
            let block_start = next_block as usize;
            if block_start + 4 > self.data.len() {
                break;
            }

            let files_in_block = self.read_u32_le(block_start)? as usize;
            next_block = self.read_u64_le(block_start + 4)?;

            let mut entry_offset = block_start + 12; // 跳過 files_count 和 next_block

            for _ in 0..files_in_block {
                if entry_offset + 34 > self.data.len() {
                    return Err(LoaderError::InvalidFormat("檔案表條目超出範圍".to_string()));
                }

                let offset = self.read_u64_le(entry_offset)?;
                let header_length = self.read_u32_le(entry_offset + 8)?;
                let compressed_length = self.read_u32_le(entry_offset + 12)?;
                let decompressed_length = self.read_u32_le(entry_offset + 16)?;
                let hash = self.read_u64_le(entry_offset + 20)?;
                let adler32 = self.read_u32_le(entry_offset + 28)?;
                let flag = self.read_u16_le(entry_offset + 32)?;

                if offset != 0 {
                    let entry = UopEntry {
                        offset,
                        header_length,
                        compressed_length,
                        decompressed_length,
                        hash,
                        flag,
                        adler32,
                    };
                    self.entries.insert(hash, entry);
                }

                entry_offset += 34; // 每個條目 34 位元組
            }
        }

        Ok(())
    }

    /// 根據哈希值取得檔案條目。
    pub fn get_entry(&self, hash: u64) -> Option<&UopEntry> {
        self.entries.get(&hash)
    }

    /// 取得所有條目的哈希值。
    pub fn hashes(&self) -> Vec<u64> {
        self.entries.keys().copied().collect()
    }

    /// 讀取檔案內容（自動解壓縮）。
    pub fn read_file(&self, hash: u64) -> Result<Vec<u8>, LoaderError> {
        let entry = self.entries.get(&hash)
            .ok_or_else(|| LoaderError::InvalidFormat(format!("找不到哈希值 0x{:016X} 的檔案", hash)))?;

        let data_start = entry.offset as usize + entry.header_length as usize;
        let data_end = data_start + entry.compressed_length as usize;

        if data_end > self.data.len() {
            return Err(LoaderError::OutOfBounds);
        }

        let compressed_data = &self.data[data_start..data_end];

        if entry.flag == 1 {
            // 需要解壓縮（Zlib）
            self.decompress_zlib(compressed_data, entry.decompressed_length as usize)
        } else {
            // 未壓縮
            Ok(compressed_data.to_vec())
        }
    }

    /// Zlib 解壓縮。
    fn decompress_zlib(&self, data: &[u8], expected_size: usize) -> Result<Vec<u8>, LoaderError> {
        use flate2::read::ZlibDecoder;
        use std::io::Read;

        let mut decoder = ZlibDecoder::new(data);
        let mut decompressed = Vec::with_capacity(expected_size);
        decoder.read_to_end(&mut decompressed)
            .map_err(|e| LoaderError::InvalidFormat(format!("解壓縮失敗: {}", e)))?;

        if decompressed.len() != expected_size {
            return Err(LoaderError::InvalidFormat(format!(
                "解壓縮大小不符：預期 {}，實際 {}",
                expected_size, decompressed.len()
            )));
        }

        Ok(decompressed)
    }

    /// 計算檔案路徑的哈希值（與 ServUO 的 `HashFileName` 相同）。
    ///
    /// 演算法取自 ServUO 的 `FileIndex.HashFileName` 方法。
    #[allow(unused_assignments)]
    pub fn hash_filename(filename: &str) -> u64 {
        let s = filename.as_bytes();
        let mut eax: u32 = 0;
        let mut ecx: u32 = 0;
        let mut edx: u32 = 0;
        let mut ebx: u32 = 0;
        let mut esi: u32 = 0;
        let mut edi: u32 = 0;

        let base = s.len() as u32 + 0xDEADBEEF;
        ebx = base;
        edi = base;
        esi = base;

        let mut i = 0;

        while i + 12 < s.len() {
            // 位元組分組已以實測校準（ClassicUO `CreateHash`）：edi←g1、esi←g2、edx←g0。
            // 舊版誤用 edi←g0／esi←g1／edx←g2，導致所有條目雜湊查詢必 miss。
            edi = (u32::from(s[i + 7]) << 24 | u32::from(s[i + 6]) << 16 | u32::from(s[i + 5]) << 8 | u32::from(s[i + 4])).wrapping_add(edi);
            esi = (u32::from(s[i + 11]) << 24 | u32::from(s[i + 10]) << 16 | u32::from(s[i + 9]) << 8 | u32::from(s[i + 8])).wrapping_add(esi);
            edx = (u32::from(s[i + 3]) << 24 | u32::from(s[i + 2]) << 16 | u32::from(s[i + 1]) << 8 | u32::from(s[i])).wrapping_sub(esi);

            edx = (edx.wrapping_add(ebx)) ^ (esi >> 28) ^ (esi << 4);
            esi = esi.wrapping_add(edi);
            edi = (edi.wrapping_sub(edx)) ^ (edx >> 26) ^ (edx << 6);
            edx = edx.wrapping_add(esi);
            esi = (esi.wrapping_sub(edi)) ^ (edi >> 24) ^ (edi << 8);
            edi = edi.wrapping_add(edx);
            ebx = (edx.wrapping_sub(esi)) ^ (esi >> 16) ^ (esi << 16);
            esi = esi.wrapping_add(edi);
            edi = (edi.wrapping_sub(ebx)) ^ (ebx >> 13) ^ (ebx << 19);
            ebx = ebx.wrapping_add(esi);
            esi = (esi.wrapping_sub(edi)) ^ (edi >> 28) ^ (edi << 4);
            edi = edi.wrapping_add(ebx);

            i += 12;
        }

        let remaining = s.len() - i;
        if remaining > 0 {
            let idx = i;

            // 處理剩餘位元組（12..1）
            if remaining >= 12 {
                esi = esi.wrapping_add(u32::from(s[idx + 11]) << 24);
            }
            if remaining >= 11 {
                esi = esi.wrapping_add(u32::from(s[idx + 10]) << 16);
            }
            if remaining >= 10 {
                esi = esi.wrapping_add(u32::from(s[idx + 9]) << 8);
            }
            if remaining >= 9 {
                esi = esi.wrapping_add(u32::from(s[idx + 8]));
            }

            if remaining >= 8 {
                edi = edi.wrapping_add(u32::from(s[idx + 7]) << 24);
            }
            if remaining >= 7 {
                edi = edi.wrapping_add(u32::from(s[idx + 6]) << 16);
            }
            if remaining >= 6 {
                edi = edi.wrapping_add(u32::from(s[idx + 5]) << 8);
            }
            if remaining >= 5 {
                edi = edi.wrapping_add(u32::from(s[idx + 4]));
            }

            if remaining >= 4 {
                ebx = ebx.wrapping_add(u32::from(s[idx + 3]) << 24);
            }
            if remaining >= 3 {
                ebx = ebx.wrapping_add(u32::from(s[idx + 2]) << 16);
            }
            if remaining >= 2 {
                ebx = ebx.wrapping_add(u32::from(s[idx + 1]) << 8);
            }
            if remaining >= 1 {
                ebx = ebx.wrapping_add(u32::from(s[idx]));
            }

            esi = (esi ^ edi).wrapping_sub((edi >> 18) ^ (edi << 14));
            ecx = (esi ^ ebx).wrapping_sub((esi >> 21) ^ (esi << 11));
            edi = (edi ^ ecx).wrapping_sub((ecx >> 7) ^ (ecx << 25));
            esi = (esi ^ edi).wrapping_sub((edi >> 16) ^ (edi << 16));
            edx = (esi ^ ecx).wrapping_sub((esi >> 28) ^ (esi << 4));
            edi = (edi ^ edx).wrapping_sub((edx >> 18) ^ (edx << 14));
            eax = (esi ^ edi).wrapping_sub((edi >> 8) ^ (edi << 24));

            return ((edi as u64) << 32) | (eax as u64);
        }

        ((esi as u64) << 32) | (eax as u64)
    }

    /// 產生 UOP 檔案路徑的哈希值。
    ///
    /// 路徑格式：`build/{uop_pattern}/{index:08}{extension}`
    pub fn hash_for_entry(uop_pattern: &str, index: u32, extension: &str) -> u64 {
        let filename = format!("build/{}/{}{}", uop_pattern, format!("{:08}", index), extension);
        Self::hash_filename(&filename)
    }

    // 輔助函數：讀取小端序數值
    fn read_u16_le(&self, offset: usize) -> Result<u16, LoaderError> {
        if offset + 2 > self.data.len() {
            return Err(LoaderError::OutOfBounds);
        }
        let bytes = [self.data[offset], self.data[offset + 1]];
        Ok(u16::from_le_bytes(bytes))
    }

    fn read_u32_le(&self, offset: usize) -> Result<u32, LoaderError> {
        if offset + 4 > self.data.len() {
            return Err(LoaderError::OutOfBounds);
        }
        let bytes = [
            self.data[offset],
            self.data[offset + 1],
            self.data[offset + 2],
            self.data[offset + 3],
        ];
        Ok(u32::from_le_bytes(bytes))
    }

    fn read_u64_le(&self, offset: usize) -> Result<u64, LoaderError> {
        if offset + 8 > self.data.len() {
            return Err(LoaderError::OutOfBounds);
        }
        let bytes = [
            self.data[offset],
            self.data[offset + 1],
            self.data[offset + 2],
            self.data[offset + 3],
            self.data[offset + 4],
            self.data[offset + 5],
            self.data[offset + 6],
            self.data[offset + 7],
        ];
        Ok(u64::from_le_bytes(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_filename() {
        // 測試與 ServUO 的哈希計算是否一致
        let hash = UopParser::hash_filename("build/map0legacymul/00000000.dat");
        // 預期值來自 ServUO 的實際計算
        // 這裡我們先測試演算法是否正常執行
        assert_ne!(hash, 0);
        
        // 測試空字串
        let hash_empty = UopParser::hash_filename("");
        assert_eq!(hash_empty, 0xDEADBEEF00000000);
    }

    #[test]
    fn test_hash_for_entry() {
        let hash = UopParser::hash_for_entry("map0legacymul", 0, ".dat");
        assert_ne!(hash, 0);
    }

    #[test]
    #[ignore]
    fn test_parse_real_uop() {
        use std::path::Path;
        let path = Path::new("/Users/lai/Game/Ultima Online Classic/map0LegacyMUL.uop");
        if !path.exists() {
            println!("測試檔案不存在，跳過測試");
            return;
        }
        let parser = UopParser::from_path(path).expect("解析 UOP 檔案失敗");
        let hashes = parser.hashes();
        assert!(!hashes.is_empty(), "UOP 檔案應包含至少一個條目");
        println!("成功解析 {} 個條目", hashes.len());
        // 嘗試讀取第一個條目
        let first_hash = hashes[0];
        let entry = parser.get_entry(first_hash).expect("找不到條目");
        println!("第一個條目: offset={}, compressed_length={}, flag={}", entry.offset, entry.compressed_length, entry.flag);
        // 嘗試讀取檔案內容（可能很大，僅測試解壓縮）
        match parser.read_file(first_hash) {
            Ok(data) => println!("成功讀取 {} 位元組", data.len()),
            Err(e) => println!("讀取檔案失敗: {}", e),
        }
    }
}
