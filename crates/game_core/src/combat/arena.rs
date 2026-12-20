use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use crate::action::{can_cancel, next_combo_attack, ActionFrameData, ActionInput, ActionKind, ActionPhase, InputBuffer};
use crate::combat::armor::Armor;
use crate::rng::SeededRngSet;
use rand::Rng;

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnemyKind {
    MeleeGrunt,
    ArmoredCharger,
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
}

#[derive(Debug, Clone)]
pub struct ActiveAction {
    pub kind: ActionKind,
    pub frame: u16,
    pub dir: Vec2,
    pub hit_ids: HashSet<u32>,
}

#[derive(Debug, Clone)]
pub struct CastZone {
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
    pub magick: f32,
    pub max_magick: f32,
    pub sprinting: bool,
    pub combo_step: u8,
    pub combo_reset_timer: f32,
    pub action: Option<ActiveAction>,
    pub input_buffer: InputBuffer,
    pub flash_timer: f32,
    /// 长按蓄力计时（> 0 表示正在蓄力）
    pub charge_time: f32,
    pub charging_special: bool,
    pub cast_cooldown: f32,
    pub dash_cooldown: f32,
    pub invuln_timer: f32,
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

/// 逻辑层向表现层输出的只读事件通知（音效、粒子、震屏、飘字）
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
    },
    ArmorBreak { enemy_id: u32, pos: Vec2 },
    EnemyKilled { enemy_id: u32, kind: EnemyKind, pos: Vec2 },
    PlayerHit { pos: Vec2, damage: f32 },
    CastPlaced { pos: Vec2, radius: f32 },
    WaveSpawned { wave: u32 },
}

