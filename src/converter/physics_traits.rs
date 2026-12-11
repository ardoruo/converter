//! 物理特徵包轉換器：整合 tiledata、行為標籤、色板，輸出 `physics_traits.rpx`。

use crate::converter::ConverterResult;
use crate::converter::link_table::{LinkTable, TraitSyncEntry};
use crate::loader::AssetLoader;
use crate::rpx::{CompressionAlgorithm, Payload, ResourceType, RpxFile};

/// 物理特徵包轉換器。
pub struct PhysicsTraitsConverter;

impl PhysicsTraitsConverter {
    /// 轉換物理特徵包。
    ///
    /// # 參數
    /// - `input_dir`: 輸入目錄，包含 tiledata.mul、行為 .txt、hues.mul 等。
    /// - `output_path`: 輸出 `.rpx` 檔案路徑。
    /// - `compression`: 壓縮演算法。
    /// - `level`: 壓縮等級（u8，符合 RPX 規範）。
    pub fn convert(
        input_dir: &std::path::Path,
        output_path: &std::path::Path,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<()> {
        log::info!("開始轉換物理特徵包，來源目錄: {:?}", input_dir);

        // TODO: 掃描輸入目錄，尋找 tiledata.mul（或 .uop）
        // TODO: 掃描行為標籤檔案（doors.txt, walls.txt, ...）
        // TODO: 掃描色板檔案（hues.mul）
        // TODO: 解析 tiledata 的 Bitfields，合併行為標籤
        // TODO: 將色板索引附加在資料末尾
        // TODO: 分割為多個 Payload（例如每個圖塊類別一個 Payload）

        let tiledata_files: Vec<_> = std::fs::read_dir(input_dir)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with("tiledata") && (name.ends_with(".mul") || name.ends_with(".uop"))
            })
            .collect();

        let mut payloads = Vec::new();
        let mut trait_entries = Vec::new();

        for (idx, file) in tiledata_files.iter().take(1).enumerate() {
            let loader = AssetLoader::from_path(file)?;
            let data = loader.as_slice().to_vec();
            let payload = Payload::new(data, compression, level)?;
            payloads.push(payload);
            // 假設每個 tiledata 檔案對應一個內部 ItemID
            trait_entries.push(TraitSyncEntry {
                internal_item_id: idx as u32,
                client_item_id: idx as u32, // 暫定與內部 ID 相同
                trait_flags: 0,
            });
        }

        // 使用預設區塊大小（32 KB）與指定的壓縮等級
        let chunk_size = Some(ResourceType::PhysicsTraits.default_chunk_size());
        let zstd_level = Some(level);
        let rpx = RpxFile::new(ResourceType::PhysicsTraits, compression, payloads, chunk_size, zstd_level);

        let mut file = std::fs::File::create(output_path)?;
        rpx.write(&mut file)?;

        // 生成物理特徵同步表（鏈接表）
        match LinkTable::generate_trait_sync(output_path, &trait_entries) {
            Ok(lookup_path) => log::info!("物理特徵同步表已生成: {:?}", lookup_path),
            Err(e) => log::warn!("無法生成物理特徵同步表: {}", e),
        }

        log::info!("物理特徵包轉換完成: {:?}", output_path);
        Ok(())
    }
}
