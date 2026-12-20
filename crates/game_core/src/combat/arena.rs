use glam::Vec2;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

use crate::action::{
    can_cancel, next_combo_attack, ActionFrameData, ActionInput, ActionKind, ActionPhase,
    InputBuffer,
};
use crate::boons::catalog::default_boon_catalog;
use crate::boons::draft::{generate_draft, DraftOption};
use crate::boons::graph::{BoonDef, BoonLoadout, BoonRarity};
use crate::combat::armor::Armor;
use crate::combat::context::{DamageContext, DamageTraceStep, SourceKind};
use crate::combat::pipeline::{resolve_damage, DamageModifier};
use crate::rng::SeededRngSet;

pub const FIXED_DT: f32 = 1.0 / 60.0;
pub const ARENA_HALF_W: f32 = 520.0;
pub const ARENA_HALF_H: f32 = 285.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct FrameInput {
    pub move_dir: Vec2,
    pub aim_dir: Vec2,
    pub attack_pressed: bool,
    pub attack_held: bool,
    pub special_pressed: bool,
    pub special_held: bool,
    pub cast_pressed: bool,
    pub dash_pressed: bool,
    pub dash_held: bool,
    pub hex_pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnemyKind {
    /// 纸扎游卒：近战杂兵，无护甲，吃硬直与击退
    PaperGrunt,
    /// 铜甲夜叉：重甲冲锋怪，破甲前霸体，破甲触发大硬直
    BronzeYaksha,
}

impl EnemyKind {
    pub fn display_name(self) -> &'static str {
        match self {
            EnemyKind::PaperGrunt => "纸扎游卒",
            EnemyKind::BronzeYaksha => "铜甲夜叉",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyAiState {
    Chase,
    Windup,
    Attack,
    Stagger,
    Recover,
}

#[derive(Debug, Clone)]
pub struct Enemy {
    pub id: u32,
    pub kind: EnemyKind,
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing: Vec2,
    pub radius: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub armor: Option<Armor>,
    pub ai_state: EnemyAiState,
    pub state_timer: f32,
    pub flash_timer: f32,
    pub attack_hit_player: bool,
    pub slow_timer: f32,
    /// 判官笔第 3 段留下的「墨迹」标记
    pub ink_mark_timer: f32,
    /// 司灶神君「业火」叠层与灼烧计时
    pub karma_fire_stacks: u32,
    pub karma_fire_tick: f32,
    /// 雷部天尊「感电」状态计时
    pub shock_timer: f32,
    /// 踏罡步触发冷却（防止每帧反复劈雷/引爆）
    pub sprint_proc_cd: f32,
}

#[derive(Debug, Clone)]
pub struct ActiveAction {
    pub kind: ActionKind,
    pub frame: u16,
    pub dir: Vec2,
    pub hit_ids: HashSet<u32>,
    pub ink_puddle_spawned: bool,
}

/// 奇门镇魂阵（Cast）
#[derive(Debug, Clone)]
pub struct CastZone {
    pub pos: Vec2,
    pub radius: f32,
    pub remaining: f32,
    pub tick_timer: f32,
    pub duo_bolt_timer: f32,
    pub is_fire: bool,
    pub is_thunder: bool,
}

/// 判官笔泼墨重劈留下的滞留墨迹
#[derive(Debug, Clone)]
pub struct InkPuddle {
    pub pos: Vec2,
    pub radius: f32,
    pub remaining: f32,
}

/// 身法敕·火龙行留下的火墙节点
#[derive(Debug, Clone)]
pub struct FirePatch {
    pub pos: Vec2,
    pub radius: f32,
    pub remaining: f32,
    pub tick_timer: f32,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing: Vec2,
    pub radius: f32,
    pub hp: f32,
    pub max_hp: f32,
    /// 真炁（Magick）
    pub magick: f32,
    pub max_magick: f32,
    /// 卦象（Hex 充能），消耗真炁积攒，满 100 释放「镇山大印」
    pub hex_charge: f32,
    pub hex_max_charge: f32,
    pub sprinting: bool,
    pub combo_step: u8,
    pub combo_reset_timer: f32,
    pub action: Option<ActiveAction>,
    pub input_buffer: InputBuffer,
    pub flash_timer: f32,
    pub charge_time: f32,
    pub charging_special: bool,
    pub cast_cooldown: f32,
    pub dash_cooldown: f32,
    pub invuln_timer: f32,
    pub fire_trail_timer: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            pos: Vec2::ZERO,
            vel: Vec2::ZERO,
            facing: Vec2::X,
            radius: 18.0,
            hp: 100.0,
            max_hp: 100.0,
            magick: 100.0,
            max_magick: 100.0,
            hex_charge: 0.0,
            hex_max_charge: 100.0,
            sprinting: false,
            combo_step: 0,
            combo_reset_timer: 0.0,
            action: None,
            input_buffer: InputBuffer::default(),
            flash_timer: 0.0,
            charge_time: 0.0,
            charging_special: false,
            cast_cooldown: 0.0,
            dash_cooldown: 0.0,
            invuln_timer: 0.0,
            fire_trail_timer: 0.0,
        }
    }
}

impl Player {
    pub fn is_invulnerable(&self) -> bool {
        if self.invuln_timer > 0.0 {
            return true;
        }
        if let Some(act) = &self.action {
            return ActionFrameData::for_kind(act.kind).is_iframe(act.frame);
        }
        false
    }
}

/// 逻辑层向表现层输出的只读事件通知
#[derive(Debug, Clone)]
pub enum CombatEvent {
    ActionStarted { kind: ActionKind, pos: Vec2, dir: Vec2 },
    EnemyHit {
        enemy_id: u32,
        pos: Vec2,
        dir: Vec2,
        damage: f32,
        armored: bool,
        heavy: bool,
        element_tag: HitElement,
    },
    LightningArc { from: Vec2, to: Vec2 },
    FireDetonate { pos: Vec2, radius: f32 },
    ArmorBreak { enemy_id: u32, pos: Vec2 },
    EnemyKilled { enemy_id: u32, kind: EnemyKind, pos: Vec2 },
    PlayerHit { pos: Vec2, damage: f32 },
    CastPlaced { pos: Vec2, radius: f32, is_fire: bool, is_thunder: bool },
    HexCast { pos: Vec2, radius: f32 },
    WaveSpawned { wave: u32 },
    WaveCleared { wave: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitElement {
    Ink,
    Thunder,
    Fire,
    CinnabarSeal,
}

#[derive(Debug, Clone)]
pub struct DamageLogEntry {
    pub source: SourceKind,
    pub total: f32,
    pub steps: Vec<DamageTraceStep>,
}

pub struct CombatSandbox {
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub cast_zones: Vec<CastZone>,
    pub ink_puddles: Vec<InkPuddle>,
    pub fire_patches: Vec<FirePatch>,
    pub hitstop_frames: u8,
    pub wave: u32,
    pub kills: u32,
    pub next_enemy_id: u32,
    pub wave_respawn_timer: f32,
    pub rng: SeededRngSet,
    // 赐福构筑 & Hex & Trace & Debug
    pub catalog: Vec<BoonDef>,
    pub boons: BoonLoadout,
    pub draft_options: Vec<DraftOption>,
    pub draft_pending: bool,
    pub rerolls_left: u32,
    pub damage_logs: VecDeque<DamageLogEntry>,
    pub god_mode: bool,
    pub infinite_magick: bool,
}

impl CombatSandbox {
    pub const CHARGE_THRESHOLD: f32 = 0.42;
    pub const OMEGA_MAGICK_COST: f32 = 25.0;
    pub const CAST_MAGICK_COST: f32 = 10.0;

    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            player: Player::default(),
            enemies: Vec::new(),
            cast_zones: Vec::new(),
            ink_puddles: Vec::new(),
            fire_patches: Vec::new(),
            hitstop_frames: 0,
            wave: 0,
            kills: 0,
            next_enemy_id: 1,
            wave_respawn_timer: 0.0,
            rng: SeededRngSet::from_seed(seed),
            catalog: default_boon_catalog(),
            boons: BoonLoadout::new(4),
            draft_options: Vec::new(),
            draft_pending: false,
            rerolls_left: 3,
            damage_logs: VecDeque::with_capacity(24),
            god_mode: false,
            infinite_magick: false,
        };
        s.spawn_next_wave();
        s
    }

    pub fn reset(&mut self) {
        self.player = Player::default();
        self.enemies.clear();
        self.cast_zones.clear();
        self.ink_puddles.clear();
        self.fire_patches.clear();
        self.hitstop_frames = 0;
        self.wave = 0;
        self.kills = 0;
        self.wave_respawn_timer = 0.0;
        self.boons = BoonLoadout::new(4);
        self.draft_options.clear();
        self.draft_pending = false;
        self.rerolls_left = 3;
        self.damage_logs.clear();
        self.spawn_next_wave();
    }

    pub fn open_boon_draft(&mut self) {
        self.draft_options = generate_draft(&self.catalog, &self.boons, &mut self.rng, 3);
        self.draft_pending = !self.draft_options.is_empty();
    }

    pub fn reroll_draft(&mut self) {
        if self.rerolls_left > 0 {
            self.rerolls_left -= 1;
            self.draft_options = generate_draft(&self.catalog, &self.boons, &mut self.rng, 3);
        }
    }

    pub fn pick_draft(&mut self, index: usize) -> bool {
        if index >= self.draft_options.len() {
            return false;
        }
        let chosen = self.draft_options.remove(index);
        self.boons.equip(&chosen.boon, chosen.rarity);
        self.draft_options.clear();
        self.draft_pending = false;
        true
    }

    pub fn grant_boon_by_id(&mut self, id: &str, rarity: BoonRarity) -> bool {
        if let Some(def) = self.catalog.iter().find(|b| b.id == id).cloned() {
            self.boons.equip(&def, rarity);
            true
        } else {
            false
        }
    }

    pub fn spawn_next_wave(&mut self) -> Vec<CombatEvent> {
        self.wave += 1;
        let grunt_count = 2 + (self.wave.min(4) as usize);
        let armored_count = 1 + ((self.wave - 1) / 2).min(2) as usize;

        for _ in 0..grunt_count {
            let id = self.alloc_id();
            let pos = self.pick_spawn_pos();
            self.enemies.push(Enemy {
                id,
                kind: EnemyKind::PaperGrunt,
                pos,
                vel: Vec2::ZERO,
                facing: -pos.normalize_or_zero(),
                radius: 17.0,
                hp: 55.0 + (self.wave as f32 - 1.0) * 10.0,
                max_hp: 55.0 + (self.wave as f32 - 1.0) * 10.0,
                armor: None,
                ai_state: EnemyAiState::Chase,
                state_timer: 0.0,
                flash_timer: 0.0,
                attack_hit_player: false,
                slow_timer: 0.0,
                ink_mark_timer: 0.0,
                karma_fire_stacks: 0,
                karma_fire_tick: 0.0,
                shock_timer: 0.0,
                sprint_proc_cd: 0.0,
            });
        }

        for _ in 0..armored_count {
            let id = self.alloc_id();
            let pos = self.pick_spawn_pos();
            let armor_max = 65.0 + (self.wave as f32 - 1.0) * 16.0;
            self.enemies.push(Enemy {
                id,
                kind: EnemyKind::BronzeYaksha,
                pos,
                vel: Vec2::ZERO,
                facing: -pos.normalize_or_zero(),
                radius: 23.0,
                hp: 95.0 + (self.wave as f32 - 1.0) * 20.0,
                max_hp: 95.0 + (self.wave as f32 - 1.0) * 20.0,
                armor: Some(Armor::new(armor_max)),
                ai_state: EnemyAiState::Chase,
                state_timer: 0.0,
                flash_timer: 0.0,
                attack_hit_player: false,
                slow_timer: 0.0,
                ink_mark_timer: 0.0,
                karma_fire_stacks: 0,
                karma_fire_tick: 0.0,
                shock_timer: 0.0,
                sprint_proc_cd: 0.0,
            });
        }

        vec![CombatEvent::WaveSpawned { wave: self.wave }]
    }

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_enemy_id;
        self.next_enemy_id += 1;
        id
    }

    fn pick_spawn_pos(&mut self) -> Vec2 {
        for _ in 0..16 {
            let x = self
                .rng
                .enemy
                .gen_range(-(ARENA_HALF_W - 60.0)..(ARENA_HALF_W - 60.0));
            let y = self
                .rng
                .enemy
                .gen_range(-(ARENA_HALF_H - 60.0)..(ARENA_HALF_H - 60.0));
            let candidate = Vec2::new(x, y);
            if candidate.distance(self.player.pos) > 180.0 {
                return candidate;
            }
        }
        Vec2::new(ARENA_HALF_W - 90.0, 0.0)
    }

    fn spend_magick(&mut self, amount: f32) {
        if self.infinite_magick {
            self.player.magick = self.player.max_magick;
        } else {
            self.player.magick = (self.player.magick - amount).max(0.0);
        }
        // 消耗真炁自动积攒「卦象」
        self.player.hex_charge =
            (self.player.hex_charge + amount * 1.45).min(self.player.hex_max_charge);
    }

    fn restore_magick(&mut self, amount: f32) {
        self.player.magick = (self.player.magick + amount).min(self.player.max_magick);
    }

    /// 五阶段伤害管线结算，并记录 Trace 溯源
    pub fn compute_damage(
        &mut self,
        source_kind: SourceKind,
        base: f32,
        trigger_depth: u8,
        target_armored: bool,
        target_in_fire_cast: bool,
    ) -> f32 {
        let mut ctx = DamageContext::new(source_kind, base, trigger_depth);
        ctx.target_armored = target_armored;
        ctx.target_in_cast = target_in_fire_cast;

        // 金系共鸣（锐金破邪）：单次低于 30 点强制提升至 30 点（体现在 Stage 5 Clamp！）
        if self.boons.has_boon("thunder_infusion") {
            ctx.min_damage = 30.0;
        }

        let mut mods = Vec::new();

        if matches!(source_kind, SourceKind::Proc) {
            if let Some(r) = self.boons.rarity_of("thunder_arc_amp") {
                mods.push(DamageModifier::additive_pct("thunder_arc_amp", 0.45 * r.multiplier()));
            }
        }

        if matches!(source_kind, SourceKind::Omega) {
            if let Some(r) = self.boons.rarity_of("stove_omega_blast") {
                mods.push(DamageModifier::additive_pct("stove_omega_blast", 0.45 * r.multiplier()));
            }
        }

        if target_armored {
            if let Some(r) = self.boons.rarity_of("thunder_crack_armor") {
                mods.push(DamageModifier::additive_pct("thunder_crack_armor", 0.35 * r.multiplier()));
            }
            if matches!(source_kind, SourceKind::Special) && self.boons.has_boon("thunder_special") {
                mods.push(DamageModifier::mult("thunder_special_crack", 1.50));
            }
        }

        // 炼丹炉：降防易伤终乘区
        if target_in_fire_cast {
            mods.push(DamageModifier::final_mult("stove_cast_shred", 1.25));
        }

        let total = resolve_damage(&mut ctx, &mods);

        if self.damage_logs.len() >= 18 {
            self.damage_logs.pop_front();
        }
        self.damage_logs.push_back(DamageLogEntry {
            source: source_kind,
            total,
            steps: ctx.trace,
        });

        total
    }

    pub fn tick(&mut self, input: FrameInput) -> Vec<CombatEvent> {
        let mut events = Vec::new();

        if input.attack_pressed {
            self.player
                .input_buffer
                .push(ActionInput::Attack, InputBuffer::DEFAULT_FRAMES);
        }
        if input.special_pressed {
            self.player
                .input_buffer
                .push(ActionInput::Special, InputBuffer::DEFAULT_FRAMES);
        }
        if input.cast_pressed {
            self.player
                .input_buffer
                .push(ActionInput::Cast, InputBuffer::DEFAULT_FRAMES);
        }
        if input.dash_pressed {
            self.player
                .input_buffer
                .push(ActionInput::Dash, InputBuffer::DEFAULT_FRAMES);
        }

        if self.hitstop_frames > 0 {
            self.hitstop_frames -= 1;
            return events;
        }

        // 镇山大印（Hex）
        if input.hex_pressed && self.player.hex_charge >= self.player.hex_max_charge {
            self.trigger_hex_mountain_seal(&mut events);
        }

        self.tick_player(input, &mut events);
        self.tick_ink_puddles();
        self.tick_fire_patches(&mut events);
        self.tick_cast_zones(&mut events);
        self.tick_enemies(&mut events);
        self.resolve_enemy_separation();
        self.clamp_all_entities();
        self.cleanup_dead_enemies(&mut events);

        if self.enemies.is_empty() {
            if self.wave_respawn_timer == 0.0 {
                events.push(CombatEvent::WaveCleared { wave: self.wave });
                self.open_boon_draft();
            }
            if !self.draft_pending {
                self.wave_respawn_timer += FIXED_DT;
                if self.wave_respawn_timer >= 0.9 {
                    self.wave_respawn_timer = 0.0;
                    events.extend(self.spawn_next_wave());
                }
            }
        }

        events
    }

    /// Hex 大招：镇山大印（高额破甲与击飞）
    fn trigger_hex_mountain_seal(&mut self, events: &mut Vec<CombatEvent>) {
        self.player.hex_charge = 0.0;
        let center = self.player.pos;
        let radius = 300.0;
        self.hitstop_frames = self.hitstop_frames.max(8);
        events.push(CombatEvent::HexCast { pos: center, radius });

        let targets: Vec<(u32, Vec2, bool, bool)> = self
            .enemies
            .iter()
            .filter(|e| e.pos.distance(center) <= radius + e.radius)
            .map(|e| (e.id, e.pos, e.armor.as_ref().is_some_and(|a| a.is_active()), self.is_in_fire_cast(e.pos, e.radius)))
            .collect();

        for (id, pos, armored, in_fire) in targets {
            let dmg = self.compute_damage(SourceKind::Hex, 120.0, 0, armored, in_fire);
            let dir = (pos - center).normalize_or_zero();
            self.deal_damage_to_enemy(id, dmg, dir * 420.0, true, HitElement::CinnabarSeal, 0, events);
        }
    }

    fn tick_player(&mut self, input: FrameInput, events: &mut Vec<CombatEvent>) {
        let move_dir = input.move_dir.normalize_or_zero();
        let aim_dir = if input.aim_dir.length_squared() > 0.001 {
            input.aim_dir.normalize()
        } else if move_dir.length_squared() > 0.001 {
            move_dir
        } else {
            self.player.facing
        };

        self.player.flash_timer = (self.player.flash_timer - FIXED_DT).max(0.0);
        self.player.cast_cooldown = (self.player.cast_cooldown - FIXED_DT).max(0.0);
        self.player.dash_cooldown = (self.player.dash_cooldown - FIXED_DT).max(0.0);
        self.player.invuln_timer = (self.player.invuln_timer - FIXED_DT).max(0.0);
        self.player.fire_trail_timer = (self.player.fire_trail_timer - FIXED_DT).max(0.0);

        // 真炁回复（含吐纳敕·薪火相传）
        let mut regen = 10.0;
        let any_burning = self.enemies.iter().any(|e| e.karma_fire_stacks > 0);
        if any_burning {
            if let Some(r) = self.boons.rarity_of("stove_regen") {
                regen += 16.0 * r.multiplier();
            }
        }
        if self.infinite_magick {
            self.player.magick = self.player.max_magick;
        } else {
            self.player.magick = (self.player.magick + regen * FIXED_DT).min(self.player.max_magick);
        }

        if self.player.combo_reset_timer > 0.0 {
            self.player.combo_reset_timer -= FIXED_DT;
            if self.player.combo_reset_timer <= 0.0 {
                self.player.combo_step = 0;
            }
        }

        // 蓄势破境（Ω 技长按蓄力）
        let charging_allowed = self.player.action.is_none();
        if charging_allowed
            && (input.attack_held || input.special_held)
            && self.player.magick >= Self::OMEGA_MAGICK_COST
        {
            if self.player.charge_time == 0.0 {
                self.player.charging_special = input.special_held && !input.attack_held;
            }
            self.player.charge_time += FIXED_DT;
        } else if self.player.charge_time >= Self::CHARGE_THRESHOLD
            && !input.attack_held
            && !input.special_held
        {
            let omega = if self.player.charging_special {
                ActionInput::OmegaSpecial
            } else {
                ActionInput::OmegaAttack
            };
            self.player.charge_time = 0.0;
            self.player
                .input_buffer
                .push(omega, InputBuffer::DEFAULT_FRAMES);
        } else if !input.attack_held && !input.special_held {
            self.player.charge_time = 0.0;
        }

        let current_action = self.player.action.as_ref().map(|a| (a.kind, a.frame));
        let magick = self.player.magick;
        let cast_cd = self.player.cast_cooldown;
        let dash_cd = self.player.dash_cooldown;

        let consumed = self.player.input_buffer.consume_if_allowed(|next| {
            let resource_ok = match next {
                ActionInput::Cast => magick >= Self::CAST_MAGICK_COST && cast_cd <= 0.0,
                ActionInput::OmegaAttack | ActionInput::OmegaSpecial => {
                    magick >= Self::OMEGA_MAGICK_COST
                }
                ActionInput::Dash => dash_cd <= 0.0,
                _ => true,
            };
            if !resource_ok {
                return false;
            }
            match current_action {
                None => true,
                Some((kind, frame)) => can_cancel(kind, frame, next),
            }
        });

        self.player.input_buffer.tick();

        if let Some(next_input) = consumed {
            self.start_player_action(next_input, move_dir, aim_dir, events);
        }

        if let Some(mut act) = self.player.action.take() {
            let data = ActionFrameData::for_kind(act.kind);
            let phase = data.phase_at(act.frame);

            match act.kind {
                ActionKind::Dash => {
                    let speed = if phase == ActionPhase::Active { 690.0 } else { 220.0 };
                    self.player.vel = act.dir * speed;
                }
                ActionKind::Attack1 | ActionKind::Attack2 | ActionKind::Attack3 => {
                    let lunge = if act.frame < 5 { 170.0 } else { 0.0 };
                    self.player.vel = act.dir * lunge;
                }
                ActionKind::Special => {
                    let lunge = if act.frame < 4 { 110.0 } else { 0.0 };
                    self.player.vel = act.dir * lunge;
                }
                ActionKind::OmegaAttack => {
                    let lunge = if act.frame < 6 { 300.0 } else { 0.0 };
                    self.player.vel = act.dir * lunge;
                }
                ActionKind::OmegaSpecial | ActionKind::Cast => {
                    self.player.vel = Vec2::ZERO;
                }
            }

            self.player.pos += self.player.vel * FIXED_DT;

            if phase == ActionPhase::Active {
                // 判官笔第 3 段：泼墨重劈在地面留下滞留墨迹
                if act.kind == ActionKind::Attack3 && !act.ink_puddle_spawned {
                    act.ink_puddle_spawned = true;
                    self.ink_puddles.push(InkPuddle {
                        pos: self.player.pos + act.dir * 68.0,
                        radius: 62.0,
                        remaining: 4.0,
                    });
                }
                self.check_player_hitbox(&mut act, events);
            }

            act.frame += 1;
            if act.frame < data.total() {
                self.player.action = Some(act);
            } else if act.kind == ActionKind::Dash
                && input.dash_held
                && move_dir.length_squared() > 0.001
            {
                self.player.sprinting = true;
            }
        } else {
            if !input.dash_held || move_dir.length_squared() < 0.001 {
                self.player.sprinting = false;
            }
            let base_speed = if self.player.sprinting {
                410.0
            } else if self.player.charge_time > 0.08 {
                125.0 // 蓄势破境微慢步
            } else {
                265.0
            };
            self.player.vel = move_dir * base_speed;
            self.player.pos += self.player.vel * FIXED_DT;
            if move_dir.length_squared() > 0.001 {
                self.player.facing = move_dir;
            }

            // 踏罡疾行期间的神敕触发
            if self.player.sprinting {
                self.tick_sprint_procs(events);
            }
        }
    }

    fn tick_sprint_procs(&mut self, events: &mut Vec<CombatEvent>) {
        // 身法敕·火龙行：身后留火墙
        if self.boons.has_boon("stove_sprint") && self.player.fire_trail_timer <= 0.0 {
            self.player.fire_trail_timer = 0.14;
            self.fire_patches.push(FirePatch {
                pos: self.player.pos,
                radius: 36.0,
                remaining: 2.2,
                tick_timer: 0.12,
            });
        }

        // 身法敕·奔雷 & 双重·焦土惊雷
        let has_thunder_sprint = self.boons.has_boon("thunder_sprint");
        let has_duo_scorched = self.boons.has_boon("duo_scorched_thunder");
        if !has_thunder_sprint && !has_duo_scorched {
            return;
        }

        let hits: Vec<(u32, Vec2, bool, u32)> = self
            .enemies
            .iter()
            .filter(|e| e.sprint_proc_cd <= 0.0 && e.pos.distance(self.player.pos) <= 78.0 + e.radius)
            .map(|e| (e.id, e.pos, e.armor.as_ref().is_some_and(|a| a.is_active()), e.karma_fire_stacks))
            .collect();

        for (id, pos, armored, fire_stacks) in hits {
            if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                e.sprint_proc_cd = 0.55;
            }
            if has_thunder_sprint {
                let in_fire = self.is_in_fire_cast(pos, 18.0);
                let dmg = self.compute_damage(SourceKind::Sprint, 18.0, 1, armored, in_fire);
                events.push(CombatEvent::LightningArc {
                    from: pos + Vec2::new(0.0, 80.0),
                    to: pos,
                });
                if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                    e.shock_timer = 4.0;
                }
                self.deal_damage_to_enemy(id, dmg, Vec2::ZERO, false, HitElement::Thunder, 1, events);
            }
            if has_duo_scorched && fire_stacks > 0 {
                self.detonate_karma_fire(id, pos, true, 1, events);
            }
        }
    }

    fn start_player_action(
        &mut self,
        input: ActionInput,
        move_dir: Vec2,
        aim_dir: Vec2,
        events: &mut Vec<CombatEvent>,
    ) {
        let (kind, dir) = match input {
            ActionInput::Attack => {
                let (k, next_step) = next_combo_attack(self.player.combo_step);
                self.player.combo_step = next_step;
                self.player.combo_reset_timer = 0.75;
                (k, aim_dir)
            }
            ActionInput::Special => {
                self.player.combo_step = 0;
                (ActionKind::Special, aim_dir)
            }
            ActionInput::Cast => {
                self.spend_magick(Self::CAST_MAGICK_COST);
                self.player.cast_cooldown = 0.35;
                let pos = self.player.pos + aim_dir * 42.0;
                let is_fire = self.boons.has_boon("stove_cast");
                let is_thunder = self.boons.has_boon("thunder_cast");
                let radius = 98.0;
                self.cast_zones.push(CastZone {
                    pos,
                    radius,
                    remaining: 3.4,
                    tick_timer: 0.12,
                    duo_bolt_timer: 0.5,
                    is_fire,
                    is_thunder,
                });
                events.push(CombatEvent::CastPlaced {
                    pos,
                    radius,
                    is_fire,
                    is_thunder,
                });
                (ActionKind::Cast, aim_dir)
            }
            ActionInput::Dash => {
                self.player.dash_cooldown = 0.24;
                self.player.charge_time = 0.0;
                let d = if move_dir.length_squared() > 0.001 {
                    move_dir
                } else {
                    aim_dir
                };
                (ActionKind::Dash, d)
            }
            ActionInput::OmegaAttack => {
                self.spend_magick(Self::OMEGA_MAGICK_COST);
                self.player.combo_step = 0;
                (ActionKind::OmegaAttack, aim_dir)
            }
            ActionInput::OmegaSpecial => {
                self.spend_magick(Self::OMEGA_MAGICK_COST);
                self.player.combo_step = 0;
                (ActionKind::OmegaSpecial, aim_dir)
            }
        };

        self.player.facing = dir;
        self.player.sprinting = false;
        self.player.action = Some(ActiveAction {
            kind,
            frame: 0,
            dir,
            hit_ids: HashSet::new(),
            ink_puddle_spawned: false,
        });
        events.push(CombatEvent::ActionStarted {
            kind,
            pos: self.player.pos,
            dir,
        });
    }

    fn check_player_hitbox(&mut self, act: &mut ActiveAction, events: &mut Vec<CombatEvent>) {
        let (range, min_dot, base_dmg, knockback, heavy, source_kind) = match act.kind {
            ActionKind::Attack1 => (98.0, 0.20, 20.0, 200.0, false, SourceKind::Primary),
            ActionKind::Attack2 => (104.0, 0.15, 23.0, 220.0, false, SourceKind::Primary),
            ActionKind::Attack3 => (128.0, -0.05, 42.0, 360.0, true, SourceKind::Primary),
            // 判官笔特技：墨刃穿刺（中距）
            ActionKind::Special => (165.0, 0.25, 28.0, 240.0, false, SourceKind::Special),
            // Ω 蓄力技：朱砂敕印（高额破甲与击飞）
            ActionKind::OmegaAttack => (165.0, -1.0, 68.0, 440.0, true, SourceKind::Omega),
            ActionKind::OmegaSpecial => (195.0, -1.0, 76.0, 480.0, true, SourceKind::Omega),
            ActionKind::Dash | ActionKind::Cast => return,
        };

        let hits: Vec<(u32, Vec2, Vec2, bool, bool, bool, u32)> = self
            .enemies
            .iter()
            .filter_map(|e| {
                if act.hit_ids.contains(&e.id) {
                    return None;
                }
                let offset = e.pos - self.player.pos;
                let dist = offset.length();
                if dist > range + e.radius {
                    return None;
                }
                let dir = if dist > 0.001 { offset / dist } else { act.dir };
                if min_dot > -0.99 && act.dir.dot(dir) < min_dot {
                    return None;
                }
                let armored = e.armor.as_ref().is_some_and(|a| a.is_active());
                let in_fire = self.is_in_fire_cast(e.pos, e.radius);
                let has_ink = e.ink_mark_timer > 0.0
                    || self.ink_puddles.iter().any(|p| e.pos.distance(p.pos) <= p.radius + e.radius);
                Some((e.id, e.pos, dir, armored, in_fire, has_ink, e.karma_fire_stacks))
            })
            .collect();

        let mut hit_any = false;
        let mut broke_any = false;

        for (id, pos, dir, armored, in_fire, has_ink, fire_stacks) in hits {
            act.hit_ids.insert(id);
            hit_any = true;

            let dmg = self.compute_damage(source_kind, base_dmg, 0, armored, in_fire);
            let element = match act.kind {
                ActionKind::OmegaAttack | ActionKind::OmegaSpecial => HitElement::CinnabarSeal,
                _ => HitElement::Ink,
            };
            let broke = self.deal_damage_to_enemy(id, dmg, dir * knockback, heavy, element, 0, events);
            if broke {
                broke_any = true;
            }

            // 判官笔第 3 段给敌人挂上「墨迹」
            if act.kind == ActionKind::Attack3 {
                if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                    e.ink_mark_timer = 5.0;
                }
            }

            // 判官笔特技（墨刃穿刺）命中带墨迹敌人 -> 触发墨汁溅射（Proc）
            if act.kind == ActionKind::Special && has_ink {
                let splash_dmg = self.compute_damage(SourceKind::Proc, 16.0, 1, armored, in_fire);
                let splash_ids: Vec<(u32, Vec2)> = self
                    .enemies
                    .iter()
                    .filter(|e| e.pos.distance(pos) <= 95.0 + e.radius)
                    .map(|e| (e.id, e.pos))
                    .collect();
                for (sid, spos) in splash_ids {
                    let sdir = (spos - pos).normalize_or_zero();
                    self.deal_damage_to_enemy(sid, splash_dmg, sdir * 60.0, false, HitElement::Ink, 1, events);
                }
            }

            // 普攻神敕联动
            if matches!(source_kind, SourceKind::Primary) {
                if self.boons.has_boon("thunder_attack") {
                    self.trigger_chain_lightning(id, pos, 1, events);
                }
                if self.boons.has_boon("stove_attack") {
                    if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                        e.karma_fire_stacks = (e.karma_fire_stacks + 1).min(8);
                        if e.karma_fire_tick <= 0.0 {
                            e.karma_fire_tick = 0.5;
                        }
                    }
                }
            }

            // 特技·烈焰 或 破境焚天：引爆业火
            if fire_stacks > 0
                && ((matches!(source_kind, SourceKind::Special) && self.boons.has_boon("stove_special"))
                    || (matches!(source_kind, SourceKind::Omega) && self.boons.has_boon("stove_omega_blast")))
            {
                self.detonate_karma_fire(id, pos, false, 1, events);
            }
        }

        if broke_any {
            self.hitstop_frames = self.hitstop_frames.max(6);
        } else if hit_any {
            self.hitstop_frames = self.hitstop_frames.max(if heavy { 4 } else { 2 });
        }
    }

    fn trigger_chain_lightning(
        &mut self,
        origin_id: u32,
        origin_pos: Vec2,
        trigger_depth: u8,
        events: &mut Vec<CombatEvent>,
    ) {
        if trigger_depth > DamageContext::MAX_TRIGGER_DEPTH {
            return;
        }
        let max_bounces = if self.boons.has_boon("legendary_nine_heavens") {
            6
        } else {
            3
        };
        let mut visited = HashSet::new();
        visited.insert(origin_id);
        let mut curr_pos = origin_pos;

        for _ in 0..max_bounces {
            let next = self
                .enemies
                .iter()
                .filter(|e| !visited.contains(&e.id) && e.hp > 0.0)
                .map(|e| (e.id, e.pos, e.pos.distance(curr_pos), e.armor.as_ref().is_some_and(|a| a.is_active())))
                .filter(|(_, _, d, _)| *d <= 190.0)
                .min_by(|a, b| a.2.total_cmp(&b.2));

            let Some((nid, npos, _, armored)) = next else {
                break;
            };
            visited.insert(nid);
            events.push(CombatEvent::LightningArc {
                from: curr_pos,
                to: npos,
            });
            let in_fire = self.is_in_fire_cast(npos, 18.0);
            let dmg = self.compute_damage(SourceKind::Proc, 14.0, trigger_depth, armored, in_fire);
            if let Some(e) = self.enemies.iter_mut().find(|e| e.id == nid) {
                e.shock_timer = 4.0;
            }
            self.deal_damage_to_enemy(nid, dmg, Vec2::ZERO, false, HitElement::Thunder, trigger_depth, events);
            curr_pos = npos;
        }
    }

    fn detonate_karma_fire(
        &mut self,
        target_id: u32,
        center: Vec2,
        stun_nearby: bool,
        trigger_depth: u8,
        events: &mut Vec<CombatEvent>,
    ) {
        if trigger_depth > DamageContext::MAX_TRIGGER_DEPTH {
            return;
        }
        let stacks = if let Some(e) = self.enemies.iter_mut().find(|e| e.id == target_id) {
            let s = e.karma_fire_stacks;
            e.karma_fire_stacks = 0;
            s
        } else {
            0
        };
        if stacks == 0 {
            return;
        }

        let blast_radius = 125.0;
        let bonus = self
            .boons
            .rarity_of("stove_ember_cap")
            .map_or(1.0, |r| 1.0 + 0.35 * r.multiplier());
        let base_blast = (stacks as f32 * 18.0) * bonus;
        events.push(CombatEvent::FireDetonate {
            pos: center,
            radius: blast_radius,
        });

        let victims: Vec<(u32, Vec2, bool)> = self
            .enemies
            .iter()
            .filter(|e| e.pos.distance(center) <= blast_radius + e.radius)
            .map(|e| (e.id, e.pos, e.armor.as_ref().is_some_and(|a| a.is_active())))
            .collect();

        for (vid, vpos, armored) in victims {
            let in_fire = self.is_in_fire_cast(vpos, 18.0);
            let dmg = self.compute_damage(SourceKind::Proc, base_blast, trigger_depth, armored, in_fire);
            let dir = (vpos - center).normalize_or_zero();
            self.deal_damage_to_enemy(vid, dmg, dir * 180.0, true, HitElement::Fire, trigger_depth, events);
            if stun_nearby {
                if let Some(e) = self.enemies.iter_mut().find(|e| e.id == vid) {
                    e.ai_state = EnemyAiState::Stagger;
                    e.state_timer = e.state_timer.max(0.75);
                }
            }
        }
    }

    fn deal_damage_to_enemy(
        &mut self,
        id: u32,
        damage: f32,
        knockback: Vec2,
        heavy: bool,
        element: HitElement,
        trigger_depth: u8,
        events: &mut Vec<CombatEvent>,
    ) -> bool {
        let mut broke = false;
        let mut shock_restore = false;
        let mut break_pos = Vec2::ZERO;

        if let Some(enemy) = self.enemies.iter_mut().find(|e| e.id == id) {
            enemy.flash_timer = 0.10;
            let (hp_dmg, was_armored, just_broke) = apply_damage(enemy, damage, knockback, heavy);
            broke = just_broke;
            break_pos = enemy.pos;
            if broke && enemy.shock_timer > 0.0 && self.boons.has_boon("thunder_regen") {
                shock_restore = true;
            }
            if broke {
                events.push(CombatEvent::ArmorBreak {
                    enemy_id: enemy.id,
                    pos: enemy.pos,
                });
            }
            events.push(CombatEvent::EnemyHit {
                enemy_id: enemy.id,
                pos: enemy.pos,
                dir: knockback.normalize_or_zero(),
                damage,
                armored: was_armored,
                heavy: heavy || broke || hp_dmg > 45.0,
                element_tag: element,
            });
        }

        if shock_restore {
            self.restore_magick(22.0);
        }

        // 传说·九霄神雷诀：破甲触发全屏范围天雷震荡（受 TriggerDepth 保护）
        if broke
            && self.boons.has_boon("legendary_nine_heavens")
            && trigger_depth < DamageContext::MAX_TRIGGER_DEPTH
        {
            let others: Vec<(u32, Vec2, bool)> = self
                .enemies
                .iter()
                .filter(|e| e.id != id && e.hp > 0.0)
                .map(|e| (e.id, e.pos, e.armor.as_ref().is_some_and(|a| a.is_active())))
                .collect();
            for (oid, opos, oarmored) in others {
                events.push(CombatEvent::LightningArc {
                    from: break_pos,
                    to: opos,
                });
                let dmg = self.compute_damage(SourceKind::Proc, 36.0, trigger_depth + 1, oarmored, false);
                self.deal_damage_to_enemy(oid, dmg, Vec2::ZERO, false, HitElement::Thunder, trigger_depth + 1, events);
            }
        }

        broke
    }

    fn tick_ink_puddles(&mut self) {
        for p in &mut self.ink_puddles {
            p.remaining -= FIXED_DT;
        }
        self.ink_puddles.retain(|p| p.remaining > 0.0);
    }

    fn tick_fire_patches(&mut self, events: &mut Vec<CombatEvent>) {
        let mut ticks = Vec::new();
        for fp in &mut self.fire_patches {
            fp.remaining -= FIXED_DT;
            fp.tick_timer -= FIXED_DT;
            if fp.tick_timer <= 0.0 {
                fp.tick_timer = 0.45;
                for e in &self.enemies {
                    if e.pos.distance(fp.pos) <= fp.radius + e.radius {
                        ticks.push((e.id, e.pos, e.armor.as_ref().is_some_and(|a| a.is_active())));
                    }
                }
            }
        }
        for (id, pos, armored) in ticks {
            let in_fire = self.is_in_fire_cast(pos, 18.0);
            let dmg = self.compute_damage(SourceKind::Sprint, 10.0, 1, armored, in_fire);
            if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                e.karma_fire_stacks = (e.karma_fire_stacks + 1).min(8);
                if e.karma_fire_tick <= 0.0 {
                    e.karma_fire_tick = 0.5;
                }
            }
            self.deal_damage_to_enemy(id, dmg, Vec2::ZERO, false, HitElement::Fire, 1, events);
        }
        self.fire_patches.retain(|p| p.remaining > 0.0);
    }

    fn tick_cast_zones(&mut self, events: &mut Vec<CombatEvent>) {
        let has_duo_hall = self.boons.has_boon("duo_thunder_fire_hall");
        let mut zone_ticks = Vec::new();
        let mut duo_bolts = Vec::new();

        for zone in &mut self.cast_zones {
            zone.remaining -= FIXED_DT;
            zone.tick_timer -= FIXED_DT;
            zone.duo_bolt_timer -= FIXED_DT;
            let do_tick = zone.tick_timer <= 0.0;
            let do_bolt = zone.is_fire && has_duo_hall && zone.duo_bolt_timer <= 0.0;
            if do_tick {
                zone.tick_timer = 0.45;
            }
            if do_bolt {
                zone.duo_bolt_timer = 0.50;
            }

            for e in &mut self.enemies {
                if e.pos.distance(zone.pos) <= zone.radius + e.radius {
                    e.slow_timer = 0.25;
                    let armored = e.armor.as_ref().is_some_and(|a| a.is_active());
                    if do_tick {
                        zone_ticks.push((e.id, e.pos, armored, zone.is_fire, zone.is_thunder));
                    }
                    if do_bolt {
                        duo_bolts.push((e.id, e.pos, armored));
                    }
                }
            }
        }

        for (id, _pos, armored, is_fire, is_thunder) in zone_ticks {
            let base = if is_fire || is_thunder { 12.0 } else { 8.0 };
            let dmg = self.compute_damage(SourceKind::Cast, base, 0, armored, is_fire);
            let el = if is_thunder {
                HitElement::Thunder
            } else if is_fire {
                HitElement::Fire
            } else {
                HitElement::Ink
            };
            if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                if is_thunder {
                    e.shock_timer = 4.0;
                }
                if is_fire {
                    e.karma_fire_stacks = (e.karma_fire_stacks + 1).min(8);
                    if e.karma_fire_tick <= 0.0 {
                        e.karma_fire_tick = 0.5;
                    }
                }
            }
            self.deal_damage_to_enemy(id, dmg, Vec2::ZERO, false, el, 0, events);
        }

        // 双重·雷火炼殿：火属性奇门阵内每 0.5s 自动劈下小天雷（SourceKind::Proc）
        for (id, pos, armored) in duo_bolts {
            events.push(CombatEvent::LightningArc {
                from: pos + Vec2::new(0.0, 95.0),
                to: pos,
            });
            let dmg = self.compute_damage(SourceKind::Proc, 22.0, 1, armored, true);
            if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                e.shock_timer = 4.0;
            }
            self.deal_damage_to_enemy(id, dmg, Vec2::ZERO, false, HitElement::Thunder, 1, events);
        }

        self.cast_zones.retain(|z| z.remaining > 0.0);
    }

    fn is_in_fire_cast(&self, pos: Vec2, radius: f32) -> bool {
        self.cast_zones
            .iter()
            .any(|z| z.is_fire && pos.distance(z.pos) <= z.radius + radius)
    }

    fn tick_enemies(&mut self, events: &mut Vec<CombatEvent>) {
        let player_pos = self.player.pos;
        let player_radius = self.player.radius;
        let mut fire_dots = Vec::new();

        for enemy in &mut self.enemies {
            enemy.flash_timer = (enemy.flash_timer - FIXED_DT).max(0.0);
            enemy.slow_timer = (enemy.slow_timer - FIXED_DT).max(0.0);
            enemy.ink_mark_timer = (enemy.ink_mark_timer - FIXED_DT).max(0.0);
            enemy.shock_timer = (enemy.shock_timer - FIXED_DT).max(0.0);
            enemy.sprint_proc_cd = (enemy.sprint_proc_cd - FIXED_DT).max(0.0);

            if enemy.karma_fire_stacks > 0 {
                enemy.karma_fire_tick -= FIXED_DT;
                if enemy.karma_fire_tick <= 0.0 {
                    enemy.karma_fire_tick = 0.55;
                    fire_dots.push((
                        enemy.id,
                        enemy.pos,
                        enemy.karma_fire_stacks,
                        enemy.armor.as_ref().is_some_and(|a| a.is_active()),
                    ));
                }
            }

            let slow_mul = if enemy.slow_timer > 0.0 { 0.48 } else { 1.0 };

            let to_player = player_pos - enemy.pos;
            let dist = to_player.length();
            let dir_to_player = if dist > 0.001 { to_player / dist } else { Vec2::X };

            enemy.vel *= 0.84;

            match enemy.ai_state {
                EnemyAiState::Stagger => {
                    enemy.state_timer -= FIXED_DT;
                    if enemy.state_timer <= 0.0 {
                        enemy.ai_state = EnemyAiState::Chase;
                    }
                }
                EnemyAiState::Chase => {
                    enemy.facing = dir_to_player;
                    let (speed, trigger_dist, windup) = match enemy.kind {
                        EnemyKind::PaperGrunt => (135.0, 62.0, 0.42),
                        EnemyKind::BronzeYaksha => (110.0, 210.0, 0.65),
                    };
                    enemy.pos += dir_to_player * speed * slow_mul * FIXED_DT;
                    if dist <= trigger_dist {
                        enemy.ai_state = EnemyAiState::Windup;
                        enemy.state_timer = windup;
                        enemy.attack_hit_player = false;
                    }
                }
                EnemyAiState::Windup => {
                    enemy.state_timer -= FIXED_DT;
                    if enemy.kind == EnemyKind::BronzeYaksha {
                        enemy.facing = dir_to_player;
                    }
                    if enemy.state_timer <= 0.0 {
                        enemy.ai_state = EnemyAiState::Attack;
                        enemy.state_timer = match enemy.kind {
                            EnemyKind::PaperGrunt => 0.22,
                            EnemyKind::BronzeYaksha => 0.34,
                        };
                    }
                }
                EnemyAiState::Attack => {
                    enemy.state_timer -= FIXED_DT;
                    let attack_speed = match enemy.kind {
                        EnemyKind::PaperGrunt => 210.0,
                        EnemyKind::BronzeYaksha => 440.0,
                    };
                    enemy.pos += enemy.facing * attack_speed * slow_mul * FIXED_DT;

                    let hit_range = enemy.radius + player_radius + 10.0;
                    if !enemy.attack_hit_player && enemy.pos.distance(player_pos) <= hit_range {
                        enemy.attack_hit_player = true;
                        if !self.player.is_invulnerable() && !self.god_mode {
                            let dmg = match enemy.kind {
                                EnemyKind::PaperGrunt => 10.0,
                                EnemyKind::BronzeYaksha => 18.0,
                            };
                            self.player.hp = (self.player.hp - dmg).max(0.0);
                            self.player.flash_timer = 0.16;
                            self.player.invuln_timer = 0.45;
                            self.hitstop_frames = self.hitstop_frames.max(4);
                            events.push(CombatEvent::PlayerHit {
                                pos: self.player.pos,
                                damage: dmg,
                            });
                        }
                    }

                    if enemy.state_timer <= 0.0 {
                        enemy.ai_state = EnemyAiState::Recover;
                        enemy.state_timer = match enemy.kind {
                            EnemyKind::PaperGrunt => 0.45,
                            EnemyKind::BronzeYaksha => 0.65,
                        };
                    }
                }
                EnemyAiState::Recover => {
                    enemy.state_timer -= FIXED_DT;
                    if enemy.state_timer <= 0.0 {
                        enemy.ai_state = EnemyAiState::Chase;
                    }
                }
            }

            enemy.pos += enemy.vel * FIXED_DT;
        }

        let fire_bonus = self
            .boons
            .rarity_of("stove_ember_cap")
            .map_or(1.0, |r| 1.0 + 0.35 * r.multiplier());
        for (id, pos, stacks, armored) in fire_dots {
            let in_fire = self.is_in_fire_cast(pos, 18.0);
            let dmg = self.compute_damage(
                SourceKind::Proc,
                (stacks as f32 * 5.0) * fire_bonus,
                1,
                armored,
                in_fire,
            );
            self.deal_damage_to_enemy(id, dmg, Vec2::ZERO, false, HitElement::Fire, 1, events);
        }
    }

    fn cleanup_dead_enemies(&mut self, events: &mut Vec<CombatEvent>) {
        let mut i = 0;
        while i < self.enemies.len() {
            if self.enemies[i].hp <= 0.0 {
                let e = self.enemies.swap_remove(i);
                self.kills += 1;
                if e.shock_timer > 0.0 && self.boons.has_boon("thunder_regen") {
                    self.restore_magick(18.0);
                }
                events.push(CombatEvent::EnemyKilled {
                    enemy_id: e.id,
                    kind: e.kind,
                    pos: e.pos,
                });
            } else {
                i += 1;
            }
        }
    }

    fn resolve_enemy_separation(&mut self) {
        let len = self.enemies.len();
        for i in 0..len {
            for j in (i + 1)..len {
                let delta = self.enemies[j].pos - self.enemies[i].pos;
                let dist = delta.length();
                let min_dist = self.enemies[i].radius + self.enemies[j].radius + 2.0;
                if dist < min_dist {
                    let push_dir = if dist > 0.001 { delta / dist } else { Vec2::X };
                    let push = (min_dist - dist) * 0.5;
                    self.enemies[i].pos -= push_dir * push;
                    self.enemies[j].pos += push_dir * push;
                }
            }
        }
    }

    fn clamp_all_entities(&mut self) {
        clamp_circle(&mut self.player.pos, self.player.radius);
        for e in &mut self.enemies {
            clamp_circle(&mut e.pos, e.radius);
        }
    }
}

