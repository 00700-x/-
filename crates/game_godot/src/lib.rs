use game_core::action::ActionKind;
use game_core::combat::arena::{
    CombatEvent, CombatSandbox, EnemyAiState, EnemyKind, FrameInput, HitElement, HubStationId,
    InteractOutcome, ARENA_HALF_H, ARENA_HALF_W,
};
use game_core::combat::weapon::WeaponAspectId;
use game_core::room::layout::{BiomeId, DoorReward, RoomKind, RouteId};
use game_core::save::{MetaSave, RunSave};
use game_core::state::{Overlay, RunFlow};
use glam::Vec2;
use godot::prelude::*;

struct YoumingGodotExtension;

#[gdextension]
unsafe impl ExtensionLibrary for YoumingGodotExtension {}

/// Godot 4 表现层与 `game_core::CombatSandbox` 之间的薄桥接节点：
/// - 单一权威逻辑源：全部移动、碰撞、伤害、AI、构筑与房间导演留在 Rust `game_core`；
/// - Godot 4 只负责 2.5D 等轴测 3D 渲染、水墨三渲二着色器、刀光粒子、音效与立绘 UI。
#[derive(GodotClass)]
#[class(base = Node)]
pub struct YoumingCoreBridge {
    base: Base<Node>,
    sandbox: CombatSandbox,
    has_run_save: bool,
}

#[godot_api]
impl INode for YoumingCoreBridge {
    fn init(base: Base<Node>) -> Self {
        let mut sandbox = CombatSandbox::new(0x2026_1225);
        sandbox.setup_hub_courtyard();
        Self {
            base,
            sandbox,
            has_run_save: false,
        }
    }
}

#[godot_api]
impl YoumingCoreBridge {
    /// 每次逻辑帧产生离散战斗事件时发出，供 Godot VFX/音效/镜头震动监听
    #[signal]
    fn combat_event_fired(event: VarDictionary);

    /// 返回忘川茶肆庭院
    #[func]
    pub fn reset_to_hub(&mut self) {
        self.sandbox.setup_hub_courtyard();
    }

    /// 开启新一轮出巡（route = "underworld" | "heaven"）
    #[func]
    pub fn start_run(&mut self, route: GString) {
        let r = match route.to_string().as_str() {
            "heaven" | "route_b" => RouteId::HeavenGate,
            _ => RouteId::Underworld,
        };
        self.sandbox.start_run_on_route(r);
    }

    /// 快速跳转指定生态区与房间类型（供开发期与 PoC 验收使用）
    #[func]
    pub fn jump_to_room(&mut self, biome: GString, kind: GString) -> bool {
        let Some(b) = parse_biome(&biome.to_string()) else {
            return false;
        };
        let Some(k) = parse_room_kind(&kind.to_string()) else {
            return false;
        };
        let events = self.sandbox.jump_to_biome(b, k);
        self.sandbox.state_stack.flow = match k {
            RoomKind::Boss => RunFlow::RoomBoss,
            RoomKind::Shop => RunFlow::RoomShop,
            RoomKind::Npc => RunFlow::RoomNpc,
            RoomKind::Combat | RoomKind::Elite => RunFlow::RoomCombat,
        };
        for ev in events {
            let dict = combat_event_to_dict(&ev);
            self.base_mut()
                .emit_signal("combat_event_fired", &[dict.to_variant()]);
        }
        true
    }

    /// 循环切换 4 种武器器灵形态（崔府君笔 / 钟馗锁链笔 / 玄铁折扇 / 勾魂双锁）
    #[func]
    pub fn cycle_weapon_aspect(&mut self) -> GString {
        let all = WeaponAspectId::ALL;
        let idx = all
            .iter()
            .position(|&w| w == self.sandbox.weapon_aspect)
            .unwrap_or(0);
        let next = all[(idx + 1) % all.len()];
        self.sandbox.set_weapon_aspect(next);
        GString::from(next.display_name())
    }

    /// 触发上下文交互（茶肆设施 / 双路线出征门 / 房间掉落物 / 出口门 / 商店货台）
    #[func]
    pub fn trigger_interact(&mut self) -> GString {
        match self.sandbox.interact(self.has_run_save) {
            Some(InteractOutcome::Consumed) => GString::from("consumed"),
            Some(InteractOutcome::ResumeRunRequested) => GString::from("resume_run"),
            None => GString::from("none"),
        }
    }

