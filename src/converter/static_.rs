//! 靜態物體轉換器：將 `statics*.mul` 與 `staidx*.mul` 轉換為 `statics*.rpx`。

use crate::converter::ConverterResult;
use crate::loader::AssetLoader;
use crate::rpx::{CompressionAlgorithm, Payload, ResourceType, RpxFile};

/// 靜態物體轉換器。
pub struct StaticConverter;

impl StaticConverter {
    /// 轉換靜態物體檔案。
    pub fn convert(
        statics_path: &std::path::Path,
        staidx_path: &std::path::Path,
        output_path: &std::path::Path,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<()> {
        log::info!(
            "開始轉換靜態物體檔案: {:?} (索引: {:?})",
            statics_path,
            staidx_path
        );

        // 載入資料檔案。
        let statics_loader = AssetLoader::from_path(statics_path)?;
        let staidx_loader = AssetLoader::from_path(staidx_path)?;

        // 簡化處理：將兩個檔案合併為一個資料區塊。
        let mut combined = Vec::new();
        combined.extend_from_slice(staidx_loader.as_slice());
        combined.extend_from_slice(statics_loader.as_slice());

        let payload = Payload::new(combined, compression, level)?;
        // 使用預設區塊大小（32 KB）與指定的壓縮等級
        let chunk_size = Some(32 * 1024); // 32 KB，與 PhysicsTraits 一致
        let zstd_level = Some(level);
        let rpx = RpxFile::new(ResourceType::Static, compression, vec![payload], chunk_size, zstd_level);

        let mut file = std::fs::File::create(output_path)?;
        rpx.write(&mut file)?;

        log::info!("靜態物體轉換完成: {:?}", output_path);
        Ok(())
    }
}
