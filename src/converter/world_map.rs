//! 世界地圖包轉換器：整合地圖、靜態、差分補丁，輸出 `world_map.rpx`。

use crate::converter::ConverterResult;
use crate::converter::link_table::{LinkTable, MapTranslationEntry};
use crate::loader::{AssetLoader, uop::UopParser, mul::{MulLoader, RawMulLoader}};
use crate::rpx::{CompressionAlgorithm, Payload, ResourceType, RpxFile};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// 各地圖編號的尺寸（圖塊數）。
/// 地圖 0/1 在 7.0.102.x+ 中寬度為 7168。
const MAP_DIMENSIONS: [(u32, u32); 6] = [
    (7168, 4096), // 0: Felucca
    (7168, 4096), // 1: Trammel
    (2304, 1600), // 2: Ilshenar
    (2560, 2048), // 3: Malas
    (1448, 1448), // 4: Tokuno
    (1280, 4096), // 5: Ter Mur
];

/// 世界地圖包轉換器。
pub struct WorldMapConverter;

/// 將 (x, y) 交織為 Morton Code（Z-Order 曲線）。
fn interleave_bits(x: u16, y: u16) -> u32 {
    fn spread(v: u32) -> u32 {
        let mut v = v & 0x0000FFFF;
        v = (v ^ (v << 8)) & 0x00FF00FF;
        v = (v ^ (v << 4)) & 0x0F0F0F0F;
        v = (v ^ (v << 2)) & 0x33333333;
        v = (v ^ (v << 1)) & 0x55555555;
        v
    }
    spread(x as u32) | (spread(y as u32) << 1)
}

impl WorldMapConverter {
    /// 轉換世界地圖包。
    ///
    /// # 參數
    /// - `input_dir`: 輸入目錄，包含地圖、靜態、差分補丁檔案。
    /// - `output_path`: 輸出 `.rpx` 檔案路徑。
    /// - `compression`: 壓縮演算法。
    /// - `level`: 壓縮等級（u8，符合 RPX 規範）。
    pub fn convert(
        input_dir: &std::path::Path,
        output_path: &std::path::Path,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<()> {
        log::info!("開始轉換世界地圖包，來源目錄: {:?}", input_dir);

        // 掃描所有相關檔案
        let map_files = Self::scan_map_files(input_dir);
        let static_files = Self::scan_static_files(input_dir);
        let diff_files = Self::scan_diff_files(input_dir);

        if map_files.is_empty() {
            log::warn!("未找到地圖檔案，建立空的 RPX");
            return Self::create_empty_rpx(output_path, compression, level);
        }

        // 處理每個地圖編號（0-5）
        let mut all_payloads = Vec::new();
        let mut all_map_entries = Vec::new();

        for (map_id, map_path) in map_files {
            log::info!("處理地圖 {}: {:?}", map_id, map_path);
            let (payloads, entries) = Self::process_map(
                &map_path,
                static_files.get(&map_id).cloned(),
                diff_files.get(&map_id).cloned(),
                compression,
                level,
            )?;
            all_payloads.extend(payloads);
            all_map_entries.extend(entries);
        }

        // 使用預設區塊大小（64 KB）與指定的壓縮等級
        let chunk_size = Some(ResourceType::WorldMap.default_chunk_size());
        let zstd_level = Some(level);
        let rpx = RpxFile::new(
            ResourceType::WorldMap,
            compression,
            all_payloads,
            chunk_size,
            zstd_level,
        );

        let mut file = std::fs::File::create(output_path)?;
        rpx.write(&mut file)?;

        // 生成地圖區塊地址映射表（鏈接表）
        match LinkTable::generate_map_lookup(output_path, &all_map_entries) {
            Ok(lookup_path) => log::info!("地圖鏈接表已生成: {:?}", lookup_path),
            Err(e) => log::warn!("無法生成地圖鏈接表: {}", e),
        }

        log::info!("世界地圖包轉換完成: {:?}", output_path);
        Ok(())
    }

    /// 掃描地圖檔案（map*.uop, facet*.mul），以 BTreeMap 確保 map_id 順序確定性。
    fn scan_map_files(input_dir: &Path) -> BTreeMap<u8, PathBuf> {
        let mut map_files = BTreeMap::new();
        let entries = match std::fs::read_dir(input_dir) {
            Ok(entries) => entries,
            Err(_) => return map_files,
        };

        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            let filename = path.file_name().unwrap_or_default().to_string_lossy();

            // 解析地圖編號
            let map_id = if filename.starts_with("map") {
                // map0LegacyMUL.uop 或 map0.mul
                let rest = &filename[3..];
                let numeric_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
                rest[..numeric_end].parse::<u8>().ok()
            } else if filename.starts_with("facet") {
                // facet0.mul
                let rest = &filename[5..];
                let numeric_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
                rest[..numeric_end].parse::<u8>().ok()
            } else {
                None
            };

            if let Some(id) = map_id {
                // 優先級：UOP > MUL
                let is_uop = filename.ends_with(".uop");
                let existing = map_files.get(&id);
                let should_replace = match existing {
                    Some(existing_path) => {
                        let existing_is_uop = existing_path.extension().map(|e| e == "uop").unwrap_or(false);
                        is_uop && !existing_is_uop // 如果新的是 UOP 且舊的不是，則替換
                    }
                    None => true,
                };
                if should_replace {
                    map_files.insert(id, path);
                }
            }
        }
        map_files
    }