    #[func]
    pub fn pick_boon(&mut self, index: i32) -> bool {
        if index < 0 {
            return false;
        }
        self.sandbox.pick_draft(index as usize)
    }

    #[func]
    pub fn pick_hammer(&mut self, index: i32) -> bool {
        if index < 0 {
            return false;
        }
        self.sandbox.pick_hammer(index as usize)
    }

    #[func]
    pub fn pick_pom(&mut self, index: i32) -> bool {
        if index < 0 {
            return false;
        }
        self.sandbox.pick_pom_upgrade(index as usize)
    }

    #[func]
    pub fn advance_dialogue(&mut self) {
        self.sandbox.advance_dialogue();
    }

    #[func]
    pub fn close_active_overlay(&mut self) {
        if self.sandbox.active_dialogue.is_some() {
            self.sandbox.active_dialogue = None;
            self.sandbox.state_stack.pop_overlay();
        } else if self.sandbox.weapon_rack_open {
            self.sandbox.close_weapon_rack();
        } else if self.sandbox.arcana_open {
            self.sandbox.close_arcana_board();
        } else if self.sandbox.draft_pending {
            self.sandbox.close_draft();
        } else if self.sandbox.hammer_pending {
            self.sandbox.close_hammer_draft();
        } else if self.sandbox.pom_pending {
            self.sandbox.close_pom_upgrade();
        } else if self.sandbox.hub_overview_open {
            self.sandbox.toggle_hub_overview();
        }
    }

    #[func]
    pub fn return_to_hub_from_settlement(&mut self) {
        self.sandbox.return_to_hub();
    }

    /// 推进一个 60Hz 固定逻辑帧，返回本帧产生的全部战斗事件列表（同步发出信号）
    #[allow(clippy::too_many_arguments)]
    #[func]
    pub fn step_frame(
        &mut self,
        move_dir: Vector2,
        aim_dir: Vector2,
        attack_pressed: bool,
        attack_held: bool,
        special_pressed: bool,
        special_held: bool,
        cast_pressed: bool,
        cast_held: bool,
        dash_pressed: bool,
        dash_held: bool,
        hex_pressed: bool,
        interact_pressed: bool,
    ) -> Array<VarDictionary> {
        let input = FrameInput {
            move_dir: Vec2::new(move_dir.x, move_dir.y),
            aim_dir: Vec2::new(aim_dir.x, aim_dir.y),
            attack_pressed,
            attack_held,
            special_pressed,
            special_held,
            cast_pressed,
            cast_held,
            dash_pressed,
            dash_held,
            hex_pressed,
            interact_pressed,
        };
        let events = self.sandbox.tick(input);
        let mut out = Array::new();
        for ev in &events {
            let dict = combat_event_to_dict(ev);
            self.base_mut()
                .emit_signal("combat_event_fired", &[dict.to_variant()]);
            out.push(&dict);
        }
        out
    }

