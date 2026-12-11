//! 動畫資料轉換器：讀取 MUL/UOP 動畫檔案，輸出統一的動畫包。

use crate::converter::ConverterResult;
use crate::loader::mul::MulLoader;
use crate::loader::uop::UopParser;
use crate::rpx::{CompressionAlgorithm, Payload, ResourceType, RpxFile};
use std::path::Path;

/// 動畫資料轉換器。
#[allow(dead_code)]
pub struct AnimationConverter;

impl AnimationConverter {
    /// 轉換所有動畫檔案（MUL 與 UOP）為有效載荷與 ID 對應條目。
    ///
    /// # 參數
    /// - `input_dir`: 輸入目錄，包含 anim*.mul、AnimationFrame*.uop 等。
    /// - `compression`: 壓縮演算法。
    /// - `level`: 壓縮等級。
    ///
    /// # 回傳
    /// - `Vec<Payload>`: 每個動畫檔案對應一個有效載荷。
    /// - `Vec<IdTranslationEntry>`: 每個有效載荷的原始客戶端 ID 與標誌。
    pub fn convert_all_to_payloads(
        input_dir: &Path,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<(Vec<Payload>, Vec<crate::converter::link_table::IdTranslationEntry>)> {
        log::info!("開始轉換動畫資料，來源目錄: {:?}", input_dir);

        let mut payloads = Vec::new();
        let mut id_entries = Vec::new();

        // 掃描 MUL 動畫檔案
        let mul_patterns = ["anim.mul", "anim2.mul", "anim3.mul", "anim4.mul", "anim5.mul"];
        for (idx, pattern) in mul_patterns.iter().enumerate() {
            let mul_path = input_dir.join(pattern);
            if mul_path.exists() {
                log::info!("讀取 MUL 動畫檔案: {:?}", mul_path);
                // 需要對應的 .idx 檔案
                let idx_path = input_dir.join(pattern.replace(".mul", ".idx"));
                if idx_path.exists() {
                    match Self::convert_mul(&idx_path, &mul_path, compression, level) {
                        Ok(payload) => {
                            payloads.push(payload);
                            id_entries.push(crate::converter::link_table::IdTranslationEntry {
                                original_client_id: idx as u16,
                                client_type_flags: 0, // 暫定為生物動畫
                            });
                        }
                        Err(e) => log::warn!("無法轉換 {}: {}", pattern, e),
                    }
                } else {
                    log::warn!("找不到索引檔案: {:?}", idx_path);
                }
            }
        }

        // 掃描 UOP 動畫檔案
        let uop_files: Vec<_> = std::fs::read_dir(input_dir)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with("AnimationFrame") && name.ends_with(".uop")
            })
            .collect();

        for (idx, uop_path) in uop_files.iter().enumerate() {
            log::info!("讀取 UOP 動畫檔案: {:?}", uop_path);
            match Self::convert_uop(uop_path, compression, level) {
                Ok(payload) => {
                    payloads.push(payload);
                    id_entries.push(crate::converter::link_table::IdTranslationEntry {
                        original_client_id: (mul_patterns.len() + idx) as u16,
                        client_type_flags: 1, // 標記為 UOP 動畫
                    });
                }
                Err(e) => log::warn!("無法轉換 {:?}: {}", uop_path, e),
            }
        }

        if payloads.is_empty() {
            return Err(crate::converter::ConverterError::InvalidFormat(
                "未找到任何動畫檔案".to_string(),
            ));
        }

        Ok((payloads, id_entries))
    }

    /// 轉換所有動畫檔案（MUL 與 UOP）為單一 RPX 包。
    ///
    /// # 參數
    /// - `input_dir`: 輸入目錄，包含 anim*.mul、AnimationFrame*.uop 等。
    /// - `output_path`: 輸出 `.rpx` 檔案路徑。
    /// - `compression`: 壓縮演算法。
    /// - `level`: 壓縮等級。
    #[allow(dead_code)]
    pub fn convert_all(
        input_dir: &Path,
        output_path: &Path,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<()> {
        let (payloads, id_entries) = Self::convert_all_to_payloads(input_dir, compression, level)?;

        // 使用預設區塊大小（64 KB）與指定的壓縮等級
        let chunk_size = Some(ResourceType::MobRegistry.default_chunk_size());
        let zstd_level = Some(level);
        let rpx = RpxFile::new(
            ResourceType::MobRegistry,
            compression,
            payloads,
            chunk_size,
            zstd_level,
        );

        let mut file = std::fs::File::create(output_path)?;
        rpx.write(&mut file)?;

        // 生成 ID 回溯表（鏈接表）
        match crate::converter::link_table::LinkTable::generate_id_revert(output_path, &id_entries) {
            Ok(lookup_path) => log::info!("ID 回溯表已生成: {:?}", lookup_path),
            Err(e) => log::warn!("無法生成 ID 回溯表: {}", e),
        }

        log::info!("動畫資料轉換完成: {:?}", output_path);
        Ok(())
    }

    /// 轉換單一 MUL 動畫檔案。
    fn convert_mul(
        idx_path: &Path,
        mul_path: &Path,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<Payload> {
        let loader = MulLoader::from_paths(idx_path, mul_path)?;
        // 將所有有效動畫資料串接為單一位元組序列
        let mut data = Vec::new();
        for idx in loader.valid_indices() {
            let chunk = loader.read_data(idx)?;
            data.extend_from_slice(chunk);
        }
        Ok(Payload::new(data, compression, level)?)
    }

    /// 轉換單一 UOP 動畫檔案。
    fn convert_uop(
        uop_path: &Path,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<Payload> {
        let parser = UopParser::from_path(uop_path)?;
        // 讀取所有檔案並串接
        let mut data = Vec::new();
        for hash in parser.hashes() {
            let chunk = parser.read_file(hash)?;
            data.extend_from_slice(&chunk);
        }
        Ok(Payload::new(data, compression, level)?)
    }
}
