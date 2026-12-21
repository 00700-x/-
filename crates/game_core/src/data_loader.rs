//! 数据驱动的静态内容加载器。
//!
//! 所有游戏内容（神敕、房间、对话、符箓、星位）以 `assets/data/*.ron` 为唯一数据源。
//!
//! # 为什么编译期嵌入
//! 生产运行时通过 `include_str!` 把 RON 编译进二进制（[`GameData::embedded`]），
//! 彻底消除运行时路径依赖。这样 Windows / Linux / Android 行为完全一致——
//! 尤其是 Android：cargo-apk 打包进 APK 的 assets 不是普通文件系统路径，
//! 用 `std::fs` 按相对路径读取会失败，而编译期嵌入不受影响。
//!
//! 文件系统加载 [`GameData::load`] 仍保留给校验工具与开发期使用；
//! [`data_validator`] 会同时校验磁盘 RON 与嵌入内容一致，防止「改了 RON 忘重编译」。

use std::fs;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::boons::graph::BoonDef;
use crate::dialogue::DialogueEntry;
use crate::hex_tree::HexNode;
use crate::meta::ArcanaCard;
use crate::room::layout::{BiomeId, RoomTemplate};

// 编译期嵌入：路径相对于本文件 crates/game_core/src/data_loader.rs
const EMBEDDED_BOONS: &str = include_str!("../../../assets/data/boons.ron");
const EMBEDDED_ROOMS: &str = include_str!("../../../assets/data/rooms.ron");
const EMBEDDED_DIALOGUES: &str = include_str!("../../../assets/data/dialogues.ron");
const EMBEDDED_ARCANA: &str = include_str!("../../../assets/data/arcana.ron");
const EMBEDDED_HEX_TREE: &str = include_str!("../../../assets/data/hex_tree.ron");

/// 数据源名称常量，供错误信息与一致性校验使用
pub const SOURCE_BOONS: &str = "assets/data/boons.ron";
pub const SOURCE_ROOMS: &str = "assets/data/rooms.ron";
pub const SOURCE_DIALOGUES: &str = "assets/data/dialogues.ron";
pub const SOURCE_ARCANA: &str = "assets/data/arcana.ron";
pub const SOURCE_HEX_TREE: &str = "assets/data/hex_tree.ron";
pub const ALL_SOURCES: &[&str] = &[
    SOURCE_BOONS,
    SOURCE_ROOMS,
    SOURCE_DIALOGUES,
    SOURCE_ARCANA,
    SOURCE_HEX_TREE,
];

#[derive(Debug, Error)]
pub enum DataError {
    #[error("读取配置文件 `{path}` 失败")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("解析配置 `{name}` 失败（行列信息见下）：{source}")]
    Parse {
        name: String,
        #[source]
        source: ron::error::SpannedError,
    },
    #[error("配置 `{name}` 的磁盘内容与编译期嵌入内容不一致：{detail}。请重新编译以更新嵌入数据。")]
    OutOfSync { name: String, detail: String },
}

/// 按生态区分组的房间模板目录
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoomCatalog {
    pub ghost_market: Vec<RoomTemplate>,
    pub blood_river: Vec<RoomTemplate>,
    pub wrongful_city: Vec<RoomTemplate>,
    pub senluo_palace: Vec<RoomTemplate>,
    pub paper_village: Vec<RoomTemplate>,
    pub shu_road: Vec<RoomTemplate>,
    pub ruined_yaochi: Vec<RoomTemplate>,
    pub south_gate: Vec<RoomTemplate>,
}

impl RoomCatalog {
    pub fn for_biome(&self, biome: BiomeId) -> &[RoomTemplate] {
        match biome {
            BiomeId::GhostMarket => &self.ghost_market,
            BiomeId::BloodRiver => &self.blood_river,
            BiomeId::WrongfulCity => &self.wrongful_city,
            BiomeId::SenluoPalace => &self.senluo_palace,
            BiomeId::PaperVillage => &self.paper_village,
            BiomeId::ShuRoad => &self.shu_road,
            BiomeId::RuinedYaochi => &self.ruined_yaochi,
            BiomeId::SouthGate => &self.south_gate,
        }
    }

