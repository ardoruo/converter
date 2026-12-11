//! 轉換驗證模組。

use crate::loader::AssetLoader;
use crate::rpx::RpxFile;
use std::fs::File;
use std::path::Path;

/// 驗證錯誤。
#[derive(thiserror::Error, Debug)]
pub enum VerifyError {
    #[error("檔案讀取失敗: {0}")]
    Io(#[from] std::io::Error),
    #[error("RPX 解析失敗: {0}")]
    Rpx(#[from] anyhow::Error),
    #[error("載入器錯誤: {0}")]
    Loader(#[from] crate::loader::LoaderError),
    #[error("資料不一致: {0}")]
    Mismatch(String),
}

/// 驗證結果。
pub struct VerifyResult {
    /// 是否通過驗證。
    pub passed: bool,
    /// 原始檔案大小。
    pub original_size: u64,
    /// 轉換後檔案大小。
    pub converted_size: u64,
    /// 壓縮率（若適用）。
    pub compression_ratio: Option<f64>,
    /// 錯誤訊息（若未通過）。
    pub error: Option<String>,
}

/// 驗證器。
pub struct Verifier;

impl Verifier {
    /// 驗證轉換結果。
    pub fn verify(
        original_path: &Path,
        converted_path: &Path,
        resource_type: &str,
    ) -> Result<VerifyResult, VerifyError> {
        log::info!("開始驗證: {:?} -> {:?}", original_path, converted_path);

        // 讀取原始檔案。
        let original_loader = AssetLoader::from_path(original_path).map_err(VerifyError::Loader)?;
        let original_data = original_loader.as_slice();
        let original_size = original_data.len() as u64;

        // 讀取轉換後檔案。
        let mut converted_file = File::open(converted_path)?;
        let rpx = RpxFile::read(&mut converted_file)?;
        let converted_size = converted_file.metadata()?.len();

        // 檢查資源類型是否匹配。
        let expected_type = match resource_type.to_lowercase().as_str() {
            "map" => crate::rpx::ResourceType::Map,
            "static" => crate::rpx::ResourceType::Static,
            "attribute" => crate::rpx::ResourceType::TileData,
            "lang" => crate::rpx::ResourceType::Cliloc,
            _ => return Err(VerifyError::Mismatch(format!("未知資源類型: {}", resource_type))),
        };
        if rpx.header.resource_type != expected_type {
            return Err(VerifyError::Mismatch(format!(
                "資源類型不匹配: 預期 {:?}，實際 {:?}",
                expected_type, rpx.header.resource_type
            )));
        }

        // 簡化驗證：比較解壓縮後的資料是否與原始資料相同。
        let mut all_match = true;
        let mut error_msg = None;

        if rpx.payloads.len() == 1 {
            let payload = &rpx.payloads[0];
            let decompressed = payload.decompress(rpx.header.compression)?;
            if decompressed != original_data {
                all_match = false;
                error_msg = Some("解壓縮資料與原始資料不一致".to_string());
            }
        } else {
            // 多個資料區塊的驗證（未來擴充）。
            all_match = false;
            error_msg = Some("多資料區塊驗證尚未實作".to_string());
        }

        let compression_ratio = if original_size > 0 {
            Some(converted_size as f64 / original_size as f64)
        } else {
            None
        };

        Ok(VerifyResult {
            passed: all_match,
            original_size,
            converted_size,
            compression_ratio,
            error: error_msg,
        })
    }
}