    /// 返回当前逻辑世界完整只读快照，供 Godot 3D 场景与 UI 同步渲染
    #[func]
    pub fn get_world_snapshot(&self) -> VarDictionary {
        let sb = &self.sandbox;
        let mut root = VarDictionary::new();

        root.set("flow", flow_str(sb.state_stack.flow));
        root.set("overlay", overlay_str(sb.state_stack.top_overlay()));
        root.set("biome", biome_id_str(sb.director.biome));
        root.set("biome_name", sb.director.biome.display_name());
        root.set("room_id", sb.current_room.id.as_str());
        root.set("room_name", sb.current_room.name.as_str());
        root.set("depth", sb.director.depth as i64);
        root.set("total_rooms", sb.director.total_rooms as i64);
        root.set("wave", sb.current_wave as i64);
        root.set("total_waves", sb.total_waves as i64);
        root.set("doors_unlocked", sb.doors_unlocked);
        root.set("coins", sb.coins as i64);
        root.set("kills", sb.kills as i64);
        root.set("merit", sb.meta_settings.merit as i64);
        root.set("weapon_id", weapon_id_str(sb.weapon_aspect));
        root.set("weapon_name", sb.weapon_aspect.display_name());
        root.set("dummy_dps", sb.dummy_dps.max(0.0));
        root.set("hitstop_frames", sb.hitstop_frames as i64);
        root.set("settlement_victory", sb.settlement_victory);
        root.set("settlement_reason", sb.settlement_reason.as_str());
        root.set("arena_half_w", ARENA_HALF_W);
        root.set("arena_half_h", ARENA_HALF_H);

        let prompt = if sb.state_stack.flow != RunFlow::Settlement && !sb.state_stack.is_combat_paused()
        {
            sb.nearest_interactable(self.has_run_save)
                .map(|t| t.prompt_text())
                .unwrap_or_default()
        } else {
            String::new()
        };
        root.set("interact_prompt", prompt.as_str());

        // 1. 主角快照
        let p = &sb.player;
        let mut player_d = VarDictionary::new();
        player_d.set("x", p.pos.x);
        player_d.set("y", p.pos.y);
        player_d.set("vx", p.vel.x);
        player_d.set("vy", p.vel.y);
        player_d.set("fx", p.facing.x);
        player_d.set("fy", p.facing.y);
        player_d.set("radius", p.radius);
        player_d.set("hp", p.hp.max(0.0));
        player_d.set("max_hp", p.max_hp);
        player_d.set("magick", p.magick.max(0.0));
        player_d.set("max_magick", p.max_magick);
        player_d.set("hex", p.hex_charge);
        player_d.set("hex_max", p.hex_max_charge);
        player_d.set("dash_charges", p.dash_charges as i64);
        player_d.set("max_dash_charges", p.max_dash_charges as i64);
        player_d.set("death_defiances", p.death_defiances as i64);
        player_d.set("max_death_defiances", p.max_death_defiances as i64);
        player_d.set("flash", p.flash_timer);
        player_d.set("invuln", p.is_invulnerable());
        player_d.set("sprinting", p.sprinting);
        player_d.set(
            "charge_ratio",
            (p.charge_time / CombatSandbox::CHARGE_THRESHOLD).clamp(0.0, 1.0),
        );
        if let Some(act) = &p.action {
            player_d.set("action", action_kind_str(act.kind));
            player_d.set("action_frame", act.frame as i64);
        } else {
            player_d.set("action", "idle");
            player_d.set("action_frame", 0i64);
        }
        root.set("player", &player_d);

        // 2. 敌人与练功木桩快照
        let mut enemies_arr: Array<VarDictionary> = Array::new();
        for e in &sb.enemies {
            let mut d = VarDictionary::new();
            d.set("id", e.id as i64);
            d.set("kind", enemy_kind_str(e.kind));
            d.set("name", e.kind.display_name());
            d.set("is_boss", e.kind.is_boss());
            d.set("is_dummy", e.kind.is_dummy());
            d.set("x", e.pos.x);
            d.set("y", e.pos.y);
            d.set("fx", e.facing.x);
            d.set("fy", e.facing.y);
            d.set("radius", e.radius);
            d.set("hp", e.hp.max(0.0));
            d.set("max_hp", e.max_hp);
            let (armor_cur, armor_max) = e
                .armor
                .as_ref()
                .map(|a| (a.current.max(0.0), a.max))
                .unwrap_or((0.0, 0.0));
            d.set("armor", armor_cur);
            d.set("max_armor", armor_max);
            d.set("ai_state", ai_state_str(e.ai_state));
            let windup_ratio = if e.ai_state == EnemyAiState::Windup && e.max_windup > 0.001 {
                (1.0 - e.state_timer / e.max_windup).clamp(0.0, 1.0)
            } else {
                0.0
            };
            d.set("windup_ratio", windup_ratio);
            d.set("flash", e.flash_timer);
            d.set("phase2", e.phase2);
            d.set("vulnerable", e.vulnerable_timer > 0.0);
            d.set("burning", e.karma_fire_stacks > 0);
            d.set("shocked", e.shock_timer > 0.0);
            d.set("snared", e.snare_timer > 0.0);
            enemies_arr.push(&d);
        }
        root.set("enemies", &enemies_arr);

        // 3. 房间障碍物与灯笼坐标
        let mut obs_arr: Array<VarDictionary> = Array::new();
        if sb.state_stack.flow != RunFlow::Hub {
            for o in &sb.current_room.obstacles {
                let mut d = VarDictionary::new();
                d.set("x", o.center.x);
                d.set("y", o.center.y);
                d.set("hx", o.half_size.x);
                d.set("hy", o.half_size.y);
                obs_arr.push(&d);
            }
        }
        root.set("obstacles", &obs_arr);

        let mut lanterns_arr: Array<VarDictionary> = Array::new();
        if sb.state_stack.flow == RunFlow::Hub {
            for pos in [
                Vec2::new(-430.0, 220.0),
                Vec2::new(430.0, 220.0),
                Vec2::new(-430.0, -220.0),
                Vec2::new(430.0, -220.0),
                Vec2::new(-180.0, 250.0),
                Vec2::new(180.0, 250.0),
            ] {
                let mut d = VarDictionary::new();
                d.set("x", pos.x);
                d.set("y", pos.y);
                lanterns_arr.push(&d);
            }
        } else {
            for pos in &sb.current_room.lanterns {
                let mut d = VarDictionary::new();
                d.set("x", pos.x);
                d.set("y", pos.y);
                lanterns_arr.push(&d);
            }
        }
        root.set("lanterns", &lanterns_arr);

        // 4. 茶肆庭院设施
        let mut stations_arr: Array<VarDictionary> = Array::new();
        if sb.state_stack.flow == RunFlow::Hub {
            for st in sb.hub_stations(self.has_run_save) {
                let mut d = VarDictionary::new();
                d.set("id", hub_station_str(st.id));
                d.set("x", st.pos.x);
                d.set("y", st.pos.y);
                d.set("label", st.label);
                d.set("radius", st.radius);
                stations_arr.push(&d);
            }
        }
        root.set("hub_stations", &stations_arr);

        // 5. 出口门
        let mut doors_arr: Array<VarDictionary> = Array::new();
        if sb.state_stack.flow != RunFlow::Hub {
            for door in &sb.doors {
                let mut d = VarDictionary::new();
                d.set("index", door.index as i64);
                d.set("x", door.pos.x);
                d.set("y", door.pos.y);
                d.set("reward", door_reward_str(door.reward));
                d.set("reward_label", door.reward.label());
                d.set("next_kind", door.next_kind.label());
                doors_arr.push(&d);
            }
        }
        root.set("doors", &doors_arr);

        // 6. 实体掉落物
        let mut pickup_d = VarDictionary::new();
        if let Some(pk) = &sb.pending_pickup {
            pickup_d.set("x", pk.pos.x);
            pickup_d.set("y", pk.pos.y);
            pickup_d.set("reward", door_reward_str(pk.reward));
            pickup_d.set("label", pk.reward.label());
        }
        root.set("pickup", &pickup_d);

        // 7. 法阵 / 危险爆区 / 波次召唤圈 / 弹幕
        let mut cast_arr: Array<VarDictionary> = Array::new();
        for cz in &sb.cast_zones {
            let mut d = VarDictionary::new();
            d.set("x", cz.pos.x);
            d.set("y", cz.pos.y);
            d.set("radius", cz.radius);
            d.set("remaining", cz.remaining);
            d.set("max_duration", cz.max_duration);
            d.set("is_fire", cz.is_fire);
            d.set("is_thunder", cz.is_thunder);
            d.set("is_wood", cz.is_wood);
            d.set("is_omega", cz.is_omega);
            cast_arr.push(&d);
        }
        root.set("cast_zones", &cast_arr);

        let mut hazard_arr: Array<VarDictionary> = Array::new();
        for hz in &sb.hazard_zones {
            let mut d = VarDictionary::new();
            d.set("x", hz.pos.x);
            d.set("y", hz.pos.y);
            d.set("radius", hz.radius);
            d.set(
                "progress",
                (1.0 - hz.timer / hz.max_timer.max(0.01)).clamp(0.0, 1.0),
            );
            hazard_arr.push(&d);
        }
        root.set("hazard_zones", &hazard_arr);

        let mut spawn_arr: Array<VarDictionary> = Array::new();
        for sp in &sb.pending_spawns {
            let mut d = VarDictionary::new();
            d.set("x", sp.pos.x);
            d.set("y", sp.pos.y);
            d.set("kind", enemy_kind_str(sp.kind));
            d.set(
                "progress",
                (1.0 - sp.timer / sp.max_timer.max(0.01)).clamp(0.0, 1.0),
            );
            spawn_arr.push(&d);
        }
        root.set("pending_spawns", &spawn_arr);

        let mut proj_arr: Array<VarDictionary> = Array::new();
        for pr in &sb.projectiles {
            let mut d = VarDictionary::new();
            d.set("x", pr.pos.x);
            d.set("y", pr.pos.y);
            d.set("radius", pr.radius);
            d.set("is_player", false);
            proj_arr.push(&d);
        }
        for pr in &sb.player_projectiles {
            let mut d = VarDictionary::new();
            d.set("x", pr.pos.x);
            d.set("y", pr.pos.y);
            d.set("radius", pr.radius);
            d.set("is_player", true);
            proj_arr.push(&d);
        }
        root.set("projectiles", &proj_arr);

        // 8. 弹窗选项数据（神敕三选一 / 欧冶神锤 / 灵石淬炼 / 对话）
        let mut options_arr: Array<VarDictionary> = Array::new();
        match sb.state_stack.top_overlay() {
            Some(Overlay::BoonDraft) => {
                for (i, opt) in sb.draft_options.iter().enumerate() {
                    let mut d = VarDictionary::new();
                    let rarity_str = format!("{:?}", opt.rarity);
                    d.set("index", i as i64);
                    d.set("title", opt.boon.name.as_str());
                    d.set("god", opt.boon.god.as_str());
                    d.set("rarity", rarity_str.as_str());
                    d.set("desc", opt.boon.summary.as_str());
                    options_arr.push(&d);
                }
            }
            Some(Overlay::HammerDraft) => {
                for (i, &h) in sb.hammer_options.iter().enumerate() {
                    let mut d = VarDictionary::new();
                    d.set("index", i as i64);
                    d.set("title", h.display_name());
                    d.set("god", "ouyezi");
                    d.set("rarity", h.tag());
                    d.set("desc", h.summary());
                    options_arr.push(&d);
                }
            }
            Some(Overlay::PomUpgrade) => {
                for (i, boon_id) in sb.pom_options.iter().enumerate() {
                    let name = sb
                        .catalog
                        .iter()
                        .find(|b| &b.id == boon_id)
                        .map(|b| b.name.as_str())
                        .unwrap_or(boon_id.as_str());
                    let cur_lv = sb
                        .boons
                        .owned
                        .iter()
                        .find(|o| &o.id == boon_id)
                        .map(|o| o.level)
                        .unwrap_or(1);
                    let mut d = VarDictionary::new();
                    let title_str = format!("{name} Lv.{cur_lv} → Lv.{}", cur_lv + 1);
                    d.set("index", i as i64);
                    d.set("title", title_str.as_str());
                    d.set("god", "pom");
                    d.set("rarity", "淬炼");
                    d.set("desc", "强化该神敕基础数值与触发效果");
                    options_arr.push(&d);
                }
            }
            Some(Overlay::Dialogue) => {
                if let Some((entry, idx)) = &sb.active_dialogue {
                    if let Some((speaker, line)) = entry.lines.get(*idx) {
                        let mut d = VarDictionary::new();
                        d.set("speaker", speaker.as_str());
                        d.set("line", line.as_str());
                        d.set("npc", entry.npc.as_str());
                        d.set("step", (*idx + 1) as i64);
                        d.set("total", entry.lines.len() as i64);
                        options_arr.push(&d);
                    }
                }
            }
            _ => {}
        }
        root.set("overlay_items", &options_arr);

        root
    }

