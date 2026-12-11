//! 資源轉換模組。
//!
//! 包含四個核心轉換器：
//! - `AttributeConverter`: 屬性與標誌位合併
//! - `LangConverter`: 多語言索引化
//! - `MapConverter`: 空間索引重構
//! - `StaticConverter`: 靜態物體聚合
//!
//! 以及四個整合包轉換器：
//! - `WorldMapConverter`: 世界地圖包（整合地圖、靜態、差分補丁）
//! - `PhysicsTraitsConverter`: 物理特徵包（整合 tiledata、行為標籤、色板）
//! - `MobRegistryConverter`: 生物註冊包（整合動畫、骨架、重定向定義）
//! - `StringTableConverter`: 字串表包（整合多語言字典、介面文本）

pub mod attribute;
pub mod lang;
pub mod map;
pub mod static_;
pub mod world_map;
pub mod physics_traits;
pub mod mob_registry;
pub mod string_table;
pub mod link_table;
pub mod animation;

/// 轉換器共用錯誤類型。
#[derive(thiserror::Error, Debug)]
pub enum ConverterError {
    #[error("載入資源失敗: {0}")]
    Load(#[from] crate::loader::LoaderError),
    #[error("寫入輸出失敗: {0}")]
    Io(#[from] std::io::Error),
    #[error("無效的資料格式: {0}")]
    InvalidFormat(String),
    #[error("內部錯誤: {0}")]
    Anyhow(#[from] anyhow::Error),
}

/// 轉換器共用結果類型。
pub type ConverterResult<T> = Result<T, ConverterError>;
