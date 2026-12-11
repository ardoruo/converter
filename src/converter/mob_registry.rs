//! 生物註冊包轉換器：整合動畫、骨架、重定向定義，輸出 `mob_registry.rpx`。

use crate::converter::ConverterResult;
use crate::converter::link_table::{LinkTable, IdTranslationEntry};
use crate::converter::animation::AnimationConverter;
use crate::rpx::{CompressionAlgorithm, Payload, ResourceType, RpxFile};

/// 生物註冊包轉換器。
pub struct MobRegistryConverter;

impl MobRegistryConverter {
    /// 轉換生物註冊包。
    ///
    /// # 參數
    /// - `input_dir`: 輸入目錄，包含動畫 .uop、骨架 .bin、重定向 .def 等。
    /// - `output_path`: 輸出 `.rpx` 檔案路徑。
    /// - `compression`: 壓縮演算法。
    /// - `level`: 壓縮等級（u8，符合 RPX 規範）。
    pub fn convert(
        input_dir: &std::path::Path,
        output_path: &std::path::Path,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<()> {
        log::info!("開始轉換生物註冊包，來源目錄: {:?}", input_dir);

        // 1. 轉換動畫檔案（MUL 與 UOP）
        let (mut payloads, mut id_entries) = AnimationConverter::convert_all_to_payloads(
            input_dir,
            compression,
            level,
        )?;

        // 2. 掃描骨架檔案（Anim*.bin）
        // TODO: 實作骨架載入與轉換
        // 暫定：將骨架檔案作為額外 Payload 加入
        let skeleton_files: Vec<_> = std::fs::read_dir(input_dir)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with("Anim") && name.ends_with(".bin")
            })
            .collect();

        for (_idx, skeleton_path) in skeleton_files.iter().enumerate() {
            log::info!("讀取骨架檔案: {:?}", skeleton_path);
            let data = std::fs::read(skeleton_path)?;
            let payload = Payload::new(data, compression, level)?;
            payloads.push(payload);
            id_entries.push(IdTranslationEntry {
                original_client_id: (payloads.len() - 1) as u16,
                client_type_flags: 2, // 標記為骨架
            });
        }

        // 3. 掃描重定向定義（Body.def, Bodyconv.def, Anim*.def）
        // TODO: 實作重定向定義解析與編碼
        // 暫定：將定義檔案作為額外 Payload 加入
        let def_patterns = ["Body.def", "Bodyconv.def"];
        for pattern in def_patterns.iter() {
            let def_path = input_dir.join(pattern);
            if def_path.exists() {
                log::info!("讀取重定向定義檔案: {:?}", def_path);
                let data = std::fs::read(def_path)?;
                let payload = Payload::new(data, compression, level)?;
                payloads.push(payload);
                id_entries.push(IdTranslationEntry {
                    original_client_id: (payloads.len() - 1) as u16,
                    client_type_flags: 3, // 標記為重定向定義
                });
            }
        }

        // 4. 掃描 Anim*.def 檔案（動畫定義）
        let anim_def_files: Vec<_> = std::fs::read_dir(input_dir)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with("Anim") && name.ends_with(".def")
            })
            .collect();

        for anim_def_path in anim_def_files.iter() {
            log::info!("讀取動畫定義檔案: {:?}", anim_def_path);
            let data = std::fs::read(anim_def_path)?;
            let payload = Payload::new(data, compression, level)?;
            payloads.push(payload);
            id_entries.push(IdTranslationEntry {
                original_client_id: (payloads.len() - 1) as u16,
                client_type_flags: 4, // 標記為動畫定義
            });
        }

        if payloads.is_empty() {
            return Err(crate::converter::ConverterError::InvalidFormat(
                "未找到任何生物註冊資料".to_string(),
            ));
        }

        // 使用預設區塊大小（64 KB）與指定的壓縮等級
        let chunk_size = Some(ResourceType::MobRegistry.default_chunk_size());
        let zstd_level = Some(level);
        let rpx = RpxFile::new(ResourceType::MobRegistry, compression, payloads, chunk_size, zstd_level);

        let mut file = std::fs::File::create(output_path)?;
        rpx.write(&mut file)?;

        // 生成 ID 回溯表（鏈接表）
        match LinkTable::generate_id_revert(output_path, &id_entries) {
            Ok(lookup_path) => log::info!("ID 回溯表已生成: {:?}", lookup_path),
            Err(e) => log::warn!("無法生成 ID 回溯表: {}", e),
        }

        log::info!("生物註冊包轉換完成: {:?}", output_path);
        Ok(())
    }
}