    /// 导出局外存档 RON 字符串，供 Godot 写入 `user://save_meta.ron`
    #[func]
    pub fn export_meta_ron(&self) -> GString {
        let meta = self.sandbox.to_meta_save();
        ron::to_string(&meta)
            .map(|s| GString::from(s.as_str()))
            .unwrap_or_default()
    }

    /// 从 RON 字符串恢复局外存档
    #[func]
    pub fn import_meta_ron(&mut self, raw: GString) -> bool {
        if let Ok(meta) = ron::from_str::<MetaSave>(&raw.to_string()) {
            self.sandbox.apply_meta_save(meta);
            true
        } else {
            false
        }
    }

    #[func]
    pub fn export_run_ron(&self) -> GString {
        let run = self.sandbox.to_run_save();
        ron::to_string(&run)
            .map(|s| GString::from(s.as_str()))
            .unwrap_or_default()
    }

    #[func]
    pub fn import_run_ron(&mut self, raw: GString) -> bool {
        if let Ok(run) = ron::from_str::<RunSave>(&raw.to_string()) {
            self.sandbox.apply_run_save(run);
            self.has_run_save = true;
            true
        } else {
            false
        }
    }

    #[func]
    pub fn is_meta_dirty(&self) -> bool {
        self.sandbox.save_dirty_meta
    }