    pub fn len(&self) -> usize {
        self.ghost_market.len()
            + self.blood_river.len()
            + self.wrongful_city.len()
            + self.senluo_palace.len()
            + self.paper_village.len()
            + self.shu_road.len()
            + self.ruined_yaochi.len()
            + self.south_gate.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn route_a_len(&self) -> usize {
        self.ghost_market.len()
            + self.blood_river.len()
            + self.wrongful_city.len()
            + self.senluo_palace.len()
    }

    pub fn route_b_len(&self) -> usize {
        self.len() - self.route_a_len()
    }
}

/// 全部静态游戏内容的聚合容器
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameData {
    pub boons: Vec<BoonDef>,
    pub rooms: RoomCatalog,
    pub dialogues: Vec<DialogueEntry>,
    pub arcana: Vec<ArcanaCard>,
    pub hex_tree: Vec<HexNode>,
}

impl GameData {
    /// 从编译期嵌入的 RON 加载（生产主路径）。
    ///
    /// 零运行时文件依赖，Windows / Linux / Android 行为完全一致。
    /// RON 语法错误会在解析时 fail-fast，报出数据源名称与行列号。
    pub fn embedded() -> Result<Self, DataError> {
        Ok(Self {
            boons: parse_ron(EMBEDDED_BOONS, SOURCE_BOONS)?,
            rooms: parse_ron(EMBEDDED_ROOMS, SOURCE_ROOMS)?,
            dialogues: parse_ron(EMBEDDED_DIALOGUES, SOURCE_DIALOGUES)?,
            arcana: parse_ron(EMBEDDED_ARCANA, SOURCE_ARCANA)?,
            hex_tree: parse_ron(EMBEDDED_HEX_TREE, SOURCE_HEX_TREE)?,
        })
    }

    /// 从磁盘目录的 RON 文件加载（开发期 / 校验工具用）。
    pub fn load(dir: &Path) -> Result<Self, DataError> {
        Ok(Self {
            boons: read_ron(&dir.join("boons.ron"), SOURCE_BOONS)?,
            rooms: read_ron(&dir.join("rooms.ron"), SOURCE_ROOMS)?,
            dialogues: read_ron(&dir.join("dialogues.ron"), SOURCE_DIALOGUES)?,
            arcana: read_ron(&dir.join("arcana.ron"), SOURCE_ARCANA)?,
            hex_tree: read_ron(&dir.join("hex_tree.ron"), SOURCE_HEX_TREE)?,
        })
    }

    /// 默认加载：走编译期嵌入，跨所有平台一致。
    pub fn load_default() -> Result<Self, DataError> {
        Self::embedded()
    }
}

fn parse_ron<T: DeserializeOwned>(text: &str, name: &str) -> Result<T, DataError> {
    ron::from_str(text).map_err(|source| DataError::Parse {
        name: name.to_string(),
        source,
    })
}

fn read_ron<T: DeserializeOwned>(path: &Path, logical_name: &str) -> Result<T, DataError> {
    let text = fs::read_to_string(path).map_err(|source| DataError::Read {
        path: path.display().to_string(),
        source,
    })?;
    parse_ron(&text, logical_name)
}

/// 取某个数据源的编译期嵌入原文（供一致性校验）
pub fn embedded_source(name: &str) -> Option<&'static str> {
    match name {
        SOURCE_BOONS => Some(EMBEDDED_BOONS),
        SOURCE_ROOMS => Some(EMBEDDED_ROOMS),
        SOURCE_DIALOGUES => Some(EMBEDDED_DIALOGUES),
        SOURCE_ARCANA => Some(EMBEDDED_ARCANA),
        SOURCE_HEX_TREE => Some(EMBEDDED_HEX_TREE),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_data_parses() {
        let data = GameData::embedded().expect("编译期嵌入的 RON 必须能解析");
        assert!(!data.boons.is_empty(), "神敕表不能为空");
        assert!(!data.rooms.is_empty(), "房间表不能为空");
        assert!(!data.dialogues.is_empty(), "对话表不能为空");
        assert!(!data.hex_tree.is_empty(), "星位表不能为空");
    }

    #[test]
    fn all_sources_have_embedded_text() {
        for name in ALL_SOURCES {
            assert!(
                embedded_source(name).is_some(),
                "数据源 `{name}` 缺少编译期嵌入内容"
            );
        }
    }
}
