use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use thiserror::Error;

use crate::boons::graph::OwnedBoon;
use crate::combat::weapon::{WeaponAspectId, WeaponHammerId};
use crate::facts::WorldFacts;
use crate::hex_tree::HexTreeState;
use crate::meta::{ArcanaBoard, MetaSettings};
use crate::room::layout::{BiomeId, DoorReward, RouteId};

pub const SAVE_SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Error)]
pub enum SaveError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("RON serialize error: {0}")]
    Serialize(#[from] ron::Error),
    #[error("RON deserialize error: {0}")]
    Deserialize(#[from] ron::error::SpannedError),
    #[error("Unsupported save schema version: found {found}, expected {expected}")]
    SchemaMismatch { found: u32, expected: u32 },
}

/// 局外永久档（save_meta.ron）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaSave {
    pub schema_version: u32,
    pub facts: WorldFacts,
    pub arcana: ArcanaBoard,
    pub settings: MetaSettings,
}

impl Default for MetaSave {
    fn default() -> Self {
        Self {
            schema_version: SAVE_SCHEMA_VERSION,
            facts: WorldFacts::default(),
            arcana: ArcanaBoard::default(),
            settings: MetaSettings::default(),
        }
    }
}

/// 局内断点续玩快照档（save_run.ron）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunSave {
    pub schema_version: u32,
    pub seed: u64,
    #[serde(default)]
    pub route: RouteId,
    #[serde(default)]
    pub biome: BiomeId,
    pub depth: u32,
    pub current_reward: DoorReward,
    #[serde(default)]
    pub room_id: String,
    pub hp: f32,
    pub max_hp: f32,
    #[serde(default)]
    pub magick: Option<f32>,
    #[serde(default)]
    pub hex_charge: f32,
    #[serde(default)]
    pub death_defiances: u8,
    #[serde(default)]
    pub max_death_defiances: u8,
    pub coins: u32,
    pub kills: u32,
    pub rerolls_left: u32,
    #[serde(default)]
    pub weapon_aspect: WeaponAspectId,
    #[serde(default)]
    pub hammers: Vec<WeaponHammerId>,
    #[serde(default)]
    pub hex_tree: HexTreeState,
    pub boons: Vec<OwnedBoon>,
}

/// 原子写入：写临时文件 -> sync_all -> 原子重命名覆盖
pub fn save_ron_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), SaveError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = path.with_extension("ron.tmp");
    let text = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())?;
    {
        let mut f = File::create(&tmp_path)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp_path, path)?;
    Ok(())
}

pub fn load_meta(path: &Path) -> Result<MetaSave, SaveError> {
    let text = fs::read_to_string(path)?;
    let mut data: MetaSave = ron::from_str(&text)?;
    if !(1..=SAVE_SCHEMA_VERSION).contains(&data.schema_version) {
        return Err(SaveError::SchemaMismatch {
            found: data.schema_version,
            expected: SAVE_SCHEMA_VERSION,
        });
    }
    data.schema_version = SAVE_SCHEMA_VERSION;
    Ok(data)
}

pub fn load_run(path: &Path) -> Result<RunSave, SaveError> {
    let text = fs::read_to_string(path)?;
    let mut data: RunSave = ron::from_str(&text)?;
    if !(1..=SAVE_SCHEMA_VERSION).contains(&data.schema_version) {
        return Err(SaveError::SchemaMismatch {
            found: data.schema_version,
            expected: SAVE_SCHEMA_VERSION,
        });
    }
    data.schema_version = SAVE_SCHEMA_VERSION;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn atomic_meta_and_run_ron_roundtrip() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("youming_save_test_{nanos}"));
        let meta_path = dir.join("save_meta.ron");
        let run_path = dir.join("save_run.ron");

        let mut meta = MetaSave::default();
        meta.facts.set_flag("killed_by_boss_wuchang");
        meta.facts.inc_counter("death_count", 3);
        meta.settings.merit = 240;
        save_ron_atomic(&meta_path, &meta).unwrap();

        let loaded_meta = load_meta(&meta_path).unwrap();
        assert_eq!(loaded_meta.schema_version, SAVE_SCHEMA_VERSION);
        assert!(loaded_meta.facts.has_flag("killed_by_boss_wuchang"));
        assert_eq!(loaded_meta.facts.get_counter("death_count"), 3);
        assert_eq!(loaded_meta.settings.merit, 240);

        let mut hex_tree = HexTreeState::default();
        hex_tree.star_points = 3;
        hex_tree.unlocked.insert("hex_charge_fast".into());
        let run = RunSave {
            schema_version: SAVE_SCHEMA_VERSION,
            seed: 2026,
            route: RouteId::HeavenGate,
            biome: BiomeId::ShuRoad,
            depth: 2,
            current_reward: DoorReward::BoonThunder,
            room_id: "sr_02_combat".into(),
            hp: 82.0,
            max_hp: 135.0,
            magick: Some(42.5),
            hex_charge: 75.0,
            death_defiances: 1,
            max_death_defiances: 2,
            coins: 60,
            kills: 15,
            rerolls_left: 2,
            weapon_aspect: WeaponAspectId::IronFan,
            hammers: vec![WeaponHammerId::SwiftDashStrike],
            hex_tree,
            boons: Vec::new(),
        };
        save_ron_atomic(&run_path, &run).unwrap();
        let loaded_run = load_run(&run_path).unwrap();
        assert_eq!(loaded_run.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(loaded_run.route, RouteId::HeavenGate);
        assert_eq!(loaded_run.biome, BiomeId::ShuRoad);
        assert_eq!(loaded_run.room_id, "sr_02_combat");
        assert_eq!(loaded_run.magick, Some(42.5));
        assert!((loaded_run.hex_charge - 75.0).abs() < 0.01);
        assert_eq!(loaded_run.weapon_aspect, WeaponAspectId::IronFan);
        assert_eq!(loaded_run.hex_tree.star_points, 3);
        assert!(loaded_run.hex_tree.is_unlocked("hex_charge_fast"));
        assert_eq!(loaded_run.depth, 2);
        assert_eq!(loaded_run.coins, 60);

        // Verify legacy v1 save deserializes with defaults
        let v1_ron = r#"(
            schema_version: 1,
            seed: 99,
            depth: 3,
            current_reward: BoonStove,
            hp: 70.0,
            max_hp: 100.0,
            coins: 40,
            kills: 5,
            rerolls_left: 1,
            boons: [],
        )"#;
        fs::write(&run_path, v1_ron).unwrap();
        let migrated = load_run(&run_path).unwrap();
        assert_eq!(migrated.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(migrated.route, RouteId::Underworld);
        assert_eq!(migrated.biome, BiomeId::GhostMarket);
        assert_eq!(migrated.hex_tree.star_points, 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
