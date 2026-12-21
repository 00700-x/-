use anyhow::{bail, Result};
use game_core::boons::catalog::default_boon_catalog;
use game_core::boons::graph::BoonPrereq;
use game_core::combat::arena::{ARENA_HALF_H, ARENA_HALF_W};
use game_core::dialogue::{default_dialogues, HUB_NPCS};
use game_core::meta::default_arcana_catalog;
use game_core::room::layout::{blood_river_templates, ghost_market_templates, RoomTemplate};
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

fn main() -> Result<()> {
    // 1. 神敕校验
    let boons = default_boon_catalog();
    let boon_ids: HashSet<&str> = boons.iter().map(|b| b.id.as_str()).collect();
    if boon_ids.len() != boons.len() {
        bail!("存在重复的神敕 ID");
    }
    for b in &boons {
        if let Some(p) = &b.prereq {
            check_prereq(p, &boon_ids, &b.id)?;
        }
    }

    // 2. 双路线全部 8 大生态区（Route A 21 张 + Route B 12 张 = 33 张）房间校验
    let mut room_ids = HashSet::new();
    let gm = ghost_market_templates();
    let br = blood_river_templates();
    let wc = game_core::room::layout::wrongful_city_templates();
    let sl = game_core::room::layout::senluo_palace_templates();
    let pv = game_core::room::layout::paper_village_templates();
    let sr = game_core::room::layout::shu_road_templates();
    let ry = game_core::room::layout::ruined_yaochi_templates();
    let sg = game_core::room::layout::south_gate_templates();
    validate_rooms("鬼市灯街", &gm, &mut room_ids)?;
    validate_rooms("奈何血河", &br, &mut room_ids)?;
    validate_rooms("枉死城", &wc, &mut room_ids)?;
    validate_rooms("森罗大殿", &sl, &mut room_ids)?;
    validate_rooms("纸扎荒村", &pv, &mut room_ids)?;
    validate_rooms("雾锁蜀道", &sr, &mut room_ids)?;
    validate_rooms("破败瑶池", &ry, &mut room_ids)?;
    validate_rooms("南天门", &sg, &mut room_ids)?;

    // 3. 对话脚本校验
    let dialogues = default_dialogues();
    let npc_ids: HashSet<&str> = HUB_NPCS.iter().map(|(id, _)| *id).collect();
    let mut dlg_ids = HashSet::new();
    for d in &dialogues {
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
    let arcana = default_arcana_catalog();
    let mut arcana_ids = HashSet::new();
    for c in &arcana {
        if !arcana_ids.insert(&c.id) {
            bail!("存在重复的符箓 ID：`{}`", c.id);
        }
        if c.cost == 0 {
            bail!("符箓 `{}` 神识消耗必须大于 0", c.id);
        }
    }

    // 5. 天机卦象星盘（HexTree）校验
    let hex_nodes = game_core::hex_tree::default_hex_tree_catalog();
    let hex_ids: HashSet<&str> = hex_nodes.iter().map(|n| n.id.as_str()).collect();
    if hex_ids.len() != hex_nodes.len() {
        bail!("存在重复的星位 ID");
    }
    for n in &hex_nodes {
        if n.cost == 0 {
            bail!("星位 `{}` 消耗必须大于 0", n.id);
        }
        for req in &n.requires_any {
            if !hex_ids.contains(req.as_str()) {
                bail!("星位 `{}` 引用了不存在的前置星位 `{req}`", n.id);
            }
        }
    }

    let route_a = gm.len() + br.len() + wc.len() + sl.len();
    let route_b = pv.len() + sr.len() + ry.len() + sg.len();
    println!(
        "PASS: 校验通过 — 神敕 {} 个 | 房间 {} 张（Route A {} + Route B {}）| 对话 {} 条 | 命格符箓 {} 张 | 星位 {} 个",
        boons.len(),
        route_a + route_b,
        route_a,
        route_b,
        dialogues.len(),
        arcana.len(),
        hex_nodes.len()
    );
    Ok(())
}
