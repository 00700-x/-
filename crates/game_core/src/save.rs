use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use thiserror::Error;

use crate::boons::graph::OwnedBoon;
use crate::facts::WorldFacts;
use crate::meta::{ArcanaBoard, MetaSettings};
use crate::room::layout::DoorReward;

pub const SAVE_SCHEMA_VERSION: u32 = 1;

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
    pub depth: u32,
    pub current_reward: DoorReward,
    pub hp: f32,
    pub max_hp: f32,
    pub coins: u32,
    pub kills: u32,
    pub rerolls_left: u32,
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
    let data: MetaSave = ron::from_str(&text)?;
    if data.schema_version != SAVE_SCHEMA_VERSION {
        return Err(SaveError::SchemaMismatch {
            found: data.schema_version,
            expected: SAVE_SCHEMA_VERSION,
        });
    }
    Ok(data)
}

pub fn load_run(path: &Path) -> Result<RunSave, SaveError> {
    let text = fs::read_to_string(path)?;
    let data: RunSave = ron::from_str(&text)?;
    if data.schema_version != SAVE_SCHEMA_VERSION {
        return Err(SaveError::SchemaMismatch {
            found: data.schema_version,
            expected: SAVE_SCHEMA_VERSION,
        });
    }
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
        save_ron_atomic(&meta_path, &meta).unwrap();

        let loaded_meta = load_meta(&meta_path).unwrap();
        assert_eq!(loaded_meta.schema_version, SAVE_SCHEMA_VERSION);
        assert!(loaded_meta.facts.has_flag("killed_by_boss_wuchang"));
        assert_eq!(loaded_meta.facts.get_counter("death_count"), 3);

        let run = RunSave {
            schema_version: SAVE_SCHEMA_VERSION,
            seed: 2026,
            depth: 4,
            current_reward: DoorReward::BoonThunder,
            hp: 82.0,
            max_hp: 135.0,
            coins: 60,
            kills: 15,
            rerolls_left: 2,
            boons: Vec::new(),
        };
        save_ron_atomic(&run_path, &run).unwrap();
        let loaded_run = load_run(&run_path).unwrap();
        assert_eq!(loaded_run.depth, 4);
        assert_eq!(loaded_run.coins, 60);

        let _ = fs::remove_dir_all(&dir);
    }
}