fn clamp_circle(pos: &mut Vec2, radius: f32) {
    pos.x = pos.x.clamp(-(ARENA_HALF_W - radius), ARENA_HALF_W - radius);
    pos.y = pos.y.clamp(-(ARENA_HALF_H - radius), ARENA_HALF_H - radius);
}

fn apply_damage(enemy: &mut Enemy, damage: f32, knockback: Vec2, heavy: bool) -> (f32, bool, bool) {
    if let Some(armor) = &mut enemy.armor {
        if armor.is_active() {
            let (overflow, broke) = armor.absorb(damage);
            if broke {
                enemy.hp = (enemy.hp - overflow).max(0.0);
                enemy.ai_state = EnemyAiState::Stagger;
                enemy.state_timer = 1.25;
                enemy.vel += knockback * 1.15;
                return (overflow, false, true);
            }
            enemy.vel += knockback * 0.12;
            return (0.0, true, false);
        }
    }

    enemy.hp = (enemy.hp - damage).max(0.0);
    enemy.vel += knockback;
    enemy.ai_state = EnemyAiState::Stagger;
    enemy.state_timer = if heavy { 0.48 } else { 0.28 };
    (damage, false, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_buffer_expires_and_consumes_on_cancel_window() {
        let mut buf = InputBuffer::default();
        buf.push(ActionInput::Dash, 3);
        assert!(buf.consume_if_allowed(|_| false).is_none());
        buf.tick();
        buf.tick();
        assert_eq!(
            buf.consume_if_allowed(|i| i == ActionInput::Dash),
            Some(ActionInput::Dash)
        );
        assert!(buf.pending.is_none());
    }

    #[test]
    fn attack_recovery_can_be_canceled_by_dash() {
        let mut s = CombatSandbox::new(7);
        s.enemies.clear();

        let _ = s.tick(FrameInput {
            attack_pressed: true,
            aim_dir: Vec2::X,
            ..Default::default()
        });
        assert_eq!(s.player.action.as_ref().unwrap().kind, ActionKind::Attack1);

        for _ in 0..4 {
            let _ = s.tick(FrameInput {
                aim_dir: Vec2::X,
                ..Default::default()
            });
        }
        let _ = s.tick(FrameInput {
            dash_pressed: true,
            move_dir: Vec2::Y,
            ..Default::default()
        });
        assert_eq!(s.player.action.as_ref().unwrap().kind, ActionKind::Dash);
        assert!(s.player.is_invulnerable());
    }

    #[test]
    fn armored_yaksha_ignores_stagger_until_armor_breaks() {
        let mut e = Enemy {
            id: 99,
            kind: EnemyKind::BronzeYaksha,
            pos: Vec2::ZERO,
            vel: Vec2::ZERO,
            facing: Vec2::X,
            radius: 23.0,
            hp: 100.0,
            max_hp: 100.0,
            armor: Some(Armor::new(50.0)),
            ai_state: EnemyAiState::Chase,
            state_timer: 0.0,
            flash_timer: 0.0,
            attack_hit_player: false,
            slow_timer: 0.0,
            ink_mark_timer: 0.0,
            karma_fire_stacks: 0,
            karma_fire_tick: 0.0,
            shock_timer: 0.0,
            sprint_proc_cd: 0.0,
        };

        let (hp_dmg, armored, broke) = apply_damage(&mut e, 30.0, Vec2::X * 200.0, false);
        assert_eq!(hp_dmg, 0.0);
        assert!(armored);
        assert!(!broke);
        assert_eq!(e.ai_state, EnemyAiState::Chase);

        let (hp_dmg, armored, broke) = apply_damage(&mut e, 30.0, Vec2::X * 200.0, false);
        assert_eq!(hp_dmg, 10.0);
        assert!(!armored);
        assert!(broke);
        assert_eq!(e.ai_state, EnemyAiState::Stagger);
    }

    #[test]
    fn metal_infusion_clamps_damage_to_30() {
        let mut s = CombatSandbox::new(3);
        let base_dmg = s.compute_damage(SourceKind::Proc, 12.0, 1, false, false);
        assert!((base_dmg - 12.0).abs() < 0.01);

        s.grant_boon_by_id("thunder_infusion", BoonRarity::Common);
        let clamped_dmg = s.compute_damage(SourceKind::Proc, 12.0, 1, false, false);
        assert!((clamped_dmg - 30.0).abs() < 0.01);
    }

    #[test]
    fn thunder_fire_hall_duo_fires_lightning_in_fire_cast() {
        let mut s = CombatSandbox::new(5);
        s.enemies.truncate(1);
        s.enemies[0].pos = Vec2::new(42.0, 0.0);
        s.grant_boon_by_id("thunder_attack", BoonRarity::Common);
        s.grant_boon_by_id("stove_cast", BoonRarity::Common);
        s.grant_boon_by_id("duo_thunder_fire_hall", BoonRarity::Heroic);

        let _ = s.tick(FrameInput {
            cast_pressed: true,
            aim_dir: Vec2::X,
            ..Default::default()
        });
        let mut saw_bolt = false;
        for _ in 0..45 {
            let evs = s.tick(FrameInput::default());
            if evs.iter().any(|e| matches!(e, CombatEvent::LightningArc { .. })) {
                saw_bolt = true;
                break;
            }
        }
        assert!(saw_bolt, "Expected Duo 雷火炼殿 to trigger LightningArc inside fire CastZone");
    }

    #[test]
    fn omega_charge_consumes_magick_and_charges_hex() {
        let mut s = CombatSandbox::new(19);
        s.enemies.clear();
        let initial_magick = s.player.magick;

        for _ in 0..32 {
            let _ = s.tick(FrameInput {
                attack_held: true,
                aim_dir: Vec2::X,
                ..Default::default()
            });
        }
        let _ = s.tick(FrameInput {
            attack_held: false,
            aim_dir: Vec2::X,
            ..Default::default()
        });
        assert_eq!(s.player.action.as_ref().unwrap().kind, ActionKind::OmegaAttack);
        assert!(s.player.magick < initial_magick - 10.0);
        assert!(s.player.hex_charge > 0.0);
    }
}
