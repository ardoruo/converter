//! RPX 檔案標頭定義。

use std::io::{Read, Write};

/// 資源類型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum ResourceType {
    /// 地圖資料。
    Map = 0x01,
    /// 靜態物體資料。
    Static = 0x02,
    /// 圖塊屬性與標誌位。
    TileData = 0x03,
    /// 多語言文字索引。
    Cliloc = 0x04,
    /// 世界地圖包（整合地圖、靜態、差分補丁）。
    WorldMap = 0x05,
    /// 物理特徵包（整合 tiledata、行為標籤、色板）。
    PhysicsTraits = 0x06,
    /// 生物註冊包（整合動畫、骨架、重定向定義）。
    MobRegistry = 0x07,
    /// 字串表包（整合多語言字典、介面文本）。
    StringTable = 0x08,
    /// 其他未分類資源。
    Other = 0xFF,
}

impl Default for ResourceType {
    fn default() -> Self {
        ResourceType::Other
    }
}

impl ResourceType {
    /// 取得對應的魔數（Magic Number）。
    pub fn magic(&self) -> [u8; 4] {
        match self {
            ResourceType::WorldMap => *b"RPXM",
            ResourceType::MobRegistry => *b"RPXA",
            ResourceType::PhysicsTraits => *b"RPXP",
            ResourceType::StringTable => *b"RPXS",
            _ => *b"RPX\0", // 預設魔數（用於舊版資源類型）
        }
    }

    /// 取得預設區塊大小（單位：位元組）。
    pub fn default_chunk_size(&self) -> u32 {
        match self {
            ResourceType::WorldMap => 64 * 1024,      // 64 KB
            ResourceType::MobRegistry => 64 * 1024,   // 64 KB
            ResourceType::PhysicsTraits => 32 * 1024, // 32 KB
            ResourceType::StringTable => 16 * 1024,   // 16 KB
            _ => 64 * 1024, // 預設 64 KB
        }
    }
}

impl TryFrom<u8> for ResourceType {
    type Error = anyhow::Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0x01 => Ok(ResourceType::Map),
            0x02 => Ok(ResourceType::Static),
            0x03 => Ok(ResourceType::TileData),
            0x04 => Ok(ResourceType::Cliloc),
            0x05 => Ok(ResourceType::WorldMap),
            0x06 => Ok(ResourceType::PhysicsTraits),
            0x07 => Ok(ResourceType::MobRegistry),
            0x08 => Ok(ResourceType::StringTable),
            0xFF => Ok(ResourceType::Other),
            _ => anyhow::bail!("無效的資源類型: 0x{:02X}", value),
        }
    }
}

/// 壓縮演算法。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum CompressionAlgorithm {
    /// 未壓縮。
    None = 0x00,
    /// Zstd 壓縮。
    Zstd = 0x01,
}

impl Default for CompressionAlgorithm {
    fn default() -> Self {
        CompressionAlgorithm::Zstd
    }
}

impl TryFrom<u8> for CompressionAlgorithm {
    type Error = anyhow::Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0x00 => Ok(CompressionAlgorithm::None),
            0x01 => Ok(CompressionAlgorithm::Zstd),
            _ => anyhow::bail!("無效的壓縮演算法: 0x{:02X}", value),
        }
    }
}

/// RPX 檔案標頭（32 位元組，符合 RPX 統一資源封裝規範 v2026.4）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Header {
    /// 魔數（依資源類型而定：RPXM、RPXA、RPXP、RPXS）。
    pub magic: [u8; 4],
    /// 版本（目前為 1）。
    pub version: u32,
    /// 區塊大小（原始數據塊解壓後的目標尺寸，單位：位元組）。
    pub chunk_size: u32,
    /// 總區塊數（等於資料區塊數量）。
    pub total_chunks: u32,
    /// Zstd 壓縮等級（固定為 3）。
    pub zstd_level: u8,
    /// 保留欄位，必須為零。
    pub reserved: [u8; 15],
    /// 資源類型（僅用於內部識別，不寫入檔案）。
    #[serde(skip)]
    pub resource_type: ResourceType,
    /// 壓縮演算法（僅用於內部識別，不寫入檔案）。
    #[serde(skip)]
    pub compression: CompressionAlgorithm,
}