pub struct CombatSandbox {
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub cast_zones: Vec<CastZone>,
    pub hitstop_frames: u8,
    pub wave: u32,
    pub kills: u32,
    pub next_enemy_id: u32,
    pub wave_respawn_timer: f32,
    pub rng: SeededRngSet,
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
            hitstop_frames: 0,
            wave: 0,
            kills: 0,
            next_enemy_id: 1,
            wave_respawn_timer: 0.0,
            rng: SeededRngSet::from_seed(seed),
        };
        s.spawn_next_wave();
        s
    }

    pub fn reset(&mut self) {
        self.player = Player::default();
        self.enemies.clear();
        self.cast_zones.clear();
        self.hitstop_frames = 0;
        self.wave = 0;
        self.kills = 0;
        self.wave_respawn_timer = 0.0;
        self.spawn_next_wave();
    }

    pub fn spawn_next_wave(&mut self) -> Vec<CombatEvent> {
        self.wave += 1;
        let grunt_count = 2 + (self.wave.min(4) as usize);
        let armored_count = if self.wave >= 1 { 1 + ((self.wave - 1) / 2).min(2) as usize } else { 0 };

        for _ in 0..grunt_count {
            let id = self.alloc_id();
            let pos = self.pick_spawn_pos();
            self.enemies.push(Enemy {
                id,
                kind: EnemyKind::MeleeGrunt,
                pos,
                vel: Vec2::ZERO,
                facing: -pos.normalize_or_zero(),
                radius: 17.0,
                hp: 55.0 + (self.wave as f32 - 1.0) * 8.0,
                max_hp: 55.0 + (self.wave as f32 - 1.0) * 8.0,
                armor: None,
                ai_state: EnemyAiState::Chase,
                state_timer: 0.0,
                flash_timer: 0.0,
                attack_hit_player: false,
                slow_timer: 0.0,
            });
        }

        for _ in 0..armored_count {
            let id = self.alloc_id();
            let pos = self.pick_spawn_pos();
            let armor_max = 60.0 + (self.wave as f32 - 1.0) * 15.0;
            self.enemies.push(Enemy {
                id,
                kind: EnemyKind::ArmoredCharger,
                pos,
                vel: Vec2::ZERO,
                facing: -pos.normalize_or_zero(),
                radius: 23.0,
                hp: 95.0 + (self.wave as f32 - 1.0) * 18.0,
                max_hp: 95.0 + (self.wave as f32 - 1.0) * 18.0,
                armor: Some(Armor::new(armor_max)),
                ai_state: EnemyAiState::Chase,
                state_timer: 0.0,
                flash_timer: 0.0,
                attack_hit_player: false,
                slow_timer: 0.0,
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
            let x = self.rng.enemy.gen_range(-(ARENA_HALF_W - 60.0)..(ARENA_HALF_W - 60.0));
            let y = self.rng.enemy.gen_range(-(ARENA_HALF_H - 60.0)..(ARENA_HALF_H - 60.0));
            let candidate = Vec2::new(x, y);
            if candidate.distance(self.player.pos) > 180.0 {
                return candidate;
            }
        }
        Vec2::new(ARENA_HALF_W - 90.0, 0.0)
    }

    /// 60Hz 固定时间步推进；返回只读事件通知
    pub fn tick(&mut self, input: FrameInput) -> Vec<CombatEvent> {
        let mut events = Vec::new();

        // Hitstop：受击停顿期间冻结实体模拟，但仍保留输入缓冲写入
        if input.attack_pressed {
            self.player.input_buffer.push(ActionInput::Attack, InputBuffer::DEFAULT_FRAMES);
        }
        if input.special_pressed {
            self.player.input_buffer.push(ActionInput::Special, InputBuffer::DEFAULT_FRAMES);
        }
        if input.cast_pressed {
            self.player.input_buffer.push(ActionInput::Cast, InputBuffer::DEFAULT_FRAMES);
        }
        if input.dash_pressed {
            self.player.input_buffer.push(ActionInput::Dash, InputBuffer::DEFAULT_FRAMES);
        }

        if self.hitstop_frames > 0 {
            self.hitstop_frames -= 1;
            return events;
        }

        self.tick_player(input, &mut events);
        self.tick_cast_zones(&mut events);
        self.tick_enemies(&mut events);
        self.resolve_enemy_separation();
        self.clamp_all_entities();

        // 自动清波后刷新下一波
        if self.enemies.is_empty() {
            self.wave_respawn_timer += FIXED_DT;
            if self.wave_respawn_timer >= 1.1 {
                self.wave_respawn_timer = 0.0;
                events.extend(self.spawn_next_wave());
            }
        }

        events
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
        self.player.magick = (self.player.magick + 10.0 * FIXED_DT).min(self.player.max_magick);

        if self.player.combo_reset_timer > 0.0 {
            self.player.combo_reset_timer -= FIXED_DT;
            if self.player.combo_reset_timer <= 0.0 {
                self.player.combo_step = 0;
            }
        }

        // 长按蓄力 Ω 技检测（可在 idle / sprint 时蓄力）
        let charging_allowed = self.player.action.is_none();
        if charging_allowed && (input.attack_held || input.special_held) && self.player.magick >= Self::OMEGA_MAGICK_COST {
            if self.player.charge_time == 0.0 {
                self.player.charging_special = input.special_held && !input.attack_held;
            }
            self.player.charge_time += FIXED_DT;
        } else if self.player.charge_time >= Self::CHARGE_THRESHOLD && !input.attack_held && !input.special_held {
            let omega = if self.player.charging_special {
                ActionInput::OmegaSpecial
            } else {
                ActionInput::OmegaAttack
            };
            self.player.charge_time = 0.0;
            self.player.input_buffer.push(omega, InputBuffer::DEFAULT_FRAMES);
        } else if !input.attack_held && !input.special_held {
            self.player.charge_time = 0.0;
        }

        // 检查是否可消费预输入缓冲
        let current_action = self.player.action.as_ref().map(|a| (a.kind, a.frame));
        let magick = self.player.magick;
        let cast_cd = self.player.cast_cooldown;
        let dash_cd = self.player.dash_cooldown;

        let consumed = self.player.input_buffer.consume_if_allowed(|next| {
            let resource_ok = match next {
                ActionInput::Cast => magick >= Self::CAST_MAGICK_COST && cast_cd <= 0.0,
                ActionInput::OmegaAttack | ActionInput::OmegaSpecial => magick >= Self::OMEGA_MAGICK_COST,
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

        // 执行当前动作或普通移动/奔跑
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
                    let lunge = if act.frame < 6 { 320.0 } else { 0.0 };
                    self.player.vel = act.dir * lunge;
                }
                ActionKind::OmegaSpecial | ActionKind::Cast => {
                    self.player.vel = Vec2::ZERO;
                }
            }

            self.player.pos += self.player.vel * FIXED_DT;

            if phase == ActionPhase::Active {
                self.check_player_hitbox(&mut act, events);
            }

            act.frame += 1;
            if act.frame < data.total() {
                self.player.action = Some(act);
            } else {
                // 闪避结束后仍按住闪避键且在移动 -> 转入奔跑（Sprint）
                if act.kind == ActionKind::Dash && input.dash_held && move_dir.length_squared() > 0.001 {
                    self.player.sprinting = true;
                }
            }
        } else {
            // 维持或退出奔跑
            if !input.dash_held || move_dir.length_squared() < 0.001 {
                self.player.sprinting = false;
            }
            let base_speed = if self.player.sprinting {
                390.0
            } else if self.player.charge_time > 0.08 {
                125.0 // 蓄力时微慢步，提升手感
            } else {
                265.0
            };
            self.player.vel = move_dir * base_speed;
            self.player.pos += self.player.vel * FIXED_DT;
            if move_dir.length_squared() > 0.001 {
                self.player.facing = move_dir;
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
                self.player.magick -= Self::CAST_MAGICK_COST;
                self.player.cast_cooldown = 0.35;
                let pos = self.player.pos + aim_dir * 42.0;
                self.cast_zones.push(CastZone {
                    pos,
                    radius: 96.0,
                    remaining: 3.2,
                    tick_timer: 0.1,
                });
                events.push(CombatEvent::CastPlaced { pos, radius: 96.0 });
                (ActionKind::Cast, aim_dir)
            }
            ActionInput::Dash => {
                self.player.dash_cooldown = 0.24;
                self.player.charge_time = 0.0;
                let d = if move_dir.length_squared() > 0.001 { move_dir } else { aim_dir };
                (ActionKind::Dash, d)
            }
            ActionInput::OmegaAttack => {
                self.player.magick -= Self::OMEGA_MAGICK_COST;
                self.player.combo_step = 0;
                (ActionKind::OmegaAttack, aim_dir)
            }
            ActionInput::OmegaSpecial => {
                self.player.magick -= Self::OMEGA_MAGICK_COST;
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
        });
        events.push(CombatEvent::ActionStarted {
            kind,
            pos: self.player.pos,
            dir,
        });
    }

    fn check_player_hitbox(&mut self, act: &mut ActiveAction, events: &mut Vec<CombatEvent>) {
        let (range, min_dot, dmg, knockback, heavy) = match act.kind {
            ActionKind::Attack1 => (98.0, 0.20, 22.0, 210.0, false),
            ActionKind::Attack2 => (104.0, 0.15, 25.0, 230.0, false),
            ActionKind::Attack3 => (128.0, -0.05, 42.0, 360.0, true),
            ActionKind::Special => (135.0, -0.30, 34.0, 300.0, true),
            ActionKind::OmegaAttack => (165.0, -1.0, 68.0, 440.0, true),
            ActionKind::OmegaSpecial => (195.0, -1.0, 76.0, 480.0, true),
            ActionKind::Dash | ActionKind::Cast => return,
        };

        let mut hit_any = false;
        let mut broke_any = false;
        let mut killed_indices = Vec::new();

        for (idx, enemy) in self.enemies.iter_mut().enumerate() {
            if act.hit_ids.contains(&enemy.id) {
                continue;
            }
            let offset = enemy.pos - self.player.pos;
            let dist = offset.length();
            if dist > range + enemy.radius {
                continue;
            }
            let dir = if dist > 0.001 { offset / dist } else { act.dir };
            if min_dot > -0.99 && act.dir.dot(dir) < min_dot {
                continue;
            }

            act.hit_ids.insert(enemy.id);
            hit_any = true;
            enemy.flash_timer = 0.10;

            let (hp_dmg, armored, broke) = apply_damage(enemy, dmg, dir * knockback, heavy);
            if broke {
                broke_any = true;
                events.push(CombatEvent::ArmorBreak {
                    enemy_id: enemy.id,
                    pos: enemy.pos,
                });
            }
            events.push(CombatEvent::EnemyHit {
                enemy_id: enemy.id,
                pos: enemy.pos,
                dir,
                damage: dmg,
                armored,
                heavy: heavy || broke,
            });

            if hp_dmg > 0.0 && enemy.hp <= 0.0 {
                killed_indices.push(idx);
            }
        }

        for idx in killed_indices.into_iter().rev() {
            let e = self.enemies.swap_remove(idx);
            self.kills += 1;
            events.push(CombatEvent::EnemyKilled {
                enemy_id: e.id,
                kind: e.kind,
                pos: e.pos,
            });
        }

        if broke_any {
            self.hitstop_frames = self.hitstop_frames.max(6);
        } else if hit_any {
            self.hitstop_frames = self.hitstop_frames.max(if heavy { 4 } else { 2 });
        }
    }

    fn tick_cast_zones(&mut self, events: &mut Vec<CombatEvent>) {
        let mut killed_ids = Vec::new();
        for zone in &mut self.cast_zones {
            zone.remaining -= FIXED_DT;
            zone.tick_timer -= FIXED_DT;
            let do_tick = zone.tick_timer <= 0.0;
            if do_tick {
                zone.tick_timer = 0.45;
            }

            for enemy in &mut self.enemies {
                if enemy.pos.distance(zone.pos) <= zone.radius + enemy.radius {
                    enemy.slow_timer = 0.25;
                    if do_tick {
                        let (_, armored, broke) = apply_damage(enemy, 8.0, Vec2::ZERO, false);
                        if broke {
                            events.push(CombatEvent::ArmorBreak {
                                enemy_id: enemy.id,
                                pos: enemy.pos,
                            });
                        }
                        events.push(CombatEvent::EnemyHit {
                            enemy_id: enemy.id,
                            pos: enemy.pos,
                            dir: (enemy.pos - zone.pos).normalize_or_zero(),
                            damage: 8.0,
                            armored,
                            heavy: false,
                        });
                        if enemy.hp <= 0.0 {
                            killed_ids.push(enemy.id);
                        }
                    }
                }
            }
        }

        if !killed_ids.is_empty() {
            for id in killed_ids {
                if let Some(pos) = self.enemies.iter().position(|e| e.id == id) {
                    let e = self.enemies.swap_remove(pos);
                    self.kills += 1;
                    events.push(CombatEvent::EnemyKilled {
                        enemy_id: e.id,
                        kind: e.kind,
                        pos: e.pos,
                    });
                }
            }
        }

        self.cast_zones.retain(|z| z.remaining > 0.0);
    }

    fn tick_enemies(&mut self, events: &mut Vec<CombatEvent>) {
        let player_pos = self.player.pos;
        let player_radius = self.player.radius;

        for enemy in &mut self.enemies {
            enemy.flash_timer = (enemy.flash_timer - FIXED_DT).max(0.0);
            enemy.slow_timer = (enemy.slow_timer - FIXED_DT).max(0.0);
            let slow_mul = if enemy.slow_timer > 0.0 { 0.48 } else { 1.0 };

            let to_player = player_pos - enemy.pos;
            let dist = to_player.length();
            let dir_to_player = if dist > 0.001 { to_player / dist } else { Vec2::X };

            // 速度阻尼（击退衰减）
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
                        EnemyKind::MeleeGrunt => (135.0, 62.0, 0.42),
                        EnemyKind::ArmoredCharger => (110.0, 210.0, 0.65),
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
                    if enemy.kind == EnemyKind::ArmoredCharger {
                        enemy.facing = dir_to_player;
                    }
                    if enemy.state_timer <= 0.0 {
                        enemy.ai_state = EnemyAiState::Attack;
                        enemy.state_timer = match enemy.kind {
                            EnemyKind::MeleeGrunt => 0.22,
                            EnemyKind::ArmoredCharger => 0.34,
                        };
                    }
                }
                EnemyAiState::Attack => {
                    enemy.state_timer -= FIXED_DT;
                    let attack_speed = match enemy.kind {
                        EnemyKind::MeleeGrunt => 210.0,
                        EnemyKind::ArmoredCharger => 440.0,
                    };
                    enemy.pos += enemy.facing * attack_speed * slow_mul * FIXED_DT;

                    let hit_range = enemy.radius + player_radius + 10.0;
                    if !enemy.attack_hit_player && enemy.pos.distance(player_pos) <= hit_range {
                        enemy.attack_hit_player = true;
                        if !self.player.is_invulnerable() {
                            let dmg = match enemy.kind {
                                EnemyKind::MeleeGrunt => 10.0,
                                EnemyKind::ArmoredCharger => 18.0,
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
                            EnemyKind::MeleeGrunt => 0.45,
                            EnemyKind::ArmoredCharger => 0.65,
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

/// 返回 (实际扣除的 HP, 是否被护甲拦截, 是否刚刚破甲)
fn apply_damage(enemy: &mut Enemy, damage: f32, knockback: Vec2, heavy: bool) -> (f32, bool, bool) {
    if let Some(armor) = &mut enemy.armor {
        if armor.is_active() {
            let (overflow, broke) = armor.absorb(damage);
            if broke {
                // 破甲瞬间：大硬直 + 击退
                enemy.hp = (enemy.hp - overflow).max(0.0);
                enemy.ai_state = EnemyAiState::Stagger;
                enemy.state_timer = 1.25;
                enemy.vel += knockback * 1.15;
                return (overflow, false, true);
            }
            // 有护甲期间：霸体，不吃受击硬直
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
        assert_eq!(buf.consume_if_allowed(|i| i == ActionInput::Dash), Some(ActionInput::Dash));
        assert!(buf.pending.is_none());

        buf.push(ActionInput::Attack, 2);
        buf.tick();
        buf.tick();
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

        // 推到 dash_cancel_from (5) 帧，同时输入 Dash
        for _ in 0..4 {
            let _ = s.tick(FrameInput { aim_dir: Vec2::X, ..Default::default() });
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
    fn armored_enemy_ignores_stagger_until_armor_breaks() {
        let mut e = Enemy {
            id: 99,
            kind: EnemyKind::ArmoredCharger,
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
        assert!(e.state_timer >= 1.0);
    }

    #[test]
    fn dash_hold_transitions_to_sprint_and_stays_in_arena() {
        let mut s = CombatSandbox::new(11);
        s.enemies.clear();

        let _ = s.tick(FrameInput {
            dash_pressed: true,
            dash_held: true,
            move_dir: Vec2::X,
            ..Default::default()
        });
        for _ in 0..25 {
            let _ = s.tick(FrameInput {
                dash_held: true,
                move_dir: Vec2::X,
                ..Default::default()
            });
        }
        assert!(s.player.sprinting);

        for _ in 0..120 {
            let _ = s.tick(FrameInput {
                dash_held: true,
                move_dir: Vec2::X,
                ..Default::default()
            });
        }
        assert!(s.player.pos.x <= ARENA_HALF_W - s.player.radius + 0.001);
    }

    #[test]
    fn omega_charge_consumes_magick() {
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
    }
}
