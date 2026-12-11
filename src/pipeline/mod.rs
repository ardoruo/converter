//! 轉換管線，支援批次處理與並行轉換。

use crate::converter::{
    attribute::AttributeConverter,
    lang::LangConverter,
    map::MapConverter,
    static_::StaticConverter,
    ConverterResult,
};
use crate::rpx::CompressionAlgorithm;
use rayon::prelude::*;
use std::path::Path;

/// 轉換管線設定。
#[derive(Debug, Clone)]
pub struct PipelineConfig {
    /// 壓縮演算法。
    pub compression: CompressionAlgorithm,
    /// 壓縮等級（僅對 Zstd 有效）。
    pub compression_level: u8,
    /// 地圖區塊大小（用於 Z-Order 重排）。
    pub map_block_size: usize,
    /// 多語言檔案編碼。
    pub lang_encoding: String,
    /// 是否啟用並行處理。
    pub parallel: bool,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            compression: CompressionAlgorithm::Zstd,
            compression_level: 3,
            map_block_size: 64,
            lang_encoding: "GBK".to_string(),
            parallel: true,
        }
    }
}

/// 轉換管線。
pub struct Pipeline {
    config: PipelineConfig,
}

impl Pipeline {
    /// 建立新的轉換管線。
    pub fn new(config: PipelineConfig) -> Self {
        Self { config }
    }

    /// 批次轉換屬性檔案。
    pub fn batch_convert_attributes(
        &self,
        inputs: &[impl AsRef<Path>],
        output_dir: impl AsRef<Path>,
    ) -> ConverterResult<()> {
        let outputs: Vec<_> = inputs
            .iter()
            .map(|input| {
                let stem = input.as_ref().file_stem().unwrap_or_default();
                let output = output_dir.as_ref().join(format!("{}.rpx", stem.to_string_lossy()));
                (input.as_ref(), output)
            })
            .collect();

        let process = |(input, output): (&Path, std::path::PathBuf)| {
            AttributeConverter::convert(
                input,
                &output,
                self.config.compression,
                self.config.compression_level,
            )
        };

        self.run_parallel(&outputs, process)
    }

    /// 批次轉換多語言檔案。
    pub fn batch_convert_lang(
        &self,
        inputs: &[impl AsRef<Path>],
        output_dir: impl AsRef<Path>,
    ) -> ConverterResult<()> {
        let outputs: Vec<_> = inputs
            .iter()
            .map(|input| {
                let path = input.as_ref();
                let (prefix, language) = Self::extract_language_and_prefix(path)
                    .unwrap_or_else(|| {
                        let stem = path.file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        (stem.clone(), stem)
                    });
                let output = output_dir.as_ref().join(format!("{}_{}.rpx", prefix, language));
                (path, output)
            })
            .collect();

        let process = |(input, output): (&Path, std::path::PathBuf)| {
            LangConverter::convert(
                input,
                &output,
                self.config.compression,
                self.config.compression_level,
                &self.config.lang_encoding,
            )
        };

        self.run_parallel(&outputs, process)
    }

    /// 從檔案路徑提取前綴與語言代碼。
    ///
    /// 支援格式：
    /// - `cliloc.enu` → (`cliloc`, `enu`)
    /// - `chat.enu` → (`chat`, `enu`)
    /// - `gt_0000.enu` → (`gt_0000`, `enu`)
    /// - `cliloc.enu.mul` → (`cliloc`, `enu`)
    /// 若無法識別語言代碼，則回傳 `None`。
    fn extract_language_and_prefix(path: &Path) -> Option<(String, String)> {
        let file_name = path.file_name()?.to_string_lossy();
        let parts: Vec<&str> = file_name.split('.').collect();
        if parts.len() < 2 {
            return None;
        }

        // 已知語言代碼集合（小寫）
        const KNOWN_LANGS: &[&str] = &[
            "chs", "cht", "deu", "enu", "esp", "fra", "jpn", "kor",
        ];
        // 已知格式副檔名（非語言）
        const KNOWN_FORMATS: &[&str] = &["mul", "uop", "rpx", "bin", "dat", "def", "cfg", "txt", "lst", "iff", "mac"];

        // 從最後一部分開始向前尋找語言代碼
        for i in (1..parts.len()).rev() {
            let candidate = parts[i].to_lowercase();
            if KNOWN_LANGS.contains(&candidate.as_str()) {
                // 前綴是 parts[0..i] 以點連接
                let prefix = parts[0..i].join(".").to_lowercase();
                return Some((prefix, candidate));
            }
            // 如果遇到已知格式副檔名，跳過並繼續向前
            if KNOWN_FORMATS.contains(&candidate.as_str()) {
                continue;
            }
            // 如果不是語言也不是格式，則中斷
            break;
        }
        None
    }

    /// 批次轉換地圖檔案。
    pub fn batch_convert_maps(
        &self,
        inputs: &[impl AsRef<Path>],
        output_dir: impl AsRef<Path>,
    ) -> ConverterResult<()> {
        let outputs: Vec<_> = inputs
            .iter()
            .map(|input| {
                let stem = input.as_ref().file_stem().unwrap_or_default();
                let output = output_dir.as_ref().join(format!("map_{}.rpx", stem.to_string_lossy()));
                (input.as_ref(), output)
            })
            .collect();

        let process = |(input, output): (&Path, std::path::PathBuf)| {
            MapConverter::convert(
                input,
                &output,
                self.config.compression,
                self.config.compression_level,
                self.config.map_block_size,
            )
        };

        self.run_parallel(&outputs, process)
    }

    /// 批次轉換靜態物體檔案。
    pub fn batch_convert_statics(
        &self,
        statics_inputs: &[impl AsRef<Path>],
        staidx_inputs: &[impl AsRef<Path>],
        output_dir: impl AsRef<Path>,
    ) -> ConverterResult<()> {
        if statics_inputs.len() != staidx_inputs.len() {
            return Err(crate::converter::ConverterError::InvalidFormat(
                "statics 與 staidx 檔案數量不匹配".to_string(),
            ));
        }

        let outputs: Vec<_> = statics_inputs
            .iter()
            .zip(staidx_inputs)
            .map(|(statics, staidx)| {
                let stem = statics.as_ref().file_stem().unwrap_or_default();
                let output = output_dir.as_ref().join(format!("static_{}.rpx", stem.to_string_lossy()));
                (statics.as_ref(), staidx.as_ref(), output)
            })
            .collect();

        let process = |(statics, staidx, output): (&Path, &Path, std::path::PathBuf)| {
            StaticConverter::convert(
                statics,
                staidx,
                &output,
                self.config.compression,
                self.config.compression_level,
            )
        };

        self.run_parallel(&outputs, process)
    }

    /// 執行並行處理。
    fn run_parallel<T, F>(&self, items: &[T], f: F) -> ConverterResult<()>
    where
        T: Sync + Send + Clone,
        F: Fn(T) -> ConverterResult<()> + Sync + Send,
    {
        if self.config.parallel {
            let results: Vec<ConverterResult<()>> = items.par_iter().map(|item| f(item.clone())).collect();
            for result in results {
                result?;
            }
        } else {
            for item in items {
                f(item.clone())?;
            }
        }
        Ok(())
    }
}