    #[func]
    pub fn clear_meta_dirty(&mut self) {
        self.sandbox.save_dirty_meta = false;
    }
}

fn combat_event_to_dict(ev: &CombatEvent) -> VarDictionary {
    let mut d = VarDictionary::new();
    match ev {
        CombatEvent::ActionStarted { kind, pos, dir } => {
            d.set("kind", "action_started");
            d.set("action", action_kind_str(*kind));
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("dx", dir.x);
            d.set("dy", dir.y);
        }
        CombatEvent::EnemyHit {
            enemy_id,
            pos,
            dir,
            damage,
            armored,
            heavy,
            backstab,
            crit,
            element_tag,
        } => {
            d.set("kind", "enemy_hit");
            d.set("enemy_id", *enemy_id as i64);
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("dx", dir.x);
            d.set("dy", dir.y);
            d.set("damage", *damage);
            d.set("armored", *armored);
            d.set("heavy", *heavy);
            d.set("backstab", *backstab);
            d.set("crit", *crit);
            d.set("element", hit_element_str(*element_tag));
        }
        CombatEvent::WallSlam { pos, damage } => {
            d.set("kind", "wall_slam");
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("damage", *damage);
        }
        CombatEvent::DeathDefiance { pos, remaining } => {
            d.set("kind", "death_defiance");
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("remaining", *remaining as i64);
        }
        CombatEvent::LightningArc { from, to } => {
            d.set("kind", "lightning_arc");
            d.set("from_x", from.x);
            d.set("from_y", from.y);
            d.set("to_x", to.x);
            d.set("to_y", to.y);
        }
        CombatEvent::FireDetonate { pos, radius } => {
            d.set("kind", "fire_detonate");
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("radius", *radius);
        }
        CombatEvent::OmegaCastDetonate { pos, radius } => {
            d.set("kind", "omega_cast_detonate");
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("radius", *radius);
        }
        CombatEvent::HazardDetonate { pos, radius } => {
            d.set("kind", "hazard_detonate");
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("radius", *radius);
        }
        CombatEvent::ArmorBreak { enemy_id, pos } => {
            d.set("kind", "armor_break");
            d.set("enemy_id", *enemy_id as i64);
            d.set("x", pos.x);
            d.set("y", pos.y);
        }
        CombatEvent::EnemyKilled {
            enemy_id,
            kind,
            pos,
        } => {
            d.set("kind", "enemy_killed");
            d.set("enemy_id", *enemy_id as i64);
            d.set("enemy_kind", enemy_kind_str(*kind));
            d.set("x", pos.x);
            d.set("y", pos.y);
        }
        CombatEvent::PlayerHit { pos, damage } => {
            d.set("kind", "player_hit");
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("damage", *damage);
        }
        CombatEvent::CastPlaced {
            pos,
            radius,
            is_fire,
            is_thunder,
            is_wood,
            is_omega,
        } => {
            d.set("kind", "cast_placed");
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("radius", *radius);
            d.set("is_fire", *is_fire);
            d.set("is_thunder", *is_thunder);
            d.set("is_wood", *is_wood);
            d.set("is_omega", *is_omega);
        }
        CombatEvent::HexCast { pos, radius } => {
            d.set("kind", "hex_cast");
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("radius", *radius);
        }
        CombatEvent::BossAssist { pos, label } => {
            d.set("kind", "boss_assist");
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("label", *label);
        }
        CombatEvent::WaveIncoming { wave, total_waves } => {
            d.set("kind", "wave_incoming");
            d.set("wave", *wave as i64);
            d.set("total_waves", *total_waves as i64);
        }
        CombatEvent::PickupSpawned { pos, reward } => {
            d.set("kind", "pickup_spawned");
            d.set("x", pos.x);
            d.set("y", pos.y);
            d.set("reward", door_reward_str(*reward));
            d.set("label", reward.label());
        }
        CombatEvent::RoomCleared { room_name, reward } => {
            d.set("kind", "room_cleared");
            d.set("room_name", room_name.as_str());
            d.set("reward", door_reward_str(*reward));
        }
        CombatEvent::RoomEntered { depth, total, name } => {
            d.set("kind", "room_entered");
            d.set("depth", *depth as i64);
            d.set("total", *total as i64);
            d.set("name", name.as_str());
        }
    }
    d
}

