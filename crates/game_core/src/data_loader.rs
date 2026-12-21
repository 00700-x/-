//! 数据驱动的静态内容加载器。
//!
//! 所有游戏内容（神敕、房间、对话、符箓、星位）从 `assets/data/*.ron` 读取，
//! 逻辑代码不再硬编码内容表。加载失败一律 fail-fast 并报出具体文件与行列号，
//! 避免「改了配置但没生效」这类静默故障。

use std::fs;
use std::path::{Path, PathBuf};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use thiserror::Error;

use crate::boons::graph::BoonDef;
use crate::dialogue::DialogueEntry;
use crate::hex_tree::HexNode;
use crate::meta::ArcanaCard;
use crate::room::layout::{BiomeId, RoomTemplate};

/// 发布包中数据目录相对于运行目录的位置
pub const DATA_DIR: &str = "assets/data";
/// 开发期（从 crate 目录运行）时数据目录相对于 crate manifest 的位置
const DEV_DATA_DIR: &str = "../../assets/data";

#[derive(Debug, Error)]
pub enum DataError {
    #[error("无法定位数据目录，已尝试: {paths:?}")]
    DirNotFound { paths: Vec<PathBuf> },
    #[error("读取配置文件 `{path}` 失败")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("解析配置文件 `{path}` 失败（行列信息见下）：{source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: ron::error::SpannedError,
    },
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
    /// 从指定目录读取全部配置表
    pub fn load(dir: &Path) -> Result<Self, DataError> {
        Ok(Self {
            boons: read_ron(&dir.join("boons.ron"))?,
            rooms: read_ron(&dir.join("rooms.ron"))?,
            dialogues: read_ron(&dir.join("dialogues.ron"))?,
            arcana: read_ron(&dir.join("arcana.ron"))?,
            hex_tree: read_ron(&dir.join("hex_tree.ron"))?,
        })
    }

    /// 按候选路径顺序查找并加载：发布目录优先，开发目录兜底
    pub fn load_default() -> Result<Self, DataError> {
        let mut paths = vec![PathBuf::from(DATA_DIR)];
        paths.push(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(DEV_DATA_DIR),
        );
        for dir in &paths {
            if dir.is_dir() {
                return Self::load(dir);
            }
        }
        Err(DataError::DirNotFound { paths })
    }
}

fn read_ron<T: DeserializeOwned>(path: &Path) -> Result<T, DataError> {
    let text = fs::read_to_string(path).map_err(|source| DataError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    ron::from_str(&text).map_err(|source| DataError::Parse {
        path: path.to_path_buf(),
        source,
    })
}
