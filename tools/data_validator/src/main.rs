use anyhow::{bail, Result};
use game_core::boons::graph::BoonPrereq;
use game_core::combat::arena::{ARENA_HALF_H, ARENA_HALF_W};
use game_core::data_loader::{embedded_source, DataError, GameData, ALL_SOURCES};
use game_core::dialogue::HUB_NPCS;
use game_core::room::layout::RoomTemplate;
use std::collections::HashSet;

fn check_prereq(prereq: &BoonPrereq, boon_ids: &HashSet<&str>, owner: &str) -> Result<()> {
    match prereq {
        BoonPrereq::HasBoon(id) => {
            if !boon_ids.contains(id.as_str()) {
                bail!("神敕 `{owner}` 引用了不存在的前置神敕 `{id}`");
            }
        }
        BoonPrereq::HasElementCount { element, min } => {
            if *min == 0 || element.is_empty() {
                bail!("神敕 `{owner}` 的元素共鸣条件无效");
            }
        }
        BoonPrereq::All(list) | BoonPrereq::Any(list) => {
            for p in list {
                check_prereq(p, boon_ids, owner)?;
            }
        }
        BoonPrereq::HasAnyInGod(g) => {
            if g.is_empty() {
                bail!("神敕 `{owner}` 引用了空神明阵营");
            }
        }
    }
    Ok(())
}

fn validate_rooms(label: &str, rooms: &[RoomTemplate], seen: &mut HashSet<String>) -> Result<()> {
    for r in rooms {
        if !seen.insert(r.id.clone()) {
            bail!("[{label}] 房间 ID 重复：`{}`", r.id);
        }
        if r.player_spawn.x.abs() >= ARENA_HALF_W || r.player_spawn.y.abs() >= ARENA_HALF_H {
            bail!("[{label}] 房间 `{}` 出生点越界：{:?}", r.id, r.player_spawn);
        }
        for sp in &r.enemy_spawns {
            if sp.x.abs() >= ARENA_HALF_W || sp.y.abs() >= ARENA_HALF_H {
                bail!("[{label}] 房间 `{}` 刷怪点越界：{:?}", r.id, sp);
            }
        }
        for obs in &r.obstacles {
            if (obs.center.x.abs() + obs.half_size.x) > ARENA_HALF_W
                || (obs.center.y.abs() + obs.half_size.y) > ARENA_HALF_H
            {
                bail!("[{label}] 房间 `{}` 石柱障碍越界：{:?}", r.id, obs.center);
            }
        }
    }
    Ok(())
}

/// 校验磁盘 RON 与编译期嵌入内容一致，防止「改了配置忘重编译」导致游戏读旧数据
fn check_embedded_in_sync() -> Result<()> {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    // data_validator 位于 tools/data_validator，workspace 根在 ../../ 
    let workspace = manifest.join("../..");
    for name in ALL_SOURCES {
        let disk = std::fs::read_to_string(workspace.join(name))
            .map_err(|e| anyhow::anyhow!("读取磁盘配置 `{name}` 失败: {e}"))?;
        let embedded = embedded_source(name)
            .ok_or_else(|| anyhow::anyhow!("数据源 `{name}` 缺少编译期嵌入内容"))?;
        if disk != embedded {
            return Err(DataError::OutOfSync {
                name: (*name).to_string(),
                detail: "磁盘文件与二进制中的嵌入数据不同".to_string(),
            }
            .into());
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    // 1. 先确认磁盘配置与编译期嵌入一致（跨平台统一读嵌入数据的安全网）
    check_embedded_in_sync()?;

    // 从编译期嵌入的 RON 加载全部静态内容（加载失败会报出数据源名与行列号）
    let data = GameData::load_default()?;

    // 1. 神敕校验
    let boon_ids: HashSet<&str> = data.boons.iter().map(|b| b.id.as_str()).collect();
    if boon_ids.len() != data.boons.len() {
        bail!("存在重复的神敕 ID");
    }
    for b in &data.boons {
        if let Some(p) = &b.prereq {
            check_prereq(p, &boon_ids, &b.id)?;
        }
    }

    // 2. 双路线全部生态区房间校验（数据驱动，数量不再写死）
    let mut room_ids = HashSet::new();
    validate_rooms("鬼市灯街", &data.rooms.ghost_market, &mut room_ids)?;
    validate_rooms("奈何血河", &data.rooms.blood_river, &mut room_ids)?;
    validate_rooms("枉死城", &data.rooms.wrongful_city, &mut room_ids)?;
    validate_rooms("森罗大殿", &data.rooms.senluo_palace, &mut room_ids)?;
    validate_rooms("纸扎荒村", &data.rooms.paper_village, &mut room_ids)?;
    validate_rooms("雾锁蜀道", &data.rooms.shu_road, &mut room_ids)?;
    validate_rooms("破败瑶池", &data.rooms.ruined_yaochi, &mut room_ids)?;
    validate_rooms("南天门", &data.rooms.south_gate, &mut room_ids)?;

    // 3. 对话脚本校验
    let npc_ids: HashSet<&str> = HUB_NPCS.iter().map(|(id, _)| *id).collect();
    let mut dlg_ids = HashSet::new();
    for d in &data.dialogues {
        if !dlg_ids.insert(&d.id) {
            bail!("存在重复的对话 ID：`{}`", d.id);
        }
        if !npc_ids.contains(d.npc.as_str()) {
            bail!("对话 `{}` 引用了未知 NPC：`{}`", d.id, d.npc);
        }
        if d.lines.is_empty() {
            bail!("对话 `{}` 台词为空", d.id);
        }
    }

    // 4. 命格符盘校验
    let mut arcana_ids = HashSet::new();
    for c in &data.arcana {
        if !arcana_ids.insert(&c.id) {
            bail!("存在重复的符箓 ID：`{}`", c.id);
        }
        if c.cost == 0 {
            bail!("符箓 `{}` 神识消耗必须大于 0", c.id);
        }
    }

    // 5. 天机卦象星盘（HexTree）校验
    let hex_ids: HashSet<&str> = data.hex_tree.iter().map(|n| n.id.as_str()).collect();
    if hex_ids.len() != data.hex_tree.len() {
        bail!("存在重复的星位 ID");
    }
    for n in &data.hex_tree {
        if n.cost == 0 {
            bail!("星位 `{}` 消耗必须大于 0", n.id);
        }
        for req in &n.requires_any {
            if !hex_ids.contains(req.as_str()) {
                bail!("星位 `{}` 引用了不存在的前置星位 `{req}`", n.id);
            }
        }
    }

    println!(
        "PASS: 校验通过 — 神敕 {} 个 | 房间 {} 张（Route A {} + Route B {}）| 对话 {} 条 | 命格符箓 {} 张 | 星位 {} 个",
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