fn parse_biome(s: &str) -> Option<BiomeId> {
    match s {
        "ghost_market" => Some(BiomeId::GhostMarket),
        "blood_river" => Some(BiomeId::BloodRiver),
        "wrongful_city" => Some(BiomeId::WrongfulCity),
        "senluo_palace" => Some(BiomeId::SenluoPalace),
        "paper_village" => Some(BiomeId::PaperVillage),
        "shu_road" => Some(BiomeId::ShuRoad),
        "ruined_yaochi" => Some(BiomeId::RuinedYaochi),
        "south_gate" => Some(BiomeId::SouthGate),
        _ => None,
    }
}

fn parse_room_kind(s: &str) -> Option<RoomKind> {
    match s {
        "combat" => Some(RoomKind::Combat),
        "elite" => Some(RoomKind::Elite),
        "shop" => Some(RoomKind::Shop),
        "npc" => Some(RoomKind::Npc),
        "boss" => Some(RoomKind::Boss),
        _ => None,
    }
}

fn flow_str(f: RunFlow) -> &'static str {
    match f {
        RunFlow::MainMenu => "main_menu",
        RunFlow::Hub => "hub",
        RunFlow::RunInit => "run_init",
        RunFlow::RoomCombat => "combat",
        RunFlow::RoomShop => "shop",
        RunFlow::RoomNpc => "npc",
        RunFlow::RoomBoss => "boss",
        RunFlow::Settlement => "settlement",
    }
}

