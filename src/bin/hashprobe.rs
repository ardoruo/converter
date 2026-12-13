//! 唯讀探針：以實測找出「檔名模式 × hash 位元組分組」的正確組合。
//! 目的：不靠源碼推論，直接用 UOP 檔案表的 113 個 hash 反推。
//! 執行：`RUSTFLAGS="" cargo run --bin hashprobe`

use ardor_converter::loader::uop::UopParser;
use std::collections::HashSet;

fn le32(s: &[u8], i: usize) -> u32 {
    u32::from(s[i + 3]) << 24 | u32::from(s[i + 2]) << 16 | u32::from(s[i + 1]) << 8 | u32::from(s[i])
}

/// 與 uop.rs 相同演算法，但三組 4-byte 的指派可置換。
/// perm = [→edi, →esi, →edx] 各取 g0/g1/g2。
fn hash_perm(filename: &str, perm: [usize; 3]) -> u64 {
    let s = filename.as_bytes();
    let mut eax: u32 = 0;
    let mut ecx: u32 = 0;
    let mut edx: u32;
    let mut ebx: u32;
    let mut esi: u32;
    let mut edi: u32;

    let base = s.len() as u32 + 0xDEADBEEF;
    ebx = base;
    edi = base;
    esi = base;

    let mut i = 0;
    while i + 12 < s.len() {
        let g = [le32(s, i), le32(s, i + 4), le32(s, i + 8)];
        edi = g[perm[0]].wrapping_add(edi);
        esi = g[perm[1]].wrapping_add(esi);
        edx = g[perm[2]].wrapping_sub(esi);

        edx = (edx.wrapping_add(ebx)) ^ (esi >> 28) ^ (esi << 4);
        esi = esi.wrapping_add(edi);
        edi = (edi.wrapping_sub(edx)) ^ (edx >> 26) ^ (edx << 6);
        edx = edx.wrapping_add(esi);
        esi = (esi.wrapping_sub(edi)) ^ (edi >> 24) ^ (edi << 8);
        edi = edi.wrapping_add(edx);
        ebx = (edx.wrapping_sub(esi)) ^ (esi >> 16) ^ (esi << 16);
        esi = esi.wrapping_add(edi);
        edi = (edi.wrapping_sub(ebx)) ^ (ebx >> 13) ^ (ebx << 19);
        ebx = ebx.wrapping_add(esi);
        esi = (esi.wrapping_sub(edi)) ^ (edi >> 28) ^ (edi << 4);
        edi = edi.wrapping_add(ebx);
        i += 12;
    }

    let remaining = s.len() - i;
    if remaining > 0 {
        let idx = i;
        if remaining >= 12 {
            esi = esi.wrapping_add(u32::from(s[idx + 11]) << 24);
        }
        if remaining >= 11 {
            esi = esi.wrapping_add(u32::from(s[idx + 10]) << 16);
        }
        if remaining >= 10 {
            esi = esi.wrapping_add(u32::from(s[idx + 9]) << 8);
        }
        if remaining >= 9 {
            esi = esi.wrapping_add(u32::from(s[idx + 8]));
        }
        if remaining >= 8 {
            edi = edi.wrapping_add(u32::from(s[idx + 7]) << 24);
        }
        if remaining >= 7 {
            edi = edi.wrapping_add(u32::from(s[idx + 6]) << 16);
        }
        if remaining >= 6 {
            edi = edi.wrapping_add(u32::from(s[idx + 5]) << 8);
        }
        if remaining >= 5 {
            edi = edi.wrapping_add(u32::from(s[idx + 4]));
        }
        if remaining >= 4 {
            ebx = ebx.wrapping_add(u32::from(s[idx + 3]) << 24);
        }
        if remaining >= 3 {
            ebx = ebx.wrapping_add(u32::from(s[idx + 2]) << 16);
        }
        if remaining >= 2 {
            ebx = ebx.wrapping_add(u32::from(s[idx + 1]) << 8);
        }
        if remaining >= 1 {
            ebx = ebx.wrapping_add(u32::from(s[idx]));
        }

        esi = (esi ^ edi).wrapping_sub((edi >> 18) ^ (edi << 14));
        ecx = (esi ^ ebx).wrapping_sub((esi >> 21) ^ (esi << 11));
        edi = (edi ^ ecx).wrapping_sub((ecx >> 7) ^ (ecx << 25));
        esi = (esi ^ edi).wrapping_sub((edi >> 16) ^ (edi << 16));
        edx = (esi ^ ecx).wrapping_sub((esi >> 28) ^ (esi << 4));
        edi = (edi ^ edx).wrapping_sub((edx >> 18) ^ (edx << 14));
        eax = (esi ^ edi).wrapping_sub((edi >> 8) ^ (edi << 24));

        return ((edi as u64) << 32) | (eax as u64);
    }

    ((esi as u64) << 32) | (eax as u64)
}

fn main() {
    // 以實測找出每張圖的條目命名模式（各 UOP 的 secret 可能不同）。
    let base = "/Users/lai/Game/Ultima Online Classic";
    for m in 0..=5u32 {
        let path = format!("{base}/map{m}LegacyMUL.uop");
        let Ok(parser) = UopParser::from_path(&path) else {
            println!("map{m}: 無法開啟");
            continue;
        };
        let table: HashSet<u64> = parser.hashes().into_iter().collect();
        let pats = [
            "build/map0legacymul/{k:08}.dat".to_string(),
            format!("build/map{m}legacymul/{{k:08}}.dat"),
            format!("build/map{m}LegacyMUL/{{k:08}}.dat"),
            format!("build/map{m}/{{k:08}}.dat"),
        ];
        let mut best: (usize, String) = (0, String::new());
        for pat in pats {
            let mut hits = 0;
            for k in 0..200u32 {
                let name = pat.replace("{k:08}", &format!("{k:08}"));
                if table.contains(&hash_perm(&name, [1, 2, 0])) {
                    hits += 1;
                }
            }
            if hits > best.0 {
                best = (hits, pat);
            }
        }
        println!("map{m}: 條目={} 最佳命中={}/200 pattern={}", table.len(), best.0, best.1);
    }
}
