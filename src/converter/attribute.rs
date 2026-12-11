//! 屬性轉換器：將 `tiledata.mul` 轉換為 `attributes.rpx`。

use crate::converter::ConverterResult;
use crate::loader::AssetLoader;
use crate::rpx::{CompressionAlgorithm, Payload, ResourceType, RpxFile};

/// 屬性轉換器。
pub struct AttributeConverter;

impl AttributeConverter {
    /// 轉換 `tiledata.mul` 檔案。
    pub fn convert(
        input_path: &std::path::Path,
        output_path: &std::path::Path,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<()> {
        log::info!("開始轉換屬性檔案: {:?}", input_path);

        let loader = AssetLoader::from_path(input_path)?;
        let data = loader.as_slice().to_vec();

        // 將整個檔案作為一個資料區塊（未來可細分為每個圖塊的屬性）。
        let payload = Payload::new(data, compression, level)?;
        // 使用預設區塊大小（32 KB）與指定的壓縮等級
        let chunk_size = Some(32 * 1024); // 32 KB，與 PhysicsTraits 一致
        let zstd_level = Some(level);
        let rpx = RpxFile::new(ResourceType::TileData, compression, vec![payload], chunk_size, zstd_level);

        let mut file = std::fs::File::create(output_path)?;
        rpx.write(&mut file)?;

        log::info!("屬性轉換完成: {:?}", output_path);
        Ok(())
    }
}