    /// 掃描靜態檔案（statics*.mul, staidx*.mul）。
    fn scan_static_files(input_dir: &Path) -> HashMap<u8, (PathBuf, PathBuf)> {
        let mut static_files = HashMap::new();
        let entries = match std::fs::read_dir(input_dir) {
            Ok(entries) => entries,
            Err(_) => return static_files,
        };

        // 先收集所有 statics*.mul，並對每個 ID 選擇最合適的檔案
        let mut statics_map: HashMap<u8, Vec<PathBuf>> = HashMap::new();
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            let filename = path.file_name().unwrap_or_default().to_string_lossy();
            if filename.starts_with("statics") && filename.ends_with(".mul") {
                let rest = &filename[7..]; // 移除 "statics"
                let numeric_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
                if let Ok(id) = rest[..numeric_end].parse::<u8>() {
                    statics_map.entry(id).or_insert_with(Vec::new).push(path);
                }
            }
        }

        // 對每個 ID，選擇優先的檔案（優先選擇不包含 'x' 的檔案）
        for (id, paths) in statics_map {
            let paths_len = paths.len();
            let chosen = if paths_len == 1 {
                paths[0].clone()
            } else {
                // 優先選擇不包含 'x' 的檔案名稱
                let mut candidates: Vec<_> = paths.into_iter().collect();
                candidates.sort_by_key(|p: &PathBuf| {
                    let name = p.file_name().unwrap_or_default().to_string_lossy();
                    // 若包含 'x' 則排序較後
                    if name.contains('x') { 1 } else { 0 }
                });
                candidates[0].clone()
            };

            let staidx_filename = format!("staidx{}.mul", id);
            let staidx_path = input_dir.join(staidx_filename);
            if staidx_path.exists() {
                static_files.insert(id, (chosen, staidx_path));
            }
        }