impl Default for Header {
    fn default() -> Self {
        Self {
            magic: *b"RPX\0",
            version: 1,
            chunk_size: 64 * 1024,
            total_chunks: 0,
            zstd_level: 3,
            reserved: [0; 15],
            resource_type: ResourceType::default(),
            compression: CompressionAlgorithm::default(),
        }
    }
}

impl Header {
    /// 建立新標頭。
    pub fn new(
        resource_type: ResourceType,
        compression: CompressionAlgorithm,
        total_chunks: u32,
        chunk_size: Option<u32>,
        zstd_level: Option<u8>,
    ) -> Self {
        let magic = resource_type.magic();
        let chunk_size = chunk_size.unwrap_or_else(|| resource_type.default_chunk_size());
        let zstd_level = zstd_level.unwrap_or(3);

        Self {
            magic,
            version: 1,
            chunk_size,
            total_chunks,
            zstd_level,
            reserved: [0; 15],
            resource_type,
            compression,
        }
    }

    /// 寫入標頭到寫入器（32 位元組）。
    pub fn write<W: Write>(&self, writer: &mut W) -> anyhow::Result<()> {
        writer.write_all(&self.magic)?;
        writer.write_all(&self.version.to_le_bytes())?;
        writer.write_all(&self.chunk_size.to_le_bytes())?;
        writer.write_all(&self.total_chunks.to_le_bytes())?;
        writer.write_all(&[self.zstd_level])?;
        writer.write_all(&self.reserved)?;
        Ok(())
    }

    /// 從讀取器讀取標頭（32 位元組）。
    pub fn read<R: Read>(reader: &mut R) -> anyhow::Result<Self> {
        let mut magic = [0u8; 4];
        reader.read_exact(&mut magic)?;

        // 根據魔數推斷資源類型
        let resource_type = match &magic {
            b"RPXM" => ResourceType::WorldMap,
            b"RPXA" => ResourceType::MobRegistry,
            b"RPXP" => ResourceType::PhysicsTraits,
            b"RPXS" => ResourceType::StringTable,
            b"RPX\0" => {
                // 舊版魔數，需要從後續欄位讀取 resource_type
                // 但新版規範已廢棄此魔數，此處僅為向下兼容
                // 實際 resource_type 將從後續讀取的欄位決定
                ResourceType::Other
            }
            _ => anyhow::bail!("無效的 RPX 魔數: {:?}", magic),
        };

        let mut version_buf = [0u8; 4];
        reader.read_exact(&mut version_buf)?;
        let version = u32::from_le_bytes(version_buf);

        let mut chunk_size_buf = [0u8; 4];
        reader.read_exact(&mut chunk_size_buf)?;
        let chunk_size = u32::from_le_bytes(chunk_size_buf);

        let mut total_chunks_buf = [0u8; 4];
        reader.read_exact(&mut total_chunks_buf)?;
        let total_chunks = u32::from_le_bytes(total_chunks_buf);

        let mut zstd_level_buf = [0u8; 1];
        reader.read_exact(&mut zstd_level_buf)?;
        let zstd_level = zstd_level_buf[0];

        let mut reserved = [0u8; 15];
        reader.read_exact(&mut reserved)?;

        // 對於舊版魔數 "RPX\0"，需要讀取額外欄位來確定 resource_type 與 compression
        // 但新版規範已不再使用，此處暫時設為預設值
        let compression = CompressionAlgorithm::Zstd;

        Ok(Self {
            magic,
            version,
            chunk_size,
            total_chunks,
            zstd_level,
            reserved,
            resource_type,
            compression,
        })
    }

    /// 取得資料區塊數量（與 total_chunks 相同）。
    pub fn num_payloads(&self) -> u32 {
        self.total_chunks
    }
}
