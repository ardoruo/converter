//! `.rpx` 檔案格式定義與操作。
//!
//! 統一資源封裝結構 (RPX Spec) 包含：
//! - 檔案標頭 (Header)：魔數、版本、資源類型、壓縮演算法。
//! - 索引區 (Index Table)：固定長度的偏移量表，支援 O(1) 定址。
//! - 資料區 (Data Payloads)：經過 Zstd 區塊壓縮的原始二進制資料。

mod header;
mod index;
mod payload;

pub use header::{ResourceType, CompressionAlgorithm, Header};
pub use index::IndexTable;
pub use payload::Payload;

/// RPX 檔案完整表示。
#[derive(Debug)]
pub struct RpxFile {
    pub header: Header,
    pub index: IndexTable,
    pub payloads: Vec<Payload>,
}

impl RpxFile {
    /// 建立新的 RPX 檔案。
    pub fn new(
        resource_type: ResourceType,
        compression: CompressionAlgorithm,
        payloads: Vec<Payload>,
        chunk_size: Option<u32>,
        zstd_level: Option<u8>,
    ) -> Self {
        let index = IndexTable::from_payloads(&payloads);
        let header = Header::new(
            resource_type,
            compression,
            payloads.len() as u32,
            chunk_size,
            zstd_level,
        );
        Self {
            header,
            index,
            payloads,
        }
    }

    /// 將 RPX 檔案寫入給定的寫入器。
    pub fn write<W: std::io::Write>(&self, writer: &mut W) -> anyhow::Result<()> {
        self.header.write(writer)?;
        self.index.write(writer)?;
        for payload in &self.payloads {
            payload.write(writer)?;
        }
        Ok(())
    }

    /// 從讀取器讀取 RPX 檔案。
    pub fn read<R: std::io::Read>(reader: &mut R) -> anyhow::Result<Self> {
        let header = Header::read(reader)?;
        let index = IndexTable::read(reader, header.num_payloads())?;
        let mut payloads = Vec::with_capacity(header.num_payloads() as usize);
        for _ in 0..header.num_payloads() {
            payloads.push(Payload::read(reader)?);
        }
        Ok(Self {
            header,
            index,
            payloads,
        })
    }
}