fn overlay_str(o: Option<Overlay>) -> &'static str {
    match o {
        None => "",
        Some(Overlay::BoonDraft) => "boon_draft",
        Some(Overlay::HammerDraft) => "hammer_draft",
        Some(Overlay::PomUpgrade) => "pom_upgrade",
        Some(Overlay::WeaponRack) => "weapon_rack",
        Some(Overlay::HubOverview) => "hub_overview",
        Some(Overlay::HexTree) => "hex_tree",
        Some(Overlay::Dialogue) => "dialogue",
        Some(Overlay::Pause) => "pause",
        Some(Overlay::BuildView) => "build_view",
        Some(Overlay::ArcanaBoard) => "arcana",
        Some(Overlay::DebugConsole) => "debug",
    }
}

fn biome_id_str(b: BiomeId) -> &'static str {
    match b {
        BiomeId::GhostMarket => "ghost_market",
        BiomeId::BloodRiver => "blood_river",
        BiomeId::WrongfulCity => "wrongful_city",
        BiomeId::SenluoPalace => "senluo_palace",
        BiomeId::PaperVillage => "paper_village",
        BiomeId::ShuRoad => "shu_road",
        BiomeId::RuinedYaochi => "ruined_yaochi",
        BiomeId::SouthGate => "south_gate",
    }
}

fn weapon_id_str(w: WeaponAspectId) -> &'static str {
    match w {
        WeaponAspectId::JudgeBrushCui => "judge_brush_cui",
        WeaponAspectId::JudgeBrushZhongKui => "judge_brush_zhongkui",
        WeaponAspectId::IronFan => "iron_fan",
        WeaponAspectId::SoulChains => "soul_chains",
    }
}

fn action_kind_str(k: ActionKind) -> &'static str {
    match k {
        ActionKind::Attack1 => "attack_1",
        ActionKind::Attack2 => "attack_2",
        ActionKind::Attack3 => "attack_3",
        ActionKind::DashStrike => "dash_strike",
        ActionKind::Special => "special",
        ActionKind::OmegaAttack => "omega_attack",
        ActionKind::OmegaSpecial => "omega_special",
        ActionKind::Cast => "cast",
        ActionKind::OmegaCast => "omega_cast",
        ActionKind::Dash => "dash",
        ActionKind::Hex => "hex",
    }
}

