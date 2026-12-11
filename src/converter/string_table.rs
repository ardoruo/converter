//! 字串表包轉換器：整合多語言字典、介面文本，輸出 `string_table.rpx`。

use crate::converter::ConverterResult;
use crate::converter::link_table::{LinkTable, EncodingLookupEntry};
use crate::loader::AssetLoader;
use crate::rpx::{CompressionAlgorithm, Payload, ResourceType, RpxFile};

/// 字串表包轉換器。
pub struct StringTableConverter;

impl StringTableConverter {
    /// 轉換字串表包。
    ///
    /// # 參數
    /// - `input_dir`: 輸入目錄，包含 Cliloc.*.dat、介面 .txt、技能名稱等。
    /// - `output_path`: 輸出 `.rpx` 檔案路徑。
    /// - `compression`: 壓縮演算法。
    /// - `level`: 壓縮等級（u8，符合 RPX 規範）。
    pub fn convert(
        input_dir: &std::path::Path,
        output_path: &std::path::Path,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<()> {
        log::info!("開始轉換字串表包，來源目錄: {:?}", input_dir);

        // TODO: 掃描輸入目錄，尋找 Cliloc 檔案（Cliloc.*.dat）
        // TODO: 掃描介面文本（Intloc*.enu, Gt_*.enu, ...）
        // TODO: 掃描技能名稱（Skilname.*.txt）
        // TODO: 實作語言分層（預設語言 > 備用語言）
        // TODO: 將所有字串編碼為 UTF-8 並建立索引表
        // TODO: 分割為多個 Payload（例如每個語言一個 Payload）

        let cliloc_files: Vec<_> = std::fs::read_dir(input_dir)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                name.to_lowercase().starts_with("cliloc.")
            })
            .collect();

        let mut payloads = Vec::new();
        let mut encoding_entries = Vec::new();

        for (idx, file) in cliloc_files.iter().take(1).enumerate() {
            let loader = AssetLoader::from_path(file)?;
            let data = loader.as_slice().to_vec();
            let data_len = data.len();
            let payload = Payload::new(data, compression, level)?;
            payloads.push(payload);
            // 假設每個 Cliloc 檔案對應一個 Cliloc ID
            encoding_entries.push(EncodingLookupEntry {
                cliloc_id: idx as u32,
                raw_offset: 0,
                raw_len: data_len as u32,
                encoding_id: 0, // 暫定為 UTF-8
            });
        }

        // 使用預設區塊大小（16 KB）與指定的壓縮等級
        let chunk_size = Some(ResourceType::StringTable.default_chunk_size());
        let zstd_level = Some(level);
        let rpx = RpxFile::new(ResourceType::StringTable, compression, payloads, chunk_size, zstd_level);

        let mut file = std::fs::File::create(output_path)?;
        rpx.write(&mut file)?;

        // 生成編碼轉換快照表（鏈接表）
        match LinkTable::generate_encoding_lookup(output_path, &encoding_entries) {
            Ok(lookup_path) => log::info!("編碼轉換快照表已生成: {:?}", lookup_path),
            Err(e) => log::warn!("無法生成編碼轉換快照表: {}", e),
        }

        log::info!("字串表包轉換完成: {:?}", output_path);
        Ok(())
    }
}
