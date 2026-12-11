//! 地圖轉換器：將 `map*.mul`/`.uop` 轉換為 `map*.rpx`，並進行 Z-Order 空間重排。

use crate::converter::ConverterResult;
use crate::loader::AssetLoader;
use crate::rpx::{CompressionAlgorithm, Payload, ResourceType, RpxFile};

/// 地圖轉換器。
pub struct MapConverter;

impl MapConverter {
    /// 轉換地圖檔案。
    pub fn convert(
        input_path: &std::path::Path,
        output_path: &std::path::Path,
        compression: CompressionAlgorithm,
        level: u8,
        block_size: usize,
    ) -> ConverterResult<()> {
        log::info!("開始轉換地圖檔案: {:?} (區塊大小: {})", input_path, block_size);

        let loader = AssetLoader::from_path(input_path)?;
        let data = loader.as_slice();

        // 簡化處理：將整個檔案作為一個資料區塊（未來實作 Z-Order 重排）。
        let payload = Payload::new(data.to_vec(), compression, level)?;
        // 使用預設區塊大小（64 KB）與指定的壓縮等級
        let chunk_size = Some(64 * 1024); // 64 KB，與 WorldMap 一致
        let zstd_level = Some(level);
        let rpx = RpxFile::new(ResourceType::Map, compression, vec![payload], chunk_size, zstd_level);

        let mut file = std::fs::File::create(output_path)?;
        rpx.write(&mut file)?;

        log::info!("地圖轉換完成: {:?}", output_path);
        Ok(())
    }

    /// Z-Order 曲線重排（待實作）。
    #[allow(dead_code)]
    fn zorder_rearrange(data: &[u8], _width: usize, _height: usize, _block_size: usize) -> Vec<u8> {
        // 實作 Z-Order 重排演算法。
        // 暫時返回原始資料。
        data.to_vec()
    }
}
