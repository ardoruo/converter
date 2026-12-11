//! 命令列介面模組。

use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// 命令列參數。
#[derive(Parser, Debug)]
#[command(
    name = "ardor-converter",
    version,
    about = "工業級 Ultima Online 資源轉換工具",
    long_about = "將 MUL/UOP 格式轉換為高性能 .rpx 格式，支援壓縮、並行處理與驗證。"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

/// 子命令。
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// 轉換單一檔案。
    Convert {
        /// 輸入檔案路徑。
        #[arg(short, long)]
        input: PathBuf,
        /// 輸出檔案路徑。
        #[arg(short, long)]
        output: PathBuf,
        /// 資源類型 (map, static, attribute, lang)。
        #[arg(short, long)]
        resource_type: String,
        /// 壓縮演算法 (none, zstd)。
        #[arg(short, long, default_value = "zstd")]
        compression: String,
        /// 壓縮等級 (0-22，僅對 zstd 有效)。
        #[arg(long, default_value = "3")]
        compression_level: u8,
        /// 地圖區塊大小 (僅對 map 有效)。
        #[arg(long, default_value = "64")]
        map_block_size: usize,
        /// 多語言編碼 (僅對 lang 有效)。
        #[arg(long, default_value = "GBK")]
        encoding: String,
    },
    /// 批次轉換目錄。
    Batch {
        /// 輸入目錄路徑。
        #[arg(short, long)]
        input_dir: PathBuf,
        /// 輸出目錄路徑。
        #[arg(short, long)]
        output_dir: PathBuf,
        /// 資源類型 (map, static, attribute, lang)。
        #[arg(short, long)]
        resource_type: String,
        /// 壓縮演算法 (none, zstd)。
        #[arg(short, long, default_value = "zstd")]
        compression: String,
        /// 壓縮等級 (0-22，僅對 zstd 有效)。
        #[arg(long, default_value = "3")]
        compression_level: u8,
        /// 地圖區塊大小 (僅對 map 有效)。
        #[arg(long, default_value = "64")]
        map_block_size: usize,
        /// 多語言編碼 (僅對 lang 有效)。
        #[arg(long, default_value = "GBK")]
        encoding: String,
        /// 是否啟用並行處理。
        #[arg(short, long, default_value = "true")]
        parallel: bool,
    },
    /// 驗證轉換結果。
    Verify {
        /// 原始檔案路徑。
        #[arg(short, long)]
        original: PathBuf,
        /// 轉換後檔案路徑。
        #[arg(short, long)]
        converted: PathBuf,
        /// 資源類型 (map, static, attribute, lang)。
        #[arg(short, long)]
        resource_type: String,
    },
    /// 顯示 RPX 檔案資訊。
    Info {
        /// RPX 檔案路徑。
        #[arg(short, long)]
        file: PathBuf,
    },
    /// 轉換整合資源包。
    Package {
        /// 包類型 (world-map, physics-traits, mob-registry, string-table)。
        #[arg(short, long)]
        package_type: String,
        /// 輸入目錄路徑（包含所有相關檔案）。
        #[arg(short, long)]
        input_dir: PathBuf,
        /// 輸出檔案路徑。
        #[arg(short, long)]
        output: PathBuf,
        /// 壓縮演算法 (none, zstd)。
        #[arg(short, long, default_value = "zstd")]
        compression: String,
        /// 壓縮等級 (0-22，僅對 zstd 有效)。
        #[arg(long, default_value = "3")]
        compression_level: u8,
    },
}