        static_files
    }

    /// 掃描差分補丁檔案（stadif*.mul）。
    fn scan_diff_files(input_dir: &Path) -> HashMap<u8, PathBuf> {
        let mut diff_files = HashMap::new();
        let entries = match std::fs::read_dir(input_dir) {
            Ok(entries) => entries,
            Err(_) => return diff_files,
        };

        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            let filename = path.file_name().unwrap_or_default().to_string_lossy();
            if filename.starts_with("stadif") && filename.ends_with(".mul") {
                let rest = &filename[6..]; // 移除 "stadif"
                let numeric_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
                if let Ok(id) = rest[..numeric_end].parse::<u8>() {
                    diff_files.insert(id, path);
                }
            }
        }
        diff_files
    }

    /// 從地圖檔案路徑提取地圖編號。
    fn extract_map_id(map_path: &Path) -> Option<u8> {
        let filename = map_path.file_name().unwrap_or_default().to_string_lossy();
        if filename.starts_with("map") {
            let rest = &filename[3..];
            let numeric_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            rest[..numeric_end].parse::<u8>().ok()
        } else if filename.starts_with("facet") {
            let rest = &filename[5..];
            let numeric_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            rest[..numeric_end].parse::<u8>().ok()
        } else {
            None
        }
    }

    /// 處理單一地圖，產生 Payload 與 MapTranslationEntry。
    fn process_map(
        map_path: &Path,
        static_pair: Option<(PathBuf, PathBuf)>,
        diff_path: Option<PathBuf>,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<(Vec<Payload>, Vec<MapTranslationEntry>)> {
        // 載入地圖資料
        let map_data = Self::load_map_data(map_path)?;
        let map_id = Self::extract_map_id(map_path).unwrap_or(0);
        let total_blocks = Self::total_blocks_for_map(map_id);

        // 載入靜態區塊（若存在）
        let mut static_blocks = if let Some((statics_path, staidx_path)) = static_pair {
            Self::load_static_blocks(&statics_path, &staidx_path, total_blocks)?
        } else {
            vec![None; total_blocks]
        };

        // 套用差分補丁（若存在）
        if let Some(diff_path) = diff_path {
            Self::apply_static_diff(&mut static_blocks, &diff_path, total_blocks)?;
        }

        const BLOCK_BYTES: usize = 8 * 8 * 3;
        let width_blocks = MAP_DIMENSIONS[map_id as usize].0 as usize / 8;

        let mut zorder_to_linear: Vec<(u32, usize)> = (0..total_blocks)
            .map(|linear_id| {
                let bx = (linear_id % width_blocks) as u16;
                let by = (linear_id / width_blocks) as u16;
                (interleave_bits(bx, by), linear_id)
            })
            .collect();
        zorder_to_linear.sort_by_key(|&(m, _)| m);

        let mut combined = Vec::new();
        let mut block_offsets = vec![0usize; total_blocks];

        for &(_, linear_id) in &zorder_to_linear {
            block_offsets[linear_id] = combined.len();
            let map_start = linear_id * BLOCK_BYTES;
            if map_start + BLOCK_BYTES <= map_data.len() {
                combined.extend_from_slice(&map_data[map_start..map_start + BLOCK_BYTES]);
            } else {
                combined.resize(combined.len() + BLOCK_BYTES, 0);
            }
            if let Some(ref static_data) = static_blocks[linear_id] {
                combined.extend_from_slice(static_data);
            }
        }

        let payloads = Self::split_into_payloads(&combined, compression, level)?;

        let mut entries = vec![
            MapTranslationEntry {
                rpx_chunk_index: 0,
                offset_in_chunk: 0,
            };
            total_blocks
        ];
        let mut current_chunk_start = 0usize;
        for (chunk_index, payload) in payloads.iter().enumerate() {
            let chunk_end = current_chunk_start + payload.data.len();
            for linear_id in 0..total_blocks {
                let offset = block_offsets[linear_id];
                if offset >= current_chunk_start && offset < chunk_end {
                    entries[linear_id] = MapTranslationEntry {
                        rpx_chunk_index: chunk_index as u32,
                        offset_in_chunk: (offset - current_chunk_start) as u16,
                    };
                }
            }
            current_chunk_start = chunk_end;
        }

        Ok((payloads, entries))
    }

    /// 計算指定地圖的總區塊數（每個區塊 8x8 圖塊）。
    fn total_blocks_for_map(map_id: u8) -> usize {
        let (tile_width, tile_height) = MAP_DIMENSIONS[map_id as usize];
        let width_blocks = tile_width as usize / 8;
        let height_blocks = tile_height as usize / 8;
        width_blocks * height_blocks
    }

    /// 從 UOP 檔案路徑提取模式名稱（例如 "map0legacymul"）。
    fn uop_pattern_from_path(path: &Path) -> Option<String> {
        let filename = path.file_name()?.to_string_lossy();
        // 移除副檔名 .uop
        let stem = filename.strip_suffix(".uop")?;
        Some(stem.to_lowercase())
    }

    /// 載入地圖資料（UOP 或 MUL）。
    fn load_map_data(map_path: &Path) -> ConverterResult<Vec<u8>> {
        let extension = map_path.extension().unwrap_or_default().to_string_lossy();
        println!("載入地圖資料: {:?}, 副檔名: {}", map_path, extension);
        if extension == "uop" {
            // 使用 UOP 解析器
            println!("解析 UOP 檔案...");
            let parser = UopParser::from_path(map_path)?;
            let map_id = Self::extract_map_id(map_path).unwrap_or(0);
            let total_blocks = Self::total_blocks_for_map(map_id);
            let pattern = Self::uop_pattern_from_path(map_path)
                .ok_or_else(|| crate::converter::ConverterError::InvalidFormat(
                    "無法從 UOP 檔案路徑提取模式".to_string()
                ))?;
            println!("地圖 {}，總區塊數: {}，UOP 模式: {}", map_id, total_blocks, pattern);

            const BLOCK_BYTES: usize = 8 * 8 * 3; // 192 位元組
            let mut map_data = Vec::with_capacity(total_blocks * BLOCK_BYTES);

            // 除錯：列出前幾個條目
            let mut debug_count = 0;
            for block_index in 0..total_blocks {
                let hash = UopParser::hash_for_entry(&pattern, block_index as u32, ".dat");
                match parser.get_entry(hash) {
                    Some(_entry) => {
                        let block_data = parser.read_file(hash)?;
                        // 每個區塊應為 192 位元組，但某些 UOP 檔案可能包含額外標頭？
                        // 我們假設讀取的資料就是原始區塊資料
                        if block_data.len() == BLOCK_BYTES {
                            map_data.extend_from_slice(&block_data);
                        } else {
                            // 若大小不符，記錄警告並填充零
                            if debug_count < 5 {
                                log::info!("區塊 {} 的資料大小不符：預期 {}，實際 {}，填充零", block_index, BLOCK_BYTES, block_data.len());
                                debug_count += 1;
                            }
                            map_data.resize(map_data.len() + BLOCK_BYTES, 0);
                        }
                    }
                    None => {
                        // 無此區塊，填充零
                        map_data.resize(map_data.len() + BLOCK_BYTES, 0);
                    }
                }
            }

            println!("成功讀取地圖資料，大小: {} 位元組", map_data.len());
            Ok(map_data)
        } else {
            // 假設為原始 MUL 檔案
            println!("載入原始 MUL 檔案...");
            let loader = AssetLoader::from_path(map_path)?;
            let data = loader.as_slice().to_vec();
            println!("MUL 資料大小: {} 位元組", data.len());
            Ok(data)
        }
    }

    /// 載入靜態資料，回傳每個區塊的資料（若存在）。
    fn load_static_blocks(
        statics_path: &Path,
        staidx_path: &Path,
        total_blocks: usize,
    ) -> ConverterResult<Vec<Option<Vec<u8>>>> {
        println!("載入靜態資料: statics={:?}, staidx={:?}", statics_path, staidx_path);
        let loader = MulLoader::from_paths(staidx_path, statics_path)?;
        println!("MulLoader 建立成功，有效索引數量: {}", loader.valid_indices().len());

        let mut blocks = vec![None; total_blocks];
        for idx in loader.valid_indices() {
            if idx >= total_blocks {
                log::warn!("靜態索引 {} 超出總區塊數 {}，忽略", idx, total_blocks);
                continue;
            }
            match loader.read_data(idx) {
                Ok(data) => {
                    blocks[idx] = Some(data.to_vec());
                }
                Err(e) => {
                    log::warn!("讀取靜態索引 {} 時發生錯誤: {:?}", idx, e);
                }
            }
        }
        Ok(blocks)
    }

    /// 套用差分補丁至靜態區塊。
    fn apply_static_diff(
        _blocks: &mut Vec<Option<Vec<u8>>>,
        diff_path: &Path,
        _total_blocks: usize,
    ) -> ConverterResult<()> {
        log::info!("載入差分補丁檔案: {:?}", diff_path);
        // 差分補丁檔案為單一檔案，無索引。使用 RawMulLoader 讀取。
        let diff_loader = RawMulLoader::from_path(diff_path)?;
        let diff_data = diff_loader.as_slice();
        log::warn!("差分補丁合併尚未實作，忽略檔案: {:?} (大小: {} 位元組)", diff_path, diff_data.len());
        // TODO: 解析差分補丁格式並套用至 blocks
        Ok(())
    }


    /// 將資料分割為多個 Payload。
    fn split_into_payloads(
        data: &[u8],
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<Vec<Payload>> {
        const CHUNK_SIZE: usize = 64 * 1024; // 64 KB
        println!("分割資料，總大小: {} 位元組，區塊大小: {} 位元組", data.len(), CHUNK_SIZE);
        let mut payloads = Vec::new();
        for (i, chunk) in data.chunks(CHUNK_SIZE).enumerate() {
            println!("區塊 {}: 大小 {} 位元組", i, chunk.len());
            let payload = Payload::new(chunk.to_vec(), compression, level)?;
            payloads.push(payload);
        }
        println!("共產生 {} 個 Payload", payloads.len());
        Ok(payloads)
    }

    /// 建立空的 RPX 檔案（用於無地圖檔案的情況）。
    fn create_empty_rpx(
        output_path: &Path,
        compression: CompressionAlgorithm,
        level: u8,
    ) -> ConverterResult<()> {
        let payload = Payload::new(Vec::new(), compression, level)?;
        let chunk_size = Some(ResourceType::WorldMap.default_chunk_size());
        let zstd_level = Some(level);
        let rpx = RpxFile::new(
            ResourceType::WorldMap,
            compression,
            vec![payload],
            chunk_size,
            zstd_level,
        );
        let mut file = std::fs::File::create(output_path)?;
        rpx.write(&mut file)?;
        // 生成空的鏈接表
        let _ = LinkTable::generate_map_lookup(output_path, &[]);
        Ok(())
    }
}
