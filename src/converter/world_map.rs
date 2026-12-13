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
                // `map{i}xLegacyMUL.uop` 在 ClassicUO 是**獨立資料集**（`_filesMapX`），
                // 由 `LoadMap(i, useXFiles)` 整份切換，不是 map{i} 的擴充區塊；但檔名
                // 會被解析成同一個 map id，若納入會依目錄讀取順序蓋掉正式檔。
                // 決策：伺服器一律採用**非 X 資料集**（客戶端未啟用 `useXFiles` 時即為
                // 同一份資料），因此在此明確排除 X 變體。
                if rest.as_bytes().get(numeric_end) == Some(&b'x') {
                    None
                } else {
                    rest[..numeric_end].parse::<u8>().ok()
                }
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
    ///
    /// 兩種來源的最終契約相同：回傳**連續 land 串流**，長度恰為
    /// `total_blocks × 192`，順序為線性 block 索引 0..total_blocks。
    /// 任何不符（條目缺失、長度非 196 倍數、block 數不符）一律回傳錯誤，
    /// 絕不補零／截斷／略過——靜默修補會製造「幻象陸地」並讓整張圖位移。
    fn load_map_data(map_path: &Path) -> ConverterResult<Vec<u8>> {
        const LAND_BYTES: usize = 8 * 8 * 3; // 192
        const MUL_BLOCK_BYTES: usize = LAND_BYTES + 4; // 196（含 4 byte 區塊段頭）
        const BLOCKS_PER_ENTRY: usize = 4096; // 802,816 / 196

        let extension = map_path.extension().unwrap_or_default().to_string_lossy();
        let map_id = Self::extract_map_id(map_path).unwrap_or(0);
        let total_blocks = Self::total_blocks_for_map(map_id);
        let needed = total_blocks * LAND_BYTES;
        println!(
            "載入地圖資料: {:?}, 副檔名: {}, map_id: {}, 期望 block 數: {}",
            map_path, extension, map_id, total_blocks
        );

        let mut map_data = Vec::with_capacity(needed);
        if extension == "uop" {
            // 依「邏輯索引」組裝：以檔名雜湊定位條目 k，k 對應線性 block 區段
            // [k×4096, (k+1)×4096)，不依檔案 offset 排序（offset 順序 ≠ 邏輯順序）。
            let parser = UopParser::from_path(map_path)?;
            // 各張圖的 UOP 條目命名 secret 不同（實測：map0 用 `map0legacymul`，
            // map1..5 用 `map{m}legacymul`）。以 chunk 0 是否命中自動選定，選不到即失敗。
            let candidates = [
                format!("map{map_id}legacymul"),
                "map0legacymul".to_string(),
            ];
            let pattern = candidates
                .iter()
                .find(|pat| {
                    let h = UopParser::hash_for_entry(pat, 0, ".dat");
                    parser.get_entry(h).is_some()
                })
                .cloned()
                .ok_or_else(|| {
                    crate::converter::ConverterError::InvalidFormat(format!(
                        "地圖 {map_id} 找不到可用的 UOP 條目命名模式（已試 {candidates:?}）"
                    ))
                })?;
            println!("地圖 {map_id} 使用 UOP 模式: {pattern}");
            let chunks = total_blocks.div_ceil(BLOCKS_PER_ENTRY);
            let mut blocks_read = 0usize;
            for k in 0..chunks {
                let hash = UopParser::hash_for_entry(&pattern, k as u32, ".dat");
                if parser.get_entry(hash).is_none() {
                    return Err(crate::converter::ConverterError::InvalidFormat(format!(
                        "地圖 {map_id} 缺少 UOP 條目 {k}（hash={hash:016x}）"
                    )));
                }
                let stream = parser.read_file(hash)?;
                if stream.is_empty() || stream.len() % MUL_BLOCK_BYTES != 0 {
                    return Err(crate::converter::ConverterError::InvalidFormat(format!(
                        "地圖 {map_id} 條目 {k} 長度 {} 非 196 的整數倍",
                        stream.len()
                    )));
                }
                // 逐條目硬檢查：非最後一條必須剛好 4096 blocks，最後一條必須足夠覆蓋剩餘量。
                // 只檢查總數會讓「某條目偏短、另一條目偏長」在總數巧合相等時靜默位移。
                let blocks_in_entry = stream.len() / MUL_BLOCK_BYTES;
                let remaining_blocks = total_blocks - k * BLOCKS_PER_ENTRY;
                let expected_min = remaining_blocks.min(BLOCKS_PER_ENTRY);
                let is_last = k + 1 == chunks;
                if (is_last && blocks_in_entry < expected_min)
                    || (!is_last && blocks_in_entry != BLOCKS_PER_ENTRY)
                {
                    return Err(crate::converter::ConverterError::InvalidFormat(format!(
                        "地圖 {map_id} 條目 {k} block 數 {} 不符（期望 {}，last={is_last}）",
                        blocks_in_entry, expected_min
                    )));
                }
                for blk in stream.chunks_exact(MUL_BLOCK_BYTES) {
                    if blocks_read == total_blocks {
                        break;
                    }
                    map_data.extend_from_slice(&blk[4..]);
                    blocks_read += 1;
                }
                if blocks_read == total_blocks {
                    break;
                }
            }
            if blocks_read != total_blocks {
                return Err(crate::converter::ConverterError::InvalidFormat(format!(
                    "地圖 {map_id} block 數不符：實得 {blocks_read}，期望 {total_blocks}"
                )));
            }
        } else {
            // 原始 MUL：同樣是 196 byte/block（含段頭），必須剝除段頭後才對齊
            // `process_map` 的 192 byte 切片契約。
            let loader = AssetLoader::from_path(map_path)?;
            let raw = loader.as_slice();
            println!("MUL 資料大小: {} 位元組", raw.len());
            if raw.is_empty() || raw.len() % MUL_BLOCK_BYTES != 0 {
                return Err(crate::converter::ConverterError::InvalidFormat(format!(
                    "地圖 {map_id} MUL 長度 {} 非 196 的整數倍",
                    raw.len()
                )));
            }
            let blocks_in_file = raw.len() / MUL_BLOCK_BYTES;
            if blocks_in_file < total_blocks {
                return Err(crate::converter::ConverterError::InvalidFormat(format!(
                    "地圖 {map_id} MUL block 數不足：{blocks_in_file} < {total_blocks}"
                )));
            }
            for blk in raw.chunks_exact(MUL_BLOCK_BYTES).take(total_blocks) {
                map_data.extend_from_slice(&blk[4..]);
            }
        }

        if map_data.len() != needed {
            return Err(crate::converter::ConverterError::InvalidFormat(format!(
                "地圖 {map_id} land 串流長度不符：{} != {needed}",
                map_data.len()
            )));
        }
        println!("成功讀取地圖資料，大小: {} 位元組", map_data.len());
        Ok(map_data)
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