fn hit_element_str(e: HitElement) -> &'static str {
    match e {
        HitElement::Ink => "ink",
        HitElement::Thunder => "thunder",
        HitElement::Fire => "fire",
        HitElement::CinnabarSeal => "cinnabar_seal",
    }
}

fn ai_state_str(s: EnemyAiState) -> &'static str {
    match s {
        EnemyAiState::Chase => "chase",
        EnemyAiState::Windup => "windup",
        EnemyAiState::Attack => "attack",
        EnemyAiState::Stagger => "stagger",
        EnemyAiState::Recover => "recover",
    }
}

fn enemy_kind_str(k: EnemyKind) -> &'static str {
    match k {
        EnemyKind::TrainingDummy => "training_dummy",
        EnemyKind::PaperGrunt => "paper_grunt",
        EnemyKind::BronzeYaksha => "bronze_yaksha",
        EnemyKind::PaperEffigy => "paper_effigy",
        EnemyKind::MistCraneMinion => "mist_crane_minion",
        EnemyKind::FallenSoldier => "fallen_soldier",
        EnemyKind::HeavenGuard => "heaven_guard",
        EnemyKind::BlackGuard => "black_guard",
        EnemyKind::WhiteGuard => "white_guard",
        EnemyKind::RiverGod => "river_god",
        EnemyKind::ZhongKuiBoss => "zhongkui_boss",
        EnemyKind::YanluoBoss => "yanluo_boss",
        EnemyKind::PaperBrideBoss => "paper_bride_boss",
        EnemyKind::MistCraneBoss => "mist_crane_boss",
        EnemyKind::FallenImmortalBoss => "fallen_immortal_boss",
        EnemyKind::HeavenMarshalBoss => "heaven_marshal_boss",
    }
}

fn hub_station_str(id: HubStationId) -> &'static str {
    match id {
        HubStationId::WeaponRack => "weapon_rack",
        HubStationId::ArcanaAltar => "arcana_altar",
        HubStationId::Npc(npc) => npc,
        HubStationId::GateUnderworld => "gate_underworld",
        HubStationId::GateHeaven => "gate_heaven",
        HubStationId::ResumeRun => "resume_run",
    }
}

fn door_reward_str(r: DoorReward) -> &'static str {
    match r {
        DoorReward::BoonThunder => "boon_thunder",
        DoorReward::BoonStove => "boon_stove",
        DoorReward::BoonDragon => "boon_dragon",
        DoorReward::BoonWood => "boon_wood",
        DoorReward::BoonEarth => "boon_earth",
        DoorReward::BoonMoon => "boon_moon",
        DoorReward::CentaurHeart => "centaur_heart",
        DoorReward::PomOfPower => "pom_of_power",
        DoorReward::DaedalusHammer => "daedalus_hammer",
        DoorReward::IncenseCoin => "incense_coin",
        DoorReward::HealTea => "heal_tea",
        DoorReward::Shop => "shop",
        DoorReward::Npc => "npc",
        DoorReward::Boss => "boss",
        DoorReward::NextBiome => "next_biome",
        DoorReward::NoReward => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biome_and_room_parsers_cover_all_entries() {
        for (k, expected) in [
            ("ghost_market", BiomeId::GhostMarket),
            ("blood_river", BiomeId::BloodRiver),
            ("wrongful_city", BiomeId::WrongfulCity),
            ("senluo_palace", BiomeId::SenluoPalace),
            ("paper_village", BiomeId::PaperVillage),
            ("shu_road", BiomeId::ShuRoad),
            ("ruined_yaochi", BiomeId::RuinedYaochi),
            ("south_gate", BiomeId::SouthGate),
        ] {
            assert_eq!(parse_biome(k), Some(expected));
            assert_eq!(biome_id_str(expected), k);
        }
        assert_eq!(parse_room_kind("boss"), Some(RoomKind::Boss));
        assert_eq!(parse_room_kind("unknown"), None);
    }
}
