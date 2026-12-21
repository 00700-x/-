//! 一次性数据导出工具：把 Rust 源码中的硬编码内容表导出为 assets/data/*.ron。
//!
//! 导出后这些数据文件即成为唯一数据源；本工具保留用于结构升级时重新生成基线。

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use game_core::boons::catalog::default_boon_catalog;
use game_core::data_loader::{GameData, RoomCatalog};
use game_core::dialogue::default_dialogues;
use game_core::hex_tree::default_hex_tree_catalog;
use game_core::meta::default_arcana_catalog;
use game_core::room::layout::{
    blood_river_templates, ghost_market_templates, paper_village_templates,
    ruined_yaochi_templates, senluo_palace_templates, shu_road_templates, south_gate_templates,
    wrongful_city_templates,
};

fn dump<T: serde::Serialize>(dir: &PathBuf, name: &str, value: &T) -> Result<()> {
    let text = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .with_context(|| format!("序列化 {name} 失败"))?;
    let path = dir.join(name);
    fs::write(&path, text)
        .with_context(|| format!("写入 {} 失败", path.display()))?;
    let lines = fs::read_to_string(&path)
        .with_context(|| format!("回读 {} 失败", path.display()))?
        .lines()
        .count();
    println!("导出 {} （{lines} 行）", path.display());
    Ok(())
}

fn main() -> Result<()> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/data");
    fs::create_dir_all(&dir).with_context(|| format!("创建 {} 失败", dir.display()))?;

    let rooms = RoomCatalog {
        ghost_market: ghost_market_templates(),
        blood_river: blood_river_templates(),
        wrongful_city: wrongful_city_templates(),
        senluo_palace: senluo_palace_templates(),
        paper_village: paper_village_templates(),
        shu_road: shu_road_templates(),
        ruined_yaochi: ruined_yaochi_templates(),
        south_gate: south_gate_templates(),
    };

    let data = GameData {
        boons: default_boon_catalog(),
        rooms,
        dialogues: default_dialogues(),
        arcana: default_arcana_catalog(),
        hex_tree: default_hex_tree_catalog(),
    };

    dump(&dir, "boons.ron", &data.boons)?;
    dump(&dir, "rooms.ron", &data.rooms)?;
    dump(&dir, "dialogues.ron", &data.dialogues)?;
    dump(&dir, "arcana.ron", &data.arcana)?;
    dump(&dir, "hex_tree.ron", &data.hex_tree)?;

    println!(
        "完成：神敕 {} / 房间 {}（A {} + B {}）/ 对话 {} / 符箓 {} / 星位 {}",
        data.boons.len(),
        data.rooms.len(),
        data.rooms.route_a_len(),
        data.rooms.route_b_len(),
        data.dialogues.len(),
        data.arcana.len(),
        data.hex_tree.len()
    );
    Ok(())
}
