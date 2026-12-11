//! 多語言轉換器：將 `cliloc.*` 轉換為 `lang_*.rpx`。

use crate::converter::{ConverterError, ConverterResult};
use crate::loader::AssetLoader;
use crate::rpx::{CompressionAlgorithm, Payload, ResourceType, RpxFile};
use encoding_rs::{GBK, BIG5, UTF_8};

/// 多語言轉換器。
pub struct LangConverter;

impl LangConverter {
    /// 轉換 `cliloc.*` 檔案。
    pub fn convert(
        input_path: &std::path::Path,
        output_path: &std::path::Path,
        compression: CompressionAlgorithm,
        level: u8,
        encoding: &str,
    ) -> ConverterResult<()> {
        log::info!("開始轉換多語言檔案: {:?} (編碼: {})", input_path, encoding);

        let loader = AssetLoader::from_path(input_path)
            .map_err(ConverterError::Load)?;
        let data = loader.as_slice();

        // 簡化處理：將整個檔案轉碼為 UTF-8。
        let utf8_data = Self::transcode_to_utf8(data, encoding)?;

        let payload = Payload::new(utf8_data, compression, level)?;
        // 使用預設區塊大小（16 KB）與指定的壓縮等級
        let chunk_size = Some(16 * 1024); // 16 KB，與 StringTable 一致
        let zstd_level = Some(level);
        let rpx = RpxFile::new(ResourceType::Cliloc, compression, vec![payload], chunk_size, zstd_level);

        let mut file = std::fs::File::create(output_path)?;
        rpx.write(&mut file)?;

        log::info!("多語言轉換完成: {:?}", output_path);
        Ok(())
    }

    /// 將原始位元組根據指定編碼轉碼為 UTF-8。
    fn transcode_to_utf8(data: &[u8], encoding: &str) -> ConverterResult<Vec<u8>> {
        let (cow, _, had_errors) = match encoding.to_uppercase().as_str() {
            "GBK" => GBK.decode(data),
            "BIG5" => BIG5.decode(data),
            "UTF-8" | "UTF8" => UTF_8.decode(data),
            _ => return Err(ConverterError::InvalidFormat(format!("不支援的編碼: {}", encoding))),
        };
        if had_errors {
            log::warn!("轉碼過程中出現錯誤，部分字元可能遺失");
        }
        Ok(cow.into_owned().into_bytes())
    }
}
