//! Ardor-UO 資源轉換工具主程式。

mod cli;
mod converter;
mod loader;
mod pipeline;
mod rpx;
mod verify;

use anyhow::Context;
use clap::Parser;
use cli::{Cli, Commands};
use converter::{attribute, lang, map, static_, world_map, physics_traits, mob_registry, string_table};
use pipeline::{Pipeline, PipelineConfig};
use rpx::CompressionAlgorithm;
use std::path::PathBuf;
use verify::Verifier;

fn main() -> anyhow::Result<()> {
    env_logger::init();
    let cli = Cli::parse();

    match cli.command {
        Commands::Convert {
            input,
            output,
            resource_type,
            compression,
            compression_level,
            map_block_size,
            encoding,
        } => {
            let compression_alg = parse_compression(&compression)?;
            match resource_type.to_lowercase().as_str() {
                "attribute" => attribute::AttributeConverter::convert(
                    &input,
                    &output,
                    compression_alg,
                    compression_level,
                )?,
                "lang" => lang::LangConverter::convert(
                    &input,
                    &output,
                    compression_alg,
                    compression_level,
                    &encoding,
                )?,
                "map" => map::MapConverter::convert(
                    &input,
                    &output,
                    compression_alg,
                    compression_level,
                    map_block_size,
                )?,
                "static" => {
                    // 靜態物體需要額外的索引檔案。
                    let staidx = derive_staidx_path(&input)?;
                    static_::StaticConverter::convert(
                        &input,
                        &staidx,
                        &output,
                        compression_alg,
                        compression_level,
                    )?
                }
                _ => anyhow::bail!("不支援的資源類型: {}", resource_type),
            }
            println!("轉換完成: {:?} -> {:?}", input, output);
        }
        Commands::Batch {
            input_dir,
            output_dir,
            resource_type,
            compression,
            compression_level,
            map_block_size,
            encoding,
            parallel,
        } => {
            std::fs::create_dir_all(&output_dir)?;
            let config = PipelineConfig {
                compression: parse_compression(&compression)?,
                compression_level,
                map_block_size,
                lang_encoding: encoding,
                parallel,
            };
            let pipeline = Pipeline::new(config);

            match resource_type.to_lowercase().as_str() {
                "attribute" => {
                    let inputs = collect_files(&input_dir, &["*.mul", "*.uop"])?;
                    pipeline.batch_convert_attributes(&inputs, &output_dir)?;
                }
                "lang" => {
                    const LANG_CODES: &[&str] = &["chs", "cht", "deu", "enu", "esp", "fra", "jpn", "kor"];
                    let patterns: Vec<String> = LANG_CODES.iter().map(|code| format!("*.{}", code)).collect();
                    let pattern_refs: Vec<&str> = patterns.iter().map(|s| s.as_str()).collect();
                    let inputs = collect_files(&input_dir, &pattern_refs)?;
                    pipeline.batch_convert_lang(&inputs, &output_dir)?;
                }
                "map" => {
                    let inputs = collect_files(&input_dir, &["map*.mul", "map*.uop"])?;
                    pipeline.batch_convert_maps(&inputs, &output_dir)?;
                }
                "static" => {
                    let statics = collect_files(&input_dir, &["statics*.mul"])?;
                    let staidx = collect_files(&input_dir, &["staidx*.mul"])?;
                    pipeline.batch_convert_statics(&statics, &staidx, &output_dir)?;
                }
                _ => anyhow::bail!("不支援的資源類型: {}", resource_type),
            }
            println!("批次轉換完成，輸出至: {:?}", output_dir);
        }
        Commands::Verify {
            original,
            converted,
            resource_type,
        } => {
            let result = Verifier::verify(&original, &converted, &resource_type)?;
            if result.passed {
                println!("✅ 驗證通過");
                println!("原始大小: {} 位元組", result.original_size);
                println!("轉換後大小: {} 位元組", result.converted_size);
                if let Some(ratio) = result.compression_ratio {
                    println!("壓縮率: {:.2}%", ratio * 100.0);
                }
            } else {
                println!("❌ 驗證失敗");
                if let Some(err) = result.error {
                    println!("錯誤: {}", err);
                }
            }
        }
        Commands::Info { file } => {
            let mut f = std::fs::File::open(&file)?;
            let rpx = rpx::RpxFile::read(&mut f)?;
            println!("RPX 檔案資訊:");
            println!("  資源類型: {:?}", rpx.header.resource_type);
            println!("  壓縮演算法: {:?}", rpx.header.compression);
            println!("  資料區塊數量: {}", rpx.header.num_payloads());
            println!("  索引表項目數: {}", rpx.index.len());
            let total_original: u64 = rpx.index.entries().iter().map(|e| e.raw_len as u64).sum();
            let total_compressed: u64 = rpx.index.entries().iter().map(|e| e.compressed_len as u64).sum();
            println!("  原始總大小: {} 位元組", total_original);
            println!("  壓縮後總大小: {} 位元組", total_compressed);
            if total_original > 0 {
                println!(
                    "  壓縮率: {:.2}%",
                    (total_compressed as f64 / total_original as f64) * 100.0
                );
            }
        }
        Commands::Package {
            package_type,
            input_dir,
            output,
            compression,
            compression_level,
        } => {
            let compression_alg = parse_compression(&compression)?;
            match package_type.to_lowercase().as_str() {
                "world-map" => world_map::WorldMapConverter::convert(
                    &input_dir,
                    &output,
                    compression_alg,
                    compression_level,
                )?,
                "physics-traits" => physics_traits::PhysicsTraitsConverter::convert(
                    &input_dir,
                    &output,
                    compression_alg,
                    compression_level,
                )?,
                "mob-registry" => mob_registry::MobRegistryConverter::convert(
                    &input_dir,
                    &output,
                    compression_alg,
                    compression_level,
                )?,
                "string-table" => string_table::StringTableConverter::convert(
                    &input_dir,
                    &output,
                    compression_alg,
                    compression_level,
                )?,
                _ => anyhow::bail!("不支援的包類型: {}", package_type),
            }
            println!("包轉換完成: {:?} -> {:?}", input_dir, output);
        }
    }

    Ok(())
}

/// 解析壓縮演算法字串。
fn parse_compression(s: &str) -> anyhow::Result<CompressionAlgorithm> {
    match s.to_lowercase().as_str() {
        "none" => Ok(CompressionAlgorithm::None),
        "zstd" => Ok(CompressionAlgorithm::Zstd),
        _ => anyhow::bail!("不支援的壓縮演算法: {}", s),
    }
}

/// 推導靜態物體索引檔案路徑。
fn derive_staidx_path(statics_path: &PathBuf) -> anyhow::Result<PathBuf> {
    let file_name = statics_path
        .file_name()
        .context("無法取得檔案名稱")?
        .to_string_lossy();
    let staidx_name = file_name.replace("statics", "staidx");
    let mut staidx_path = statics_path.clone();
    staidx_path.set_file_name(staidx_name);
    Ok(staidx_path)
}

/// 收集符合樣式的檔案。
fn collect_files(dir: &PathBuf, patterns: &[&str]) -> anyhow::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            for pattern in patterns {
                if glob_match::glob_match(pattern, &name) {
                    files.push(path.clone());
                    break;
                }
            }
        }
    }
    Ok(files)
}
