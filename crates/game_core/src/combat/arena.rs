use glam::Vec2;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

use crate::action::{
    can_cancel, next_combo_attack, ActionFrameData, ActionInput, ActionKind, ActionPhase,
    InputBuffer,
};
use crate::boons::draft::{generate_draft, DraftOption};
use crate::boons::graph::{BoonDef, BoonLoadout, BoonRarity};
use crate::combat::armor::Armor;
use crate::combat::context::{DamageContext, DamageTraceStep, SourceKind};
use crate::combat::pipeline::{resolve_damage, DamageModifier};
use crate::combat::weapon::{
    behavior_for, SpecialTraitEffect, WeaponAspectId, WeaponHammerId,
};
use crate::dialogue::{has_unread_priority, mark_seen, pick_next, DialogueEntry};
use crate::facts::WorldFacts;
use crate::hex_tree::{HexNode, HexTreeState};
use crate::meta::{ArcanaBoard, ArcanaCard, MetaSettings};
use crate::rng::SeededRngSet;
use crate::room::director::RunDirector;
use crate::room::layout::{
    BiomeId, DoorReward, ExitDoor, ObstacleRect, RoomKind, RoomTemplate, RouteId,
};
use crate::save::{MetaSave, RunSave, SAVE_SCHEMA_VERSION};
use crate::state::{GameStateStack, Overlay, RunFlow};
use rand::seq::SliceRandom;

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
    pub cast_held: bool,
    pub dash_pressed: bool,
    pub dash_held: bool,
    pub hex_pressed: bool,
    pub interact_pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnemyKind {
    /// 忘川茶肆练功木桩（对标哈迪斯「骨头人 Skelly」：无限气血，可测试连招、冲刺斩、背刺与实时 DPS）
    TrainingDummy,
    /// 纸扎游卒：近战杂兵，无护甲，吃硬直与击退
    PaperGrunt,
    /// 铜甲夜叉：重甲冲锋怪，破甲前霸体，破甲触发大硬直
    BronzeYaksha,
    // ===== Route B 上行·登天门 特色杂兵 =====
    /// 纸扎傀儡（纸扎荒村）：高速低血，贴脸快攻
    PaperEffigy,
    /// 雾鹤雏（雾锁蜀道）：远程吐雾弹
    MistCraneMinion,
    /// 堕仙兵（破败瑶池）：重甲慢速高伤
    FallenSoldier,
    /// 天兵（南天门）：高速高血高伤，终局精英兵
    HeavenGuard,
    /// 黑无常 · 范无救（Boss）：重枷近身砸地冲锋
    BlackGuard,
    /// 白无常 · 谢必安（Boss）：长舌远程魂符牵制
    WhiteGuard,
    /// 河伯化身（第二区 Boss）：环形潮汐魂符 + 水浪重撞
    RiverGod,
    /// 钟馗试炼（第三区 Boss）：重剑斩击 + 镇邪印环
    ZhongKuiBoss,
    /// 阎罗天子（第四区终局 Boss）：八荒生死符阵 + 天子御印冲锋
    YanluoBoss,
    /// 纸嫁衣邪魅（Route B 第 1 区 Boss）
    PaperBrideBoss,
    /// 云雾仙鹤（Route B 第 2 区 Boss）
    MistCraneBoss,
    /// 堕仙剑灵（Route B 第 3 区 Boss）
    FallenImmortalBoss,
    /// 天门镇守巨灵（Route B 终局 Boss）
    HeavenMarshalBoss,
}

impl EnemyKind {
    pub fn display_name(self) -> &'static str {
        match self {
            EnemyKind::TrainingDummy => "练功木桩",
            EnemyKind::PaperGrunt => "纸扎游卒",
            EnemyKind::BronzeYaksha => "铜甲夜叉",
            EnemyKind::PaperEffigy => "纸扎傀儡",
            EnemyKind::MistCraneMinion => "雾鹤雏",
            EnemyKind::FallenSoldier => "堕仙兵",
            EnemyKind::HeavenGuard => "天兵",
            EnemyKind::BlackGuard => "黑无常·范无救",
            EnemyKind::WhiteGuard => "白无常·谢必安",
            EnemyKind::RiverGod => "河伯化身",
            EnemyKind::ZhongKuiBoss => "钟馗试炼",
            EnemyKind::YanluoBoss => "阎罗天子",
            EnemyKind::PaperBrideBoss => "纸嫁衣邪魅",
            EnemyKind::MistCraneBoss => "云雾仙鹤",
            EnemyKind::FallenImmortalBoss => "堕仙剑灵",
            EnemyKind::HeavenMarshalBoss => "天门镇守巨灵",
        }
    }

    pub fn is_dummy(self) -> bool {
        self == EnemyKind::TrainingDummy
    }

    pub fn is_boss(self) -> bool {
        matches!(
            self,
            EnemyKind::BlackGuard
                | EnemyKind::WhiteGuard
                | EnemyKind::RiverGod
                | EnemyKind::ZhongKuiBoss
                | EnemyKind::YanluoBoss
                | EnemyKind::PaperBrideBoss
                | EnemyKind::MistCraneBoss
                | EnemyKind::FallenImmortalBoss
                | EnemyKind::HeavenMarshalBoss
        )
    }

    /// 是否为远程攻击型敌人（走弹幕逻辑而非贴身碰撞）
    pub fn is_ranged(self) -> bool {
        matches!(self, EnemyKind::WhiteGuard | EnemyKind::MistCraneMinion)
    }

    /// 是否为重甲冲锋型杂兵（闪避后撞墙会眩晕）
    pub fn is_charger(self) -> bool {
        matches!(self, EnemyKind::BronzeYaksha | EnemyKind::FallenSoldier)
    }

    /// 上行·登天门（Route B）专属杂兵
    pub fn is_route_b_minion(self) -> bool {
        matches!(
            self,
            EnemyKind::PaperEffigy
                | EnemyKind::MistCraneMinion
                | EnemyKind::FallenSoldier
                | EnemyKind::HeavenGuard
        )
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
    pub max_windup: f32,
    pub pattern_step: u8,
    pub flash_timer: f32,
    pub attack_hit_player: bool,
    pub slow_timer: f32,
    pub snare_timer: f32,
    pub ink_mark_timer: f32,
    pub karma_fire_stacks: u32,
    pub karma_fire_tick: f32,
    pub shock_timer: f32,
    pub sprint_proc_cd: f32,
    pub ranged_shot_done: bool,
    pub vulnerable_timer: f32,
    pub phase2: bool,
    pub stagger_resist_timer: f32,
    pub recent_staggers: u8,
    pub hit_wall_slam_cd: f32,
}

/// 敌方弹幕（白无常·谢必安 长舌魂符 / Boss 环形弹幕）
#[derive(Debug, Clone)]
pub struct Projectile {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub damage: f32,
    pub life: f32,
}

/// 玩家穿透剑气波（由欧冶神锤「裂空墨浪」释放）
#[derive(Debug, Clone)]
pub struct PlayerProjectile {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub damage: f32,
    pub life: f32,
    pub hit_ids: HashSet<u32>,
}

/// 延迟地面预警爆区（Boss / 精英点名打击，圆环由内向外蓄满后引爆）
#[derive(Debug, Clone)]
pub struct HazardZone {
    pub pos: Vec2,
    pub radius: f32,
    pub timer: f32,
    pub max_timer: f32,
    pub damage: f32,
}

/// 多波次增援的地面召唤预警圈（提前 0.85s 提示落点，杜绝贴脸刷怪）
#[derive(Debug, Clone)]
pub struct PendingSpawn {
    pub kind: EnemyKind,
    pub pos: Vec2,
    pub scale: f32,
    pub timer: f32,
    pub max_timer: f32,
}

/// 清房后掉落在房间内的实体奖励（走近按 E / 点击互动拾取后才解锁出口房门）
#[derive(Debug, Clone)]
pub struct RoomPickup {
    pub pos: Vec2,
    pub reward: DoorReward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubStationId {
    WeaponRack,
    ArcanaAltar,
    Npc(&'static str),
    GateUnderworld,
    GateHeaven,
    ResumeRun,
}

#[derive(Debug, Clone)]
pub struct HubStation {
    pub id: HubStationId,
    pub pos: Vec2,
    pub label: &'static str,
    pub radius: f32,
}

/// 当前玩家身旁可交互的世界目标（供 HUD 显示 `[E]` 提示与移动端「互动」键高亮）
#[derive(Debug, Clone)]
pub enum WorldInteractable {
    Pickup {
        pos: Vec2,
        reward: DoorReward,
    },
    Door {
        index: usize,
        pos: Vec2,
        reward: DoorReward,
        next_kind: RoomKind,
    },
    ShopOffer {
        index: usize,
        pos: Vec2,
        name: &'static str,
        cost: u32,
    },
    NpcEncounter {
        pos: Vec2,
    },
    HubStation {
        id: HubStationId,
        pos: Vec2,
        label: &'static str,
    },
}

impl WorldInteractable {
    pub fn pos(&self) -> Vec2 {
        match self {
            WorldInteractable::Pickup { pos, .. }
            | WorldInteractable::Door { pos, .. }
            | WorldInteractable::ShopOffer { pos, .. }
            | WorldInteractable::NpcEncounter { pos }
            | WorldInteractable::HubStation { pos, .. } => *pos,
        }
    }

    pub fn prompt_text(&self) -> String {
        match self {
            WorldInteractable::Pickup { reward, .. } => format!("拾取 · {}", reward.label()),
            WorldInteractable::Door {
                reward, next_kind, ..
            } => format!("进入 · {} ({})", reward.label(), next_kind.label()),
            WorldInteractable::ShopOffer { name, cost, .. } => format!("购买 · {name} ({cost} 香火)"),
            WorldInteractable::NpcEncounter { .. } => "与茶棚掌柜交谈".to_owned(),
            WorldInteractable::HubStation { label, .. } => (*label).to_owned(),
        }
    }
}

/// 执行世界交互后的反馈（供表现层决定是否读取断点续玩档等）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractOutcome {
    Consumed,
    ResumeRunRequested,
}

#[derive(Debug, Clone)]
pub struct ActiveAction {
    pub kind: ActionKind,
    pub frame: u16,
    pub dir: Vec2,
    pub hit_ids: HashSet<u32>,
    pub ink_puddle_spawned: bool,
    pub hex_triggered: bool,
    pub wave_spawned: bool,
}

#[derive(Debug, Clone)]
pub struct CastZone {
    pub pos: Vec2,
    pub radius: f32,
    pub remaining: f32,
    pub max_duration: f32,
    pub tick_timer: f32,
    pub duo_bolt_timer: f32,
    pub is_fire: bool,
    pub is_thunder: bool,
    /// 木系「荆棘缠魂」阵：持续吸炁并强化束缚
    pub is_wood: bool,
    /// 哈迪斯 2 Ω 法阵：结束前剧烈引爆大范围法阵
    pub is_omega: bool,
    pub omega_detonated: bool,
}

#[derive(Debug, Clone)]
pub struct InkPuddle {
    pub pos: Vec2,
    pub radius: f32,
    pub remaining: f32,
}

#[derive(Debug, Clone)]
pub struct FirePatch {
    pub pos: Vec2,
    pub radius: f32,
    pub remaining: f32,
    pub tick_timer: f32,
}

#[derive(Debug, Clone)]
pub struct ShopOffer {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub cost: u32,
    pub sold: bool,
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
    pub hex_charge: f32,
    pub hex_max_charge: f32,
    /// 逆天改命（哈迪斯「死里逃生」）：致命一击时消耗 1 次，满震退并恢复 50% 气血
    pub death_defiances: u8,
    pub max_death_defiances: u8,
    /// 多段冲刺充能（默认 2 段，行云流水神锤升至 3 段）
    pub dash_charges: u8,
    pub max_dash_charges: u8,
    pub dash_recharge_timer: f32,
    /// 冲刺结束后的 0.14s 内按普攻仍可触发「冲刺攻击」(Dash-Strike)
    pub dash_strike_window: f32,
    pub sprinting: bool,
    pub combo_step: u8,
    pub combo_reset_timer: f32,
    pub action: Option<ActiveAction>,
    pub input_buffer: InputBuffer,
    pub flash_timer: f32,
    pub charge_time: f32,
    pub charging_special: bool,
    pub charging_cast: bool,
    pub cast_cooldown: f32,
    pub dash_cooldown: f32,
    pub invuln_timer: f32,
    pub fire_trail_timer: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            pos: Vec2::new(0.0, -210.0),
            vel: Vec2::ZERO,
            facing: Vec2::Y,
            radius: 18.0,
            hp: 100.0,
            max_hp: 100.0,
            magick: 100.0,
            max_magick: 100.0,
            hex_charge: 0.0,
            hex_max_charge: 100.0,
            death_defiances: 0,
            max_death_defiances: 1,
            dash_charges: 2,
            max_dash_charges: 2,
            dash_recharge_timer: 0.0,
            dash_strike_window: 0.0,
            sprinting: false,
            combo_step: 0,
            combo_reset_timer: 0.0,
            action: None,
            input_buffer: InputBuffer::default(),
            flash_timer: 0.0,
            charge_time: 0.0,
            charging_special: false,
            charging_cast: false,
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
        backstab: bool,
        crit: bool,
        element_tag: HitElement,
    },
    WallSlam { pos: Vec2, damage: f32 },
    DeathDefiance { pos: Vec2, remaining: u8 },
    LightningArc { from: Vec2, to: Vec2 },
    FireDetonate { pos: Vec2, radius: f32 },
    OmegaCastDetonate { pos: Vec2, radius: f32 },
    HazardDetonate { pos: Vec2, radius: f32 },
    ArmorBreak { enemy_id: u32, pos: Vec2 },
    EnemyKilled { enemy_id: u32, kind: EnemyKind, pos: Vec2 },
    PlayerHit { pos: Vec2, damage: f32 },
    CastPlaced {
        pos: Vec2,
        radius: f32,
        is_fire: bool,
        is_thunder: bool,
        is_wood: bool,
        is_omega: bool,
    },
    HexCast { pos: Vec2, radius: f32 },
    BossAssist { pos: Vec2, label: &'static str },
    WaveIncoming { wave: u8, total_waves: u8 },
    PickupSpawned { pos: Vec2, reward: DoorReward },
    RoomCleared { room_name: String, reward: DoorReward },
    RoomEntered { depth: u32, total: u32, name: String },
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
    pub is_crit: bool,
    pub steps: Vec<DamageTraceStep>,
}

/// 伤害计算所需的目标状态快照（所有乘区统一进入 5 阶段管线与 Trace）
#[derive(Debug, Clone, Copy, Default)]
pub struct TargetDamageFlags {
    pub armored: bool,
    pub in_fire_cast: bool,
    pub vulnerable: bool,
    pub slowed: bool,
    pub burning: bool,
    pub backstab: bool,
    pub is_dash_strike: bool,
}

pub struct CombatSandbox {
    pub state_stack: GameStateStack,
    pub facts: WorldFacts,
    pub director: RunDirector,
    pub current_room: RoomTemplate,
    pub doors: Vec<ExitDoor>,
    pub doors_unlocked: bool,
    pub room_reward_granted: bool,
    pub pending_pickup: Option<RoomPickup>,
    pub shop_offers: Vec<ShopOffer>,
    pub npc_resolved: bool,
    pub coins: u32,
    pub settlement_victory: bool,
    pub settlement_reason: String,

    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub projectiles: Vec<Projectile>,
    pub player_projectiles: Vec<PlayerProjectile>,
    pub hazard_zones: Vec<HazardZone>,
    pub pending_spawns: Vec<PendingSpawn>,
    pub pending_waves: Vec<Vec<(EnemyKind, Vec2, f32)>>,
    pub current_wave: u8,
    pub total_waves: u8,
    pub cast_zones: Vec<CastZone>,
    pub ink_puddles: Vec<InkPuddle>,
    pub fire_patches: Vec<FirePatch>,
    pub hitstop_frames: u8,
    pub kills: u32,
    pub next_enemy_id: u32,
    pub rng: SeededRngSet,

    pub catalog: Vec<BoonDef>,
    pub boons: BoonLoadout,
    pub draft_options: Vec<DraftOption>,
    pub draft_pending: bool,
    pub draft_filter_god: Option<String>,
    pub hammers: Vec<WeaponHammerId>,
    pub hammer_options: Vec<WeaponHammerId>,
    pub hammer_pending: bool,
    pub pom_options: Vec<String>,
    pub pom_pending: bool,
    pub rerolls_left: u32,
    pub damage_logs: VecDeque<DamageLogEntry>,
    pub god_mode: bool,
    pub infinite_magick: bool,

    // 忘川茶肆可走动庭院 Hub / 优先级对话 / 命格符盘 / 练功木桩 DPS / 双存档
    pub arcana_catalog: Vec<ArcanaCard>,
    pub arcana_board: ArcanaBoard,
    pub meta_settings: MetaSettings,
    pub dialogues: Vec<DialogueEntry>,
    pub active_dialogue: Option<(DialogueEntry, usize)>,
    pub arcana_open: bool,
    pub weapon_rack_open: bool,
    pub hub_overview_open: bool,
    pub save_dirty_meta: bool,
    pub save_dirty_run: bool,
    pub weapon_aspect: WeaponAspectId,
    pub selected_route: RouteId,
    pub hex_catalog: Vec<HexNode>,
    pub hex_tree: HexTreeState,
    pub hex_tree_open: bool,
    pub hub_clock: f32,
    pub dummy_damage_history: VecDeque<(f32, f32)>,
    pub dummy_dps: f32,
}

impl CombatSandbox {
    pub const CHARGE_THRESHOLD: f32 = 0.42;
    pub const OMEGA_MAGICK_COST: f32 = 25.0;
    pub const OMEGA_CAST_MAGICK_COST: f32 = 20.0;
    pub const CAST_MAGICK_COST: f32 = 10.0;

    /// 用显式数据构造（测试 / 生产注入路径）
    pub fn from_data(seed: u64, data: crate::data_loader::GameData) -> Self {
        let mut rng = SeededRngSet::from_seed(seed);
        let mut director = RunDirector::with_rooms(data.rooms);
        let start_room = director.pick_template(RoomKind::Combat, &mut rng);

        let mut facts = WorldFacts::default();
        facts.set_flag("equipped_weapon:judge_brush");
        facts.set_flag("god_mode_off");

        let mut s = Self {
            state_stack: GameStateStack::new(RunFlow::Hub),
            facts,
            director,
            current_room: start_room,
            doors: Vec::new(),
            doors_unlocked: false,
            room_reward_granted: false,
            pending_pickup: None,
            shop_offers: Vec::new(),
            npc_resolved: false,
            coins: 35,
            settlement_victory: false,
            settlement_reason: String::new(),
            player: Player::default(),
            enemies: Vec::new(),
            projectiles: Vec::new(),
            player_projectiles: Vec::new(),
            hazard_zones: Vec::new(),
            pending_spawns: Vec::new(),
            pending_waves: Vec::new(),
            current_wave: 1,
            total_waves: 1,
            cast_zones: Vec::new(),
            ink_puddles: Vec::new(),
            fire_patches: Vec::new(),
            hitstop_frames: 0,
            kills: 0,
            next_enemy_id: 1,
            rng,
            catalog: data.boons,
            boons: BoonLoadout::new(4),
            draft_options: Vec::new(),
            draft_pending: false,
            draft_filter_god: None,
            hammers: Vec::new(),
            hammer_options: Vec::new(),
            hammer_pending: false,
            pom_options: Vec::new(),
            pom_pending: false,
            rerolls_left: 3,
            damage_logs: VecDeque::with_capacity(24),
            god_mode: false,
            infinite_magick: false,
            arcana_catalog: data.arcana,
            arcana_board: ArcanaBoard::default(),
            meta_settings: MetaSettings::default(),
            dialogues: data.dialogues,
            active_dialogue: None,
            arcana_open: false,
            weapon_rack_open: false,
            hub_overview_open: false,
            save_dirty_meta: false,
            save_dirty_run: false,
            weapon_aspect: WeaponAspectId::default(),
            selected_route: RouteId::default(),
            hex_catalog: data.hex_tree,
            hex_tree: HexTreeState::default(),
            hex_tree_open: false,
            hub_clock: 0.0,
            dummy_damage_history: VecDeque::with_capacity(32),
            dummy_dps: 0.0,
        };
        s.apply_arcana_bonuses_to_fresh_run();
        s.setup_hub_courtyard();
        s
    }

    /// 便捷构造：从 assets/data 加载全部配置（失败 fail-fast）
    pub fn new(seed: u64) -> Self {
        let data = crate::data_loader::GameData::load_default()
            .expect("[FATAL] 加载游戏配置失败，无法初始化 CombatSandbox");
        Self::from_data(seed, data)
    }

    pub fn has_hammer(&self, id: WeaponHammerId) -> bool {
        self.hammers.contains(&id)
    }

    pub fn effective_damage_reduction(&self) -> f32 {
        let mut dr = self.meta_settings.damage_reduction();
        if let Some(p) = self.boons.power_of("earth_fortress") {
            dr += 0.20 * p;
        }
        dr.min(0.85)
    }

    /// 忘川茶肆可走动庭院：放置练功木桩（Skelly），清屏战斗残留，玩家可自由走位练招与交互
    pub fn setup_hub_courtyard(&mut self) {
        self.enemies.clear();
        self.projectiles.clear();
        self.player_projectiles.clear();
        self.hazard_zones.clear();
        self.pending_spawns.clear();
        self.pending_waves.clear();
        self.current_wave = 1;
        self.total_waves = 1;
        self.cast_zones.clear();
        self.ink_puddles.clear();
        self.fire_patches.clear();
        self.doors.clear();
        self.doors_unlocked = false;
        self.pending_pickup = None;
        self.shop_offers.clear();
        self.npc_resolved = false;
        self.current_room = RoomTemplate {
            id: "hub_courtyard".into(),
            name: "忘川茶肆 · 往生渡庭院".into(),
            kind: RoomKind::Npc,
            player_spawn: Vec2::new(0.0, -90.0),
            enemy_spawns: vec![Vec2::new(260.0, -25.0)],
            obstacles: Vec::new(),
            lanterns: vec![
                Vec2::new(-380.0, 210.0),
                Vec2::new(380.0, 210.0),
                Vec2::new(-380.0, -195.0),
                Vec2::new(380.0, -195.0),
            ],
        };
        self.player.pos = Vec2::new(0.0, -90.0);
        self.player.vel = Vec2::ZERO;
        self.player.facing = Vec2::Y;
        self.player.hp = self.player.max_hp;
        self.player.magick = self.player.max_magick;
        self.player.dash_charges = self.player.max_dash_charges;
        self.player.action = None;
        self.dummy_damage_history.clear();
        self.dummy_dps = 0.0;
        // 在右侧演武坪放置不死「练功木桩」（对标哈迪斯骨头人 Skelly）
        self.spawn_enemy(EnemyKind::TrainingDummy, Vec2::new(285.0, -35.0), 1.0);
    }

    pub fn hub_stations(&self, has_run_save: bool) -> Vec<HubStation> {
        let mut list = vec![
            HubStation {
                id: HubStationId::GateUnderworld,
                pos: Vec2::new(-185.0, 248.0),
                label: "启程 · 下行闯九幽（鬼市灯街）",
                radius: 56.0,
            },
            HubStation {
                id: HubStationId::GateHeaven,
                pos: Vec2::new(185.0, 248.0),
                label: "启程 · 上行登天门（纸扎荒村）",
                radius: 56.0,
            },
            HubStation {
                id: HubStationId::WeaponRack,
                pos: Vec2::new(-365.0, -45.0),
                label: "欧冶子炉台 · 切换法器",
                radius: 56.0,
            },
            HubStation {
                id: HubStationId::ArcanaAltar,
                pos: Vec2::new(-365.0, 105.0),
                label: "命格神坛 · 符盘与天劫契",
                radius: 56.0,
            },
            HubStation {
                id: HubStationId::Npc("mengpo"),
                pos: Vec2::new(-165.0, 75.0),
                label: "与「孟婆」交谈",
                radius: 50.0,
            },
            HubStation {
                id: HubStationId::Npc("wenpan"),
                pos: Vec2::new(-175.0, -175.0),
                label: "与「文判官」交谈",
                radius: 50.0,
            },
            HubStation {
                id: HubStationId::Npc("ouyezi"),
                pos: Vec2::new(-285.0, -145.0),
                label: "与「欧冶子残魂」交谈",
                radius: 50.0,
            },
            HubStation {
                id: HubStationId::Npc("guanxing"),
                pos: Vec2::new(150.0, 100.0),
                label: "与「观星道人」交谈",
                radius: 50.0,
            },
        ];
        if has_run_save {
            list.push(HubStation {
                id: HubStationId::ResumeRun,
                pos: Vec2::new(0.0, 125.0),
                label: "引魂灯 · 断点续玩",
                radius: 54.0,
            });
        }
        list
    }

    pub fn npc_has_unread_dialogue(&self, npc_id: &str) -> bool {
        has_unread_priority(npc_id, &self.facts, &self.dialogues)
    }

    pub fn shop_pedestal_positions(&self) -> Vec<Vec2> {
        let n = self.shop_offers.len();
        if n == 0 {
            return Vec::new();
        }
        let spacing = 148.0;
        let start_x = -spacing * (n.saturating_sub(1) as f32) * 0.5;
        (0..n)
            .map(|i| Vec2::new(start_x + i as f32 * spacing, 20.0))
            .collect()
    }

    pub fn nearest_interactable(&self, has_run_save: bool) -> Option<WorldInteractable> {
        if self.state_stack.is_combat_paused() || self.state_stack.flow == RunFlow::Settlement {
            return None;
        }
        let p = self.player.pos;

        if self.state_stack.flow == RunFlow::Hub {
            return self
                .hub_stations(has_run_save)
                .into_iter()
                .filter_map(|st| {
                    let d = p.distance(st.pos);
                    (d <= st.radius + 26.0).then_some((d, st))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, st)| WorldInteractable::HubStation {
                    id: st.id,
                    pos: st.pos,
                    label: st.label,
                });
        }

        // 1. 优先房间奖励拾取物（哈迪斯先拿奖励再开门）
        if let Some(pickup) = &self.pending_pickup {
            if p.distance(pickup.pos) <= 78.0 {
                return Some(WorldInteractable::Pickup {
                    pos: pickup.pos,
                    reward: pickup.reward,
                });
            }
        }

        // 2. 商店货摊实体台座
        if self.state_stack.flow == RunFlow::RoomShop {
            let positions = self.shop_pedestal_positions();
            if let Some((_, idx, pos, offer)) = self
                .shop_offers
                .iter()
                .enumerate()
                .filter(|(_, o)| !o.sold)
                .filter_map(|(i, o)| {
                    let pos = *positions.get(i)?;
                    let d = p.distance(pos);
                    (d <= 72.0).then_some((d, i, pos, o))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
            {
                return Some(WorldInteractable::ShopOffer {
                    index: idx,
                    pos,
                    name: offer.name,
                    cost: offer.cost,
                });
            }
        }

        // 3. 奇遇房间 NPC
        if self.state_stack.flow == RunFlow::RoomNpc && !self.npc_resolved {
            let npc_pos = Vec2::new(0.0, 25.0);
            if p.distance(npc_pos) <= 84.0 {
                return Some(WorldInteractable::NpcEncounter { pos: npc_pos });
            }
        }

        // 4. 已解锁的出口房门
        if self.doors_unlocked {
            if let Some((_, d)) = self
                .doors
                .iter()
                .filter_map(|door| {
                    let dist = p.distance(door.pos);
                    (dist <= 78.0).then_some((dist, door))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
            {
                return Some(WorldInteractable::Door {
                    index: d.index,
                    pos: d.pos,
                    reward: d.reward,
                    next_kind: d.next_kind,
                });
            }
        }

        None
    }

    pub fn interact(&mut self, has_run_save: bool) -> Option<InteractOutcome> {
        let target = self.nearest_interactable(has_run_save)?;
        match target {
            WorldInteractable::Pickup { .. } => {
                self.claim_pending_pickup();
                Some(InteractOutcome::Consumed)
            }
            WorldInteractable::Door { index, .. } => {
                let _ = self.enter_door(index);
                self.save_dirty_run = true;
                Some(InteractOutcome::Consumed)
            }
            WorldInteractable::ShopOffer { index, .. } => {
                self.buy_shop_offer(index);
                Some(InteractOutcome::Consumed)
            }
            WorldInteractable::NpcEncounter { .. } => {
                // 奇遇房交互：弹出茶棚二选一由 overlay 接管（或由 UI 直接渲染）
                None
            }
            WorldInteractable::HubStation { id, .. } => match id {
                HubStationId::WeaponRack => {
                    self.open_weapon_rack();
                    Some(InteractOutcome::Consumed)
                }
                HubStationId::ArcanaAltar => {
                    self.open_arcana_board();
                    Some(InteractOutcome::Consumed)
                }
                HubStationId::Npc(npc_id) => {
                    self.open_npc_dialogue(npc_id);
                    Some(InteractOutcome::Consumed)
                }
                HubStationId::GateUnderworld => {
                    self.start_run_on_route(RouteId::Underworld);
                    Some(InteractOutcome::Consumed)
                }
                HubStationId::GateHeaven => {
                    self.start_run_on_route(RouteId::HeavenGate);
                    Some(InteractOutcome::Consumed)
                }
                HubStationId::ResumeRun => Some(InteractOutcome::ResumeRunRequested),
            },
        }
    }

    /// 拾取当前房间的实体奖励并解锁出口房门
    pub fn claim_pending_pickup(&mut self) -> bool {
        let Some(pickup) = self.pending_pickup.take() else {
            return false;
        };
        match pickup.reward {
            DoorReward::BoonThunder => self.open_boon_draft(Some("thunder")),
            DoorReward::BoonStove => self.open_boon_draft(Some("stove")),
            DoorReward::BoonDragon => self.open_boon_draft(Some("dragon")),
            DoorReward::BoonWood => self.open_boon_draft(Some("wood")),
            DoorReward::BoonEarth => self.open_boon_draft(Some("earth")),
            DoorReward::BoonMoon => self.open_boon_draft(Some("moon")),
            DoorReward::CentaurHeart => {
                self.player.max_hp += 25.0;
                self.player.hp = (self.player.hp + 25.0).min(self.player.max_hp);
            }
            DoorReward::PomOfPower => {
                if self.boons.owned.is_empty() {
                    // 尚未拥有神敕时自动转为本路线神敕三选一，绝不空奖
                    self.open_boon_draft_for_route();
                } else {
                    self.open_pom_upgrade();
                }
            }
            DoorReward::DaedalusHammer => {
                self.open_hammer_draft();
            }
            DoorReward::IncenseCoin => self.coins += 55,
            DoorReward::HealTea => {
                self.player.hp = (self.player.hp + 45.0).min(self.player.max_hp);
            }
            _ => {}
        }
        self.doors_unlocked = true;
        self.doors = self.director.generate_doors(&mut self.rng);
        self.save_dirty_run = true;
        true
    }

    pub fn open_hammer_draft(&mut self) {
        let mut pool: Vec<WeaponHammerId> = WeaponHammerId::ALL
            .iter()
            .copied()
            .filter(|h| !self.hammers.contains(h))
            .collect();
        pool.shuffle(&mut self.rng.boon);
        pool.truncate(3);
        if pool.is_empty() {
            self.coins += 60;
            return;
        }
        self.hammer_options = pool;
        self.hammer_pending = true;
        if self.state_stack.top_overlay() != Some(Overlay::HammerDraft) {
            self.state_stack.push_overlay(Overlay::HammerDraft);
        }
    }

    pub fn pick_hammer(&mut self, idx: usize) -> bool {
        if idx >= self.hammer_options.len() {
            return false;
        }
        let chosen = self.hammer_options.remove(idx);
        if !self.hammers.contains(&chosen) {
            self.hammers.push(chosen);
            if chosen == WeaponHammerId::PhantomStep {
                self.player.max_dash_charges = self.player.max_dash_charges.saturating_add(1).min(3);
                self.player.dash_charges = self.player.max_dash_charges;
            }
        }
        self.hammer_options.clear();
        self.hammer_pending = false;
        if self.state_stack.top_overlay() == Some(Overlay::HammerDraft) {
            self.state_stack.pop_overlay();
        }
        self.save_dirty_run = true;
        true
    }

    pub fn close_hammer_draft(&mut self) {
        self.hammer_options.clear();
        self.hammer_pending = false;
        if self.state_stack.top_overlay() == Some(Overlay::HammerDraft) {
            self.state_stack.pop_overlay();
        }
    }

    pub fn open_pom_upgrade(&mut self) {
        let mut ids: Vec<String> = self.boons.owned.iter().map(|b| b.id.clone()).collect();
        ids.shuffle(&mut self.rng.boon);
        ids.truncate(3);
        if ids.is_empty() {
            return;
        }
        self.pom_options = ids;
        self.pom_pending = true;
        if self.state_stack.top_overlay() != Some(Overlay::PomUpgrade) {
            self.state_stack.push_overlay(Overlay::PomUpgrade);
        }
    }

    pub fn pick_pom_upgrade(&mut self, idx: usize) -> bool {
        if idx >= self.pom_options.len() {
            return false;
        }
        let id = self.pom_options.remove(idx);
        self.boons.upgrade_level(&id);
        self.pom_options.clear();
        self.pom_pending = false;
        if self.state_stack.top_overlay() == Some(Overlay::PomUpgrade) {
            self.state_stack.pop_overlay();
        }
        self.save_dirty_run = true;
        true
    }

    pub fn close_pom_upgrade(&mut self) {
        self.pom_options.clear();
        self.pom_pending = false;
        if self.state_stack.top_overlay() == Some(Overlay::PomUpgrade) {
            self.state_stack.pop_overlay();
        }
    }

    pub fn open_arcana_board(&mut self) {
        self.arcana_open = true;
        if self.state_stack.top_overlay() != Some(Overlay::ArcanaBoard) {
            self.state_stack.push_overlay(Overlay::ArcanaBoard);
        }
    }

    pub fn close_arcana_board(&mut self) {
        self.arcana_open = false;
        if self.state_stack.top_overlay() == Some(Overlay::ArcanaBoard) {
            self.state_stack.pop_overlay();
        }
    }

    pub fn open_weapon_rack(&mut self) {
        self.weapon_rack_open = true;
        if self.state_stack.top_overlay() != Some(Overlay::WeaponRack) {
            self.state_stack.push_overlay(Overlay::WeaponRack);
        }
    }

    pub fn close_weapon_rack(&mut self) {
        self.weapon_rack_open = false;
        if self.state_stack.top_overlay() == Some(Overlay::WeaponRack) {
            self.state_stack.pop_overlay();
        }
    }

    pub fn toggle_hub_overview(&mut self) {
        if self.hub_overview_open {
            self.hub_overview_open = false;
            if self.state_stack.top_overlay() == Some(Overlay::HubOverview) {
                self.state_stack.pop_overlay();
            }
        } else {
            self.hub_overview_open = true;
            if self.state_stack.top_overlay() != Some(Overlay::HubOverview) {
                self.state_stack.push_overlay(Overlay::HubOverview);
            }
        }
    }

    pub fn open_hex_tree(&mut self) {
        self.hex_tree_open = true;
        if self.state_stack.top_overlay() != Some(Overlay::HexTree) {
            self.state_stack.push_overlay(Overlay::HexTree);
        }
    }

    pub fn close_hex_tree(&mut self) {
        self.hex_tree_open = false;
        if self.state_stack.top_overlay() == Some(Overlay::HexTree) {
            self.state_stack.pop_overlay();
        }
    }

    pub fn unlock_hex_node(&mut self, id: &str) -> bool {
        let ok = self.hex_tree.unlock(id, &self.hex_catalog);
        if ok && !matches!(self.state_stack.flow, RunFlow::Hub | RunFlow::MainMenu | RunFlow::Settlement) {
            self.save_dirty_run = true;
        }
        ok
    }

    pub fn set_weapon_aspect(&mut self, aspect: WeaponAspectId) {
        self.weapon_aspect = aspect;
        self.facts.flags.retain(|f| !f.starts_with("equipped_weapon:"));
        self.facts.set_flag(aspect.fact_flag());
        self.save_dirty_meta = true;
    }

    pub fn apply_arcana_bonuses_to_fresh_run(&mut self) {
        let mut max_hp = 100.0;
        let mut rerolls = 3;
        let mut coins = 35;
        let mut max_dd: u8 = 1;
        if self.arcana_board.is_equipped("arcana_vitality") {
            max_hp += 35.0;
            max_dd = 2;
        }
        if self.arcana_board.is_equipped("arcana_dice") {
            rerolls += 2;
        }
        if self.arcana_board.is_equipped("arcana_wealth") {
            coins += 45;
        }
        self.player.max_hp = max_hp;
        self.player.hp = max_hp;
        self.player.max_death_defiances = max_dd;
        self.rerolls_left = rerolls;
        self.coins = coins;
    }

    pub fn start_run_on_route(&mut self, route: RouteId) {
        self.selected_route = route;
        self.start_new_run();
    }

    pub fn start_new_run(&mut self) {
        self.director.enter_biome(self.selected_route.starting_biome());
        self.facts.inc_counter("runs_count", 1);
        self.sync_incense_fact();
        self.player = Player::default();
        self.enemies.clear();
        self.projectiles.clear();
        self.player_projectiles.clear();
        self.hazard_zones.clear();
        self.pending_spawns.clear();
        self.pending_waves.clear();
        self.cast_zones.clear();
        self.ink_puddles.clear();
        self.fire_patches.clear();
        self.hitstop_frames = 0;
        self.kills = 0;
        self.settlement_victory = false;
        self.settlement_reason.clear();
        self.boons = BoonLoadout::new(4);
        self.draft_options.clear();
        self.draft_pending = false;
        self.draft_filter_god = None;
        self.hammers.clear();
        self.hammer_options.clear();
        self.hammer_pending = false;
        self.pom_options.clear();
        self.pom_pending = false;
        self.damage_logs.clear();
        self.active_dialogue = None;
        self.arcana_open = false;
        self.weapon_rack_open = false;
        self.hub_overview_open = false;
        self.hex_tree = HexTreeState::default();
        self.hex_tree_open = false;
        self.apply_arcana_bonuses_to_fresh_run();
        // 正式开局赋予「逆天改命」（对标哈迪斯死里逃生，默认 1 次，镶嵌阳寿命格符为 2 次）
        self.player.death_defiances = self.player.max_death_defiances;
        self.current_room = self.director.pick_template(RoomKind::Combat, &mut self.rng);
        self.setup_current_room();
        self.save_dirty_meta = true;
        self.save_dirty_run = true;
    }

    pub fn return_to_hub(&mut self) {
        self.state_stack = GameStateStack::new(RunFlow::Hub);
        self.draft_pending = false;
        self.draft_options.clear();
        self.hammer_pending = false;
        self.hammer_options.clear();
        self.pom_pending = false;
        self.pom_options.clear();
        self.active_dialogue = None;
        self.arcana_open = false;
        self.weapon_rack_open = false;
        self.hub_overview_open = false;
        self.hex_tree_open = false;
        self.setup_hub_courtyard();
        self.save_dirty_meta = true;
    }

    pub fn reset(&mut self) {
        self.start_new_run();
    }

    pub fn sync_incense_fact(&mut self) {
        if self.meta_settings.incense_mode_enabled {
            self.facts.flags.remove("god_mode_off");
        } else {
            self.facts.set_flag("god_mode_off");
        }
    }

    pub fn set_incense_mode(&mut self, enabled: bool) {
        self.meta_settings.incense_mode_enabled = enabled;
        self.sync_incense_fact();
        self.save_dirty_meta = true;
    }

    pub fn toggle_arcana_card(&mut self, card_id: &str) -> bool {
        let ok = self.arcana_board.toggle(card_id, &self.arcana_catalog);
        if ok {
            self.save_dirty_meta = true;
        }
        ok
    }

    pub fn open_npc_dialogue(&mut self, npc_id: &str) -> bool {
        self.sync_incense_fact();
        if let Some(entry) = pick_next(npc_id, &self.facts, &self.dialogues, &mut self.rng).cloned() {
            mark_seen(&mut self.facts, &entry);
            self.active_dialogue = Some((entry, 0));
            if self.state_stack.top_overlay() != Some(Overlay::Dialogue) {
                self.state_stack.push_overlay(Overlay::Dialogue);
            }
            self.save_dirty_meta = true;
            true
        } else {
            false
        }
    }

    pub fn advance_dialogue(&mut self) {
        let Some((entry, line_idx)) = self.active_dialogue.take() else {
            return;
        };
        if line_idx + 1 < entry.lines.len() {
            self.active_dialogue = Some((entry, line_idx + 1));
        } else if self.state_stack.top_overlay() == Some(Overlay::Dialogue) {
            self.state_stack.pop_overlay();
        }
    }

    pub fn to_meta_save(&self) -> MetaSave {
        MetaSave {
            schema_version: SAVE_SCHEMA_VERSION,
            facts: self.facts.clone(),
            arcana: self.arcana_board.clone(),
            settings: self.meta_settings.clone(),
        }
    }

    pub fn apply_meta_save(&mut self, save: MetaSave) {
        self.facts = save.facts;
        self.arcana_board = save.arcana;
        self.meta_settings = save.settings;
        self.sync_incense_fact();
    }

    /// 消耗跨局功德永久扩充命格符盘神识上限（最高 16）
    pub fn expand_arcana_capacity(&mut self) -> bool {
        if self.arcana_board.capacity >= MetaSettings::ARCANA_MAX_CAPACITY
            || self.meta_settings.merit < MetaSettings::ARCANA_EXPAND_COST
        {
            return false;
        }
        self.meta_settings.merit -= MetaSettings::ARCANA_EXPAND_COST;
        self.arcana_board.capacity += 1;
        self.save_dirty_meta = true;
        true
    }

    pub fn to_run_save(&self) -> RunSave {
        RunSave {
            schema_version: SAVE_SCHEMA_VERSION,
            seed: self.rng.master_seed,
            route: self.selected_route,
            biome: self.director.biome,
            depth: self.director.depth,
            current_reward: self.director.current_reward,
            room_id: self.current_room.id.clone(),
            hp: self.player.hp,
            max_hp: self.player.max_hp,
            magick: Some(self.player.magick),
            hex_charge: self.player.hex_charge,
            death_defiances: self.player.death_defiances,
            max_death_defiances: self.player.max_death_defiances,
            coins: self.coins,
            kills: self.kills,
            rerolls_left: self.rerolls_left,
            weapon_aspect: self.weapon_aspect,
            hammers: self.hammers.clone(),
            hex_tree: self.hex_tree.clone(),
            boons: self.boons.owned.clone(),
        }
    }

    pub fn apply_run_save(&mut self, save: RunSave) {
        self.rng = SeededRngSet::from_seed(save.seed);
        self.selected_route = save.route;
        self.weapon_aspect = save.weapon_aspect;
        self.hammers = save.hammers;
        self.hex_tree = save.hex_tree;
        self.hex_tree_open = false;
        self.director.enter_biome(save.biome);
        self.director.depth = save.depth.clamp(1, self.director.total_rooms);
        self.director.current_reward = save.current_reward;
        self.boons.owned = save.boons;
        self.coins = save.coins;
        self.kills = save.kills;
        self.rerolls_left = save.rerolls_left;
        self.player = Player::default();
        self.player.max_hp = save.max_hp;
        self.player.hp = save.hp.clamp(1.0, save.max_hp);
        if let Some(m) = save.magick {
            self.player.magick = m.clamp(0.0, self.player.max_magick);
        }
        self.player.hex_charge = save.hex_charge.clamp(0.0, self.player.hex_max_charge);
        self.player.max_death_defiances = save.max_death_defiances.max(1);
        self.player.death_defiances = save.death_defiances.min(self.player.max_death_defiances);
        if self.has_hammer(WeaponHammerId::PhantomStep) {
            self.player.max_dash_charges = 3;
            self.player.dash_charges = 3;
        }
        let kind = if self.director.depth >= self.director.total_rooms {
            RoomKind::Boss
        } else {
            save.current_reward.room_kind()
        };
        self.current_room = self
            .director
            .find_template_by_id(&save.room_id)
            .unwrap_or_else(|| self.director.pick_template(kind, &mut self.rng));
        self.setup_current_room();
    }

    /// 根据当前生态区选择（轻兵, 重兵）杂兵池。
    /// Route A 沿用纸扎游卒/铜甲夜叉；Route B 各生态区用专属兵种，体现上行难度反差。
    fn minion_pool_for_biome(&self) -> (EnemyKind, EnemyKind) {
        match self.director.biome {
            BiomeId::GhostMarket => (EnemyKind::PaperGrunt, EnemyKind::BronzeYaksha),
            BiomeId::BloodRiver => (EnemyKind::PaperGrunt, EnemyKind::BronzeYaksha),
            BiomeId::WrongfulCity => (EnemyKind::PaperGrunt, EnemyKind::BronzeYaksha),
            BiomeId::SenluoPalace => (EnemyKind::PaperGrunt, EnemyKind::BronzeYaksha),
            // 每区主打兵种不同，重兵按主题递进：纸傀儡→雾鹤雏→堕仙兵→天兵
            BiomeId::PaperVillage => (EnemyKind::PaperEffigy, EnemyKind::PaperEffigy),
            BiomeId::ShuRoad => (EnemyKind::MistCraneMinion, EnemyKind::PaperEffigy),
            BiomeId::RuinedYaochi => (EnemyKind::PaperEffigy, EnemyKind::FallenSoldier),
            BiomeId::SouthGate => (EnemyKind::HeavenGuard, EnemyKind::FallenSoldier),
        }
    }

    fn setup_current_room(&mut self) -> Vec<CombatEvent> {
        self.enemies.clear();
        self.projectiles.clear();
        self.player_projectiles.clear();
        self.hazard_zones.clear();
        self.pending_spawns.clear();
        self.pending_waves.clear();
        self.current_wave = 1;
        self.total_waves = 1;
        self.cast_zones.clear();
        self.ink_puddles.clear();
        self.fire_patches.clear();
        self.doors.clear();
        self.doors_unlocked = false;
        self.room_reward_granted = false;
        self.pending_pickup = None;
        self.shop_offers.clear();
        self.npc_resolved = false;
        self.player.pos = self.current_room.player_spawn;
        self.player.vel = Vec2::ZERO;
        self.player.facing = Vec2::Y;
        self.player.dash_charges = self.player.max_dash_charges;
        self.player.dash_recharge_timer = 0.0;

        self.state_stack.overlays.clear();
        self.state_stack.flow = match self.current_room.kind {
            RoomKind::Combat | RoomKind::Elite => RunFlow::RoomCombat,
            RoomKind::Shop => RunFlow::RoomShop,
            RoomKind::Npc => RunFlow::RoomNpc,
            RoomKind::Boss => RunFlow::RoomBoss,
        };

        let depth = self.director.depth;
        match self.current_room.kind {
            RoomKind::Combat => {
                let count = (3 + (depth / 2)).min(self.current_room.enemy_spawns.len() as u32);
                let (light, heavy) = self.minion_pool_for_biome();
                let scale = 1.0 + depth as f32 * 0.08;
                for i in 0..count as usize {
                    let pos = self.current_room.enemy_spawns[i];
                    let is_heavy = i == count as usize - 1 || (depth >= 4 && i % 2 == 1);
                    let kind = if is_heavy { heavy } else { light };
                    self.spawn_enemy(kind, pos, scale);
                }
                // 哈迪斯多波次体验：第 2 室起增加第 2 波增援（带 0.85s 地面召唤预警圈）
                if depth >= 2 && self.current_room.enemy_spawns.len() >= 2 {
                    let mut wave2 = Vec::new();
                    let w2_count = (2 + (depth / 3)).min(self.current_room.enemy_spawns.len() as u32) as usize;
                    for i in 0..w2_count {
                        let pos = self.current_room.enemy_spawns[self.current_room.enemy_spawns.len() - 1 - i];
                        let kind = if i == 0 { heavy } else { light };
                        wave2.push((kind, pos, scale * 1.06));
                    }
                    self.pending_waves.push(wave2);
                    self.total_waves = 2;
                }
            }
            RoomKind::Elite => {
                let spawns = self.current_room.enemy_spawns.clone();
                let (light, heavy) = self.minion_pool_for_biome();
                for (i, pos) in spawns.iter().copied().enumerate() {
                    if i == 0 {
                        self.spawn_enemy(heavy, pos, 1.55);
                    } else {
                        self.spawn_enemy(light, pos, 1.25);
                    }
                }
                if spawns.len() >= 2 {
                    self.pending_waves.push(vec![
                        (heavy, spawns[0], 1.45),
                        (light, spawns[1], 1.25),
                    ]);
                    self.total_waves = 2;
                }
            }
            RoomKind::Shop => {
                self.shop_offers = vec![
                    ShopOffer {
                        id: "blind_boon",
                        name: "香火神敕盲盒",
                        desc: "随机请来一道本路线神敕（嵌套三选一）",
                        cost: 45,
                        sold: false,
                    },
                    ShopOffer {
                        id: "heal_tea",
                        name: "还魂药茶",
                        desc: "恢复 45 点气血",
                        cost: 30,
                        sold: false,
                    },
                    ShopOffer {
                        id: "hex_incense",
                        name: "紫金卦香",
                        desc: "立即填满「镇山大印」卦象槽",
                        cost: 25,
                        sold: false,
                    },
                    ShopOffer {
                        id: "death_defiance",
                        name: "续命阴符",
                        desc: "补充 1 次「逆天改命」（满额时改为最大气血 +20）",
                        cost: 65,
                        sold: false,
                    },
                ];
                self.doors_unlocked = true;
                self.room_reward_granted = true;
                self.doors = self.director.generate_doors(&mut self.rng);
            }
            RoomKind::Npc => {
                self.doors_unlocked = true;
                self.doors = self.director.generate_doors(&mut self.rng);
            }
            RoomKind::Boss => match self.director.biome {
                BiomeId::GhostMarket => {
                    let p_black = self.current_room.enemy_spawns[0];
                    let p_white = self.current_room.enemy_spawns[1];
                    self.spawn_enemy(EnemyKind::BlackGuard, p_black, 1.0);
                    self.spawn_enemy(EnemyKind::WhiteGuard, p_white, 1.0);
                }
                BiomeId::BloodRiver => {
                    let p_boss = self.current_room.enemy_spawns[0];
                    self.spawn_enemy(EnemyKind::RiverGod, p_boss, 1.0);
                }
                BiomeId::WrongfulCity => {
                    let p_boss = self.current_room.enemy_spawns[0];
                    self.spawn_enemy(EnemyKind::ZhongKuiBoss, p_boss, 1.0);
                }
                BiomeId::SenluoPalace => {
                    let p_boss = self.current_room.enemy_spawns[0];
                    self.spawn_enemy(EnemyKind::YanluoBoss, p_boss, 1.0);
                }
                BiomeId::PaperVillage => {
                    let p_boss = self.current_room.enemy_spawns[0];
                    self.spawn_enemy(EnemyKind::PaperBrideBoss, p_boss, 1.0);
                }
                BiomeId::ShuRoad => {
                    let p_boss = self.current_room.enemy_spawns[0];
                    self.spawn_enemy(EnemyKind::MistCraneBoss, p_boss, 1.0);
                }
                BiomeId::RuinedYaochi => {
                    let p_boss = self.current_room.enemy_spawns[0];
                    self.spawn_enemy(EnemyKind::FallenImmortalBoss, p_boss, 1.0);
                }
                BiomeId::SouthGate => {
                    let p_boss = self.current_room.enemy_spawns[0];
                    self.spawn_enemy(EnemyKind::HeavenMarshalBoss, p_boss, 1.0);
                }
            },
        }

        vec![CombatEvent::RoomEntered {
            depth: self.director.depth,
            total: self.director.total_rooms,
            name: self.current_room.name.clone(),
        }]
    }

    fn spawn_enemy(&mut self, kind: EnemyKind, pos: Vec2, scale: f32) {
        let id = self.alloc_id();
        let oath = if self.meta_settings.oath_hard_armor { 1.3 } else { 1.0 };
        let (radius, hp, armor) = match kind {
            EnemyKind::TrainingDummy => (22.0, 99_999.0, None),
            EnemyKind::PaperGrunt => (17.0, 52.0 * scale * oath, None),
            EnemyKind::BronzeYaksha => (23.0, 92.0 * scale * oath, Some(Armor::new(62.0 * scale * oath))),
            // Route B 特色杂兵：整体比 A 线更硬，体现上行高难度
            EnemyKind::PaperEffigy => (16.0, 62.0 * scale * oath, None),
            EnemyKind::MistCraneMinion => (19.0, 74.0 * scale * oath, None),
            EnemyKind::FallenSoldier => (24.0, 118.0 * scale * oath, Some(Armor::new(78.0 * scale * oath))),
            EnemyKind::HeavenGuard => (25.0, 140.0 * scale * oath, Some(Armor::new(96.0 * scale * oath))),
            EnemyKind::BlackGuard => (28.0, 290.0 * oath, Some(Armor::new(140.0 * oath))),
            EnemyKind::WhiteGuard => (24.0, 250.0 * oath, Some(Armor::new(105.0 * oath))),
            EnemyKind::RiverGod => (34.0, 420.0 * oath, Some(Armor::new(190.0 * oath))),
            EnemyKind::ZhongKuiBoss => (34.0, 520.0 * oath, Some(Armor::new(230.0 * oath))),
            EnemyKind::YanluoBoss => (38.0, 680.0 * oath, Some(Armor::new(300.0 * oath))),
            EnemyKind::PaperBrideBoss => (28.0, 360.0 * oath, Some(Armor::new(160.0 * oath))),
            EnemyKind::MistCraneBoss => (30.0, 460.0 * oath, Some(Armor::new(195.0 * oath))),
            EnemyKind::FallenImmortalBoss => (32.0, 560.0 * oath, Some(Armor::new(240.0 * oath))),
            EnemyKind::HeavenMarshalBoss => (40.0, 740.0 * oath, Some(Armor::new(320.0 * oath))),
        };
        self.enemies.push(Enemy {
            id,
            kind,
            pos,
            vel: Vec2::ZERO,
            facing: -Vec2::Y,
            radius,
            hp,
            max_hp: hp,
            armor,
            ai_state: EnemyAiState::Chase,
            state_timer: 0.0,
            max_windup: 0.5,
            pattern_step: 0,
            flash_timer: 0.0,
            attack_hit_player: false,
            slow_timer: 0.0,
            snare_timer: 0.0,
            ink_mark_timer: 0.0,
            karma_fire_stacks: 0,
            karma_fire_tick: 0.0,
            shock_timer: 0.0,
            sprint_proc_cd: 0.0,
            ranged_shot_done: false,
            vulnerable_timer: 0.0,
            phase2: false,
            stagger_resist_timer: 0.0,
            recent_staggers: 0,
            hit_wall_slam_cd: 0.0,
        });
    }

    pub fn buy_shop_offer(&mut self, idx: usize) -> bool {
        if idx >= self.shop_offers.len() {
            return false;
        }
        let offer = &self.shop_offers[idx];
        if offer.sold || self.coins < offer.cost {
            return false;
        }
        let id = offer.id;
        let cost = offer.cost;
        if id == "blind_boon" {
            // 先尝试打开本路线三选一；若池子已空则不扣费
            self.open_boon_draft_for_route();
            if !self.draft_pending {
                return false;
            }
            self.coins -= cost;
            self.shop_offers[idx].sold = true;
            return true;
        }
        self.coins -= cost;
        self.shop_offers[idx].sold = true;
        match id {
            "heal_tea" => {
                self.player.hp = (self.player.hp + 45.0).min(self.player.max_hp);
            }
            "hex_incense" => {
                self.player.hex_charge = self.player.hex_max_charge;
            }
            "death_defiance" => {
                if self.player.death_defiances < self.player.max_death_defiances {
                    self.player.death_defiances += 1;
                } else {
                    self.player.max_hp += 20.0;
                    self.player.hp = (self.player.hp + 20.0).min(self.player.max_hp);
                }
            }
            _ => {}
        }
        true
    }

    pub fn resolve_npc_choice(&mut self, take_boon: bool) {
        if self.npc_resolved {
            return;
        }
        self.npc_resolved = true;
        if take_boon {
            self.open_boon_draft_for_route();
        } else {
            self.player.hp = self.player.max_hp;
            self.coins += 40;
        }
    }

    pub fn enter_door(&mut self, door_idx: usize) -> Vec<CombatEvent> {
        if !self.doors_unlocked || door_idx >= self.doors.len() {
            return Vec::new();
        }
        let door = self.doors[door_idx].clone();
        if door.reward == DoorReward::NextBiome {
            if let Some(next_biome) = self.director.biome.next() {
                self.director.enter_biome(next_biome);
                self.current_room = self.director.pick_template(RoomKind::Combat, &mut self.rng);
            } else {
                self.finish_run(true);
                return Vec::new();
            }
        } else {
            self.current_room = self
                .director
                .advance_to(door.reward, door.next_kind, &mut self.rng);
        }
        self.setup_current_room()
    }

    pub fn jump_to_biome(&mut self, biome: BiomeId, kind: RoomKind) -> Vec<CombatEvent> {
        self.director.enter_biome(biome);
        if kind == RoomKind::Boss {
            self.director.depth = self.director.total_rooms;
        }
        self.current_room = self.director.pick_template(kind, &mut self.rng);
        self.setup_current_room()
    }

    pub fn reroll_doors(&mut self) {
        if self.doors_unlocked && self.rerolls_left > 0 && self.director.depth + 1 < self.director.total_rooms {
            self.rerolls_left -= 1;
            self.doors = self.director.generate_doors(&mut self.rng);
        }
    }

    pub fn jump_to_room_kind(&mut self, kind: RoomKind) -> Vec<CombatEvent> {
        if kind == RoomKind::Boss {
            self.director.depth = self.director.total_rooms;
        }
        self.current_room = self.director.pick_template(kind, &mut self.rng);
        self.setup_current_room()
    }

    /// 返回当前路线允许出现的神敕子集（A 线：雷/火 + duo；B 线：龙/木/土/月 + duo）
    fn route_boon_pool(&self) -> Vec<BoonDef> {
        let route = self.director.biome.route();
        self.catalog
            .iter()
            .filter(|b| match route {
                RouteId::Underworld => matches!(b.god.as_str(), "thunder" | "stove" | "duo"),
                RouteId::HeavenGate => {
                    matches!(b.god.as_str(), "dragon" | "wood" | "earth" | "moon" | "duo")
                }
            })
            .cloned()
            .collect()
    }

    pub fn open_boon_draft_for_route(&mut self) {
        self.draft_filter_god = Some("__route__".into());
        let pool = self.route_boon_pool();
        self.draft_options = generate_draft(&pool, &self.boons, &mut self.rng, 3);
        self.draft_pending = !self.draft_options.is_empty();
        if self.draft_pending {
            self.state_stack.push_overlay(Overlay::BoonDraft);
        }
    }

    pub fn open_boon_draft(&mut self, god_filter: Option<&str>) {
        if god_filter == Some("__route__") {
            self.open_boon_draft_for_route();
            return;
        }
        self.draft_filter_god = god_filter.map(|s| s.to_string());
        let pool: Vec<BoonDef> = if let Some(god) = god_filter {
            self.catalog
                .iter()
                .filter(|b| b.god == god || b.god == "duo")
                .cloned()
                .collect()
        } else {
            self.catalog.clone()
        };
        let opts = generate_draft(&pool, &self.boons, &mut self.rng, 3);
        let final_opts = if opts.is_empty() && god_filter.is_some() {
            // 同神池耗尽时回退到本路线神池，避免破坏 A/B 线神明隔离
            let route_pool = self.route_boon_pool();
            generate_draft(&route_pool, &self.boons, &mut self.rng, 3)
        } else {
            opts
        };
        self.draft_options = final_opts;
        self.draft_pending = !self.draft_options.is_empty();
        if self.draft_pending {
            self.state_stack.push_overlay(Overlay::BoonDraft);
        }
    }

    pub fn reroll_draft(&mut self) {
        if !self.draft_pending || self.state_stack.top_overlay() != Some(Overlay::BoonDraft) {
            return;
        }
        if self.rerolls_left > 0 {
            self.rerolls_left -= 1;
            let filter = self.draft_filter_god.clone();
            self.state_stack.pop_overlay();
            self.open_boon_draft(filter.as_deref());
        }
    }

    fn record_boon_facts(&mut self, boon: &BoonDef) {
        if boon.id == "duo_thunder_fire_hall" {
            self.facts.set_flag("has_duo_thunder_fire");
        }
        if boon.id == "duo_earth_fire_magma" {
            self.facts.set_flag("has_duo_earth_fire");
        }
        if boon.id == "duo_earth_water_mud" {
            self.facts.set_flag("has_duo_earth_water");
        }
        if boon.god == "earth" {
            self.facts.set_flag("has_earth_boon");
        }
    }

    pub fn pick_draft(&mut self, index: usize) -> bool {
        if index >= self.draft_options.len() {
            return false;
        }
        let chosen = self.draft_options.remove(index);
        self.record_boon_facts(&chosen.boon);
        self.boons.equip(&chosen.boon, chosen.rarity);
        self.draft_options.clear();
        self.draft_pending = false;
        if self.state_stack.top_overlay() == Some(Overlay::BoonDraft) {
            self.state_stack.pop_overlay();
        }
        true
    }

    pub fn close_draft(&mut self) {
        self.draft_pending = false;
        self.draft_options.clear();
        if self.state_stack.top_overlay() == Some(Overlay::BoonDraft) {
            self.state_stack.pop_overlay();
        }
    }

    pub fn grant_boon_by_id(&mut self, id: &str, rarity: BoonRarity) -> bool {
        if let Some(def) = self.catalog.iter().find(|b| b.id == id).cloned() {
            self.record_boon_facts(&def);
            self.boons.equip(&def, rarity);
            true
        } else {
            false
        }
    }

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_enemy_id;
        self.next_enemy_id += 1;
        id
    }

    fn spend_magick(&mut self, amount: f32) {
        if self.infinite_magick {
            self.player.magick = self.player.max_magick;
        } else {
            self.player.magick = (self.player.magick - amount).max(0.0);
        }
        let rate = 1.45 * self.hex_tree.charge_multiplier();
        self.player.hex_charge =
            (self.player.hex_charge + amount * rate).min(self.player.hex_max_charge);
    }

    fn restore_magick(&mut self, amount: f32) {
        self.player.magick = (self.player.magick + amount).min(self.player.max_magick);
    }

    /// 神敕效果是否在**运行时仍然激活**：已拥有，且（若有前置）按「神敕自身不计入」的口径
    /// 仍满足前置条件。三选一时前置只校验一次，而核心槽允许跨神明替换，元素计数可能回落，
    /// 所以 `Infusion` 类效果必须逐次复核，不能只看 `has_boon`。
    fn boon_effect_active(&self, id: &str) -> bool {
        if !self.boons.has_boon(id) {
            return false;
        }
        match self
            .catalog
            .iter()
            .find(|b| b.id == id)
            .and_then(|b| b.prereq.as_ref())
        {
            Some(prereq) => self.boons.meets_prereq_excluding(prereq, id),
            None => true,
        }
    }

    pub fn compute_damage(
        &mut self,
        source_kind: SourceKind,
        base: f32,
        trigger_depth: u8,
        target_armored: bool,
        target_in_fire_cast: bool,
    ) -> f32 {
        self.compute_damage_with_flags(
            source_kind,
            base,
            trigger_depth,
            TargetDamageFlags {
                armored: target_armored,
                in_fire_cast: target_in_fire_cast,
                ..Default::default()
            },
        )
    }

    pub fn compute_damage_for_enemy(
        &mut self,
        enemy_id: u32,
        source_kind: SourceKind,
        base: f32,
        trigger_depth: u8,
        in_fire_override: Option<bool>,
    ) -> f32 {
        self.compute_damage_for_enemy_ext(
            enemy_id,
            source_kind,
            base,
            trigger_depth,
            in_fire_override,
            false,
            false,
        )
        .0
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compute_damage_for_enemy_ext(
        &mut self,
        enemy_id: u32,
        source_kind: SourceKind,
        base: f32,
        trigger_depth: u8,
        in_fire_override: Option<bool>,
        backstab: bool,
        is_dash_strike: bool,
    ) -> (f32, bool) {
        let flags = if let Some(e) = self.enemies.iter().find(|e| e.id == enemy_id) {
            let in_fire = in_fire_override.unwrap_or_else(|| self.is_in_fire_cast(e.pos, e.radius));
            TargetDamageFlags {
                armored: e.armor.as_ref().is_some_and(|a| a.is_active()),
                in_fire_cast: in_fire,
                vulnerable: e.vulnerable_timer > 0.0,
                slowed: e.slow_timer > 0.0 || e.snare_timer > 0.0,
                burning: e.karma_fire_stacks > 0,
                backstab,
                is_dash_strike,
            }
        } else {
            TargetDamageFlags {
                in_fire_cast: in_fire_override.unwrap_or(false),
                backstab,
                is_dash_strike,
                ..Default::default()
            }
        };
        let total = self.compute_damage_with_flags(source_kind, base, trigger_depth, flags);
        let crit = self.damage_logs.back().is_some_and(|l| l.is_crit);
        (total, crit)
    }

    pub fn compute_damage_with_flags(
        &mut self,
        source_kind: SourceKind,
        base: f32,
        trigger_depth: u8,
        target: TargetDamageFlags,
    ) -> f32 {
        let mut ctx = DamageContext::new(source_kind, base, trigger_depth);
        ctx.target_armored = target.armored;
        ctx.target_in_cast = target.in_fire_cast;

        // 金系共鸣：前置为金属 ≥ 3，核心槽换神后若金属回落则自动失效
        if self.boon_effect_active("thunder_infusion") {
            ctx.min_damage = 30.0;
        }

        let mut mods = Vec::new();
        if target.is_dash_strike && self.has_hammer(WeaponHammerId::SwiftDashStrike) {
            mods.push(DamageModifier::additive_pct("hammer_swift_dash_strike", 0.65));
        }
        if matches!(source_kind, SourceKind::Proc) {
            if let Some(p) = self.boons.power_of("thunder_arc_amp") {
                mods.push(DamageModifier::additive_pct("thunder_arc_amp", 0.45 * p));
            }
        }
        if matches!(source_kind, SourceKind::Omega) {
            if let Some(p) = self.boons.power_of("stove_omega_blast") {
                mods.push(DamageModifier::additive_pct("stove_omega_blast", 0.45 * p));
            }
            if target.armored && self.has_hammer(WeaponHammerId::RapidOmega) {
                mods.push(DamageModifier::additive_pct("hammer_rapid_omega", 0.55));
            }
        }
        if matches!(source_kind, SourceKind::Primary) {
            if let Some(p) = self.boons.power_of("dragon_attack") {
                mods.push(DamageModifier::additive_pct("dragon_attack", 0.25 * p));
            }
        }
        if matches!(source_kind, SourceKind::Cast | SourceKind::Proc) {
            if let Some(p) = self.boons.power_of("wood_bloom") {
                mods.push(DamageModifier::additive_pct("wood_bloom", 0.30 * p));
            }
        }
        if matches!(source_kind, SourceKind::Omega | SourceKind::Hex)
            && self.arcana_board.is_equipped("arcana_seal")
        {
            mods.push(DamageModifier::additive_pct("arcana_seal", 0.25));
        }
        if matches!(source_kind, SourceKind::Special) {
            if let Some(p) = self.boons.power_of("earth_special") {
                mods.push(DamageModifier::additive_pct("earth_special", 0.40 * p));
            }
        }
        if matches!(source_kind, SourceKind::Omega | SourceKind::Hex) {
            if let Some(p) = self.boons.power_of("earth_tremor") {
                mods.push(DamageModifier::additive_pct("earth_tremor", 0.35 * p));
            }
        }
        // 地火熔岩（M-08 修正）：仅特技与镇山大印对业火灼烧目标生效，完整进入管线与 Trace
        if matches!(source_kind, SourceKind::Special | SourceKind::Hex)
            && target.burning
            && self.boons.has_boon("duo_earth_fire_magma")
        {
            mods.push(DamageModifier::additive_pct("duo_earth_fire_magma_add", 0.45));
            mods.push(DamageModifier::mult("duo_earth_fire_magma_mult", 1.25));
        }
        // 四象太阴圆满：前置为金 / 火 / 水 / 木 各 ≥ 1，同样逐次复核
        if self.boon_effect_active("infusion_five_elements") {
            mods.push(DamageModifier::mult("infusion_five_elements", 1.35));
        }
        if target.slowed {
            if let Some(p) = self.boons.power_of("dragon_wall_slam") {
                mods.push(DamageModifier::mult("dragon_wall_slam", 1.0 + 0.22 * p));
            }
            if self.boons.has_boon("duo_earth_water_mud") {
                mods.push(DamageModifier::mult("duo_earth_water_mud", 1.30));
            }
        }
        if target.armored {
            if let Some(p) = self.boons.power_of("thunder_crack_armor") {
                mods.push(DamageModifier::additive_pct("thunder_crack_armor", 0.35 * p));
            }
            if matches!(source_kind, SourceKind::Special) {
                if let Some(p) = self.boons.power_of("thunder_special") {
                    mods.push(DamageModifier::mult("thunder_special_crack", 1.0 + 0.50 * p));
                }
                if let Some(p) = self.boons.power_of("earth_special") {
                    mods.push(DamageModifier::mult("earth_special_crack", 1.0 + 0.40 * p));
                }
            }
            if matches!(source_kind, SourceKind::Hex) && self.hex_tree.seal_armor_mult() > 1.0 {
                mods.push(DamageModifier::mult("hex_armor_shred", self.hex_tree.seal_armor_mult()));
            }
        }
        if target.in_fire_cast {
            let shred = self
                .boons
                .power_of("stove_cast")
                .map_or(1.25, |p| 1.0 + 0.25 * p);
            mods.push(DamageModifier::final_mult("stove_cast_shred", shred));
        }
        if target.vulnerable {
            mods.push(DamageModifier::final_mult("vulnerable", 1.30));
        }
        // 哈迪斯标志性「背刺」增伤：基础 +50%，持有「背刺绝杀」神锤跃升至 +115%
        if target.backstab {
            let mult = if self.has_hammer(WeaponHammerId::RuthlessBackstab) {
                2.15
            } else {
                1.50
            };
            mods.push(DamageModifier::final_mult("backstab", mult));
        }
        if let Some(p) = self.boons.power_of("moon_crit") {
            let chance = (0.25 * p).min(0.70);
            if self.rng.crit.gen::<f32>() < chance {
                ctx.is_crit = true;
                mods.push(DamageModifier::final_mult("moon_crit", 1.70));
            }
        }

        let total = resolve_damage(&mut ctx, &mods);

        if self.damage_logs.len() >= 32 {
            self.damage_logs.pop_front();
        }
        self.damage_logs.push_back(DamageLogEntry {
            source: source_kind,
            total,
            is_crit: ctx.is_crit,
            steps: ctx.trace,
        });

        total
    }

    pub fn tick(&mut self, input: FrameInput) -> Vec<CombatEvent> {
        let mut events = Vec::new();

        if self.state_stack.flow == RunFlow::Settlement || self.state_stack.is_combat_paused() {
            return events;
        }

        let in_hub = self.state_stack.flow == RunFlow::Hub;
        if in_hub {
            self.hub_clock += FIXED_DT;
            while let Some((t, _)) = self.dummy_damage_history.front() {
                if self.hub_clock - *t > 3.0 {
                    self.dummy_damage_history.pop_front();
                } else {
                    break;
                }
            }
            let sum: f32 = self.dummy_damage_history.iter().map(|(_, d)| *d).sum();
            self.dummy_dps = sum / 3.0;
        }

        let can_start_charge = self.player.action.is_none()
            && self.player.magick >= Self::OMEGA_MAGICK_COST;
        let can_charge_cast = self.player.action.is_none()
            && self.player.cast_cooldown <= 0.0
            && self.player.magick >= Self::OMEGA_CAST_MAGICK_COST;

        if input.attack_pressed && !(can_start_charge && input.attack_held) {
            self.player
                .input_buffer
                .push(ActionInput::Attack, InputBuffer::DEFAULT_FRAMES);
        }
        if input.special_pressed && !(can_start_charge && input.special_held) {
            self.player
                .input_buffer
                .push(ActionInput::Special, InputBuffer::DEFAULT_FRAMES);
        }
        if input.cast_pressed && !(can_charge_cast && input.cast_held) {
            self.player
                .input_buffer
                .push(ActionInput::Cast, InputBuffer::DEFAULT_FRAMES);
        }
        if input.dash_pressed {
            self.player
                .input_buffer
                .push(ActionInput::Dash, InputBuffer::DEFAULT_FRAMES);
        }
        if input.hex_pressed {
            self.player
                .input_buffer
                .push(ActionInput::Hex, InputBuffer::DEFAULT_FRAMES);
        }

        if self.hitstop_frames > 0 {
            self.hitstop_frames -= 1;
            return events;
        }

        self.tick_player(input, &mut events);
        let world_dt = if self.player.charge_time >= 0.12 {
            FIXED_DT * 0.45
        } else {
            FIXED_DT
        };
        self.tick_ink_puddles();
        self.tick_fire_patches(&mut events);
        self.tick_cast_zones(&mut events);
        self.tick_player_projectiles(world_dt, &mut events);
        self.tick_pending_spawns(world_dt, &mut events);
        self.tick_hazard_zones(world_dt, &mut events);
        self.tick_enemies(world_dt, &mut events);
        self.tick_projectiles(world_dt, &mut events);
        self.resolve_enemy_separation();
        self.clamp_all_entities(&mut events);
        self.cleanup_dead_enemies(&mut events);

        if in_hub {
            // 茶肆庭院内练功木桩永生，回满并保持在演武坪
            if let Some(dummy) = self.enemies.iter_mut().find(|e| e.kind.is_dummy()) {
                dummy.hp = dummy.max_hp;
            }
            return events;
        }

        // 致命一击检测：优先触发「逆天改命」（哈迪斯死里逃生），耗尽才结算阵亡
        if self.player.hp <= 0.0 && !self.god_mode {
            if self.player.death_defiances > 0 {
                self.trigger_death_defiance(&mut events);
            } else {
                self.finish_run(false);
                return events;
            }
        }

        // 多波次增援调度：当前波次仅剩 <= 1 名敌人（或清空）时召唤下一波预警圈
        if !self.pending_waves.is_empty()
            && self.pending_spawns.is_empty()
            && self.enemies.len() <= 1
        {
            let next_wave = self.pending_waves.remove(0);
            self.current_wave = self.current_wave.saturating_add(1);
            events.push(CombatEvent::WaveIncoming {
                wave: self.current_wave,
                total_waves: self.total_waves,
            });
            for (kind, pos, scale) in next_wave {
                self.pending_spawns.push(PendingSpawn {
                    kind,
                    pos,
                    scale,
                    timer: 0.85,
                    max_timer: 0.85,
                });
            }
        }

        // 清房结算：需所有波次与召唤圈全部清空
        if self.enemies.is_empty()
            && self.pending_spawns.is_empty()
            && self.pending_waves.is_empty()
            && !self.room_reward_granted
        {
            self.room_reward_granted = true;
            self.hazard_zones.clear();
            self.projectiles.clear();
            if self.current_room.kind == RoomKind::Boss {
                match self.director.biome {
                    BiomeId::GhostMarket => self.facts.set_flag("cleared_biome_1"),
                    BiomeId::BloodRiver => self.facts.set_flag("cleared_biome_2"),
                    BiomeId::WrongfulCity => self.facts.set_flag("cleared_biome_3"),
                    BiomeId::SenluoPalace => self.facts.set_flag("cleared_biome_4"),
                    BiomeId::PaperVillage => self.facts.set_flag("cleared_heaven_1"),
                    BiomeId::ShuRoad => self.facts.set_flag("cleared_heaven_2"),
                    BiomeId::RuinedYaochi => self.facts.set_flag("cleared_heaven_3"),
                    BiomeId::SouthGate => {
                        self.facts.set_flag("cleared_heaven_4");
                        self.facts.set_flag("cleared_route_b");
                    }
                }
                if self.director.biome.next().is_some() {
                    self.hex_tree.star_points += 1;
                    self.save_dirty_meta = true;
                    self.save_dirty_run = true;
                    self.doors_unlocked = true;
                    self.doors = vec![ExitDoor {
                        index: 0,
                        pos: Vec2::new(0.0, 268.0),
                        reward: DoorReward::NextBiome,
                        next_kind: RoomKind::Combat,
                    }];
                    events.push(CombatEvent::RoomCleared {
                        room_name: self.current_room.name.clone(),
                        reward: DoorReward::NextBiome,
                    });
                    return events;
                } else {
                    self.finish_run(true);
                    return events;
                }
            }
            if matches!(self.current_room.kind, RoomKind::Combat | RoomKind::Elite) {
                if self.current_room.kind == RoomKind::Elite {
                    self.hex_tree.star_points += 1;
                }
                let reward = self.director.current_reward;
                events.push(CombatEvent::RoomCleared {
                    room_name: self.current_room.name.clone(),
                    reward,
                });
                if reward == DoorReward::NoReward {
                    // 生态区首房无隐藏奖励，直接解锁出口房门
                    self.doors_unlocked = true;
                    self.doors = self.director.generate_doors(&mut self.rng);
                } else {
                    // 哈迪斯经典节奏：清房后在场地中央掉落实体奖励，拾取后才开启出口门
                    let mut drop_pos = Vec2::ZERO;
                    for obs in &self.current_room.obstacles {
                        push_circle_out_of_aabb(&mut drop_pos, 32.0, obs);
                    }
                    self.pending_pickup = Some(RoomPickup {
                        pos: drop_pos,
                        reward,
                    });
                    events.push(CombatEvent::PickupSpawned {
                        pos: drop_pos,
                        reward,
                    });
                }
                self.save_dirty_run = true;
            }
        }

        events
    }

    fn trigger_death_defiance(&mut self, events: &mut Vec<CombatEvent>) {
        self.player.death_defiances = self.player.death_defiances.saturating_sub(1);
        self.player.hp = (self.player.max_hp * 0.5).max(1.0);
        self.player.invuln_timer = 1.8;
        self.player.flash_timer = 0.28;
        self.hitstop_frames = self.hitstop_frames.max(10);
        let center = self.player.pos;
        // 震退周围敌人并清除近身弹幕
        for e in &mut self.enemies {
            let delta = e.pos - center;
            let dist = delta.length();
            if dist <= 260.0 {
                let dir = if dist > 0.001 { delta / dist } else { Vec2::Y };
                e.vel += dir * 540.0;
                if !e.kind.is_boss() {
                    e.ai_state = EnemyAiState::Stagger;
                    e.state_timer = e.state_timer.max(0.8);
                }
            }
        }
        self.projectiles
            .retain(|p| p.pos.distance(center) > 260.0);
        events.push(CombatEvent::DeathDefiance {
            pos: center,
            remaining: self.player.death_defiances,
        });
    }

    fn tick_pending_spawns(&mut self, dt: f32, _events: &mut Vec<CombatEvent>) {
        let mut ready = Vec::new();
        let mut i = 0;
        while i < self.pending_spawns.len() {
            self.pending_spawns[i].timer -= dt;
            if self.pending_spawns[i].timer <= 0.0 {
                ready.push(self.pending_spawns.swap_remove(i));
            } else {
                i += 1;
            }
        }
        for sp in ready {
            self.spawn_enemy(sp.kind, sp.pos, sp.scale);
        }
    }

    fn tick_player_projectiles(&mut self, dt: f32, events: &mut Vec<CombatEvent>) {
        let mut hits: Vec<(u32, Vec2, f32)> = Vec::new();
        let mut i = 0;
        while i < self.player_projectiles.len() {
            let p = &mut self.player_projectiles[i];
            p.pos += p.vel * dt;
            p.life -= dt;
            let out = p.pos.x.abs() > ARENA_HALF_W || p.pos.y.abs() > ARENA_HALF_H;
            let hit_obs = self.current_room.obstacles.iter().any(|o| {
                (p.pos.x - o.center.x).abs() <= o.half_size.x + p.radius * 0.5
                    && (p.pos.y - o.center.y).abs() <= o.half_size.y + p.radius * 0.5
            });
            let dir = p.vel.normalize_or_zero();
            let damage = p.damage;
            for e in &self.enemies {
                if !p.hit_ids.contains(&e.id) && e.pos.distance(p.pos) <= p.radius + e.radius {
                    p.hit_ids.insert(e.id);
                    hits.push((e.id, dir, damage));
                }
            }
            if p.life <= 0.0 || out || hit_obs {
                self.player_projectiles.swap_remove(i);
            } else {
                i += 1;
            }
        }
        for (eid, dir, base) in hits {
            let (dmg, crit) = self.compute_damage_for_enemy_ext(
                eid,
                SourceKind::Proc,
                base,
                1,
                None,
                false,
                false,
            );
            self.deal_damage_to_enemy_ext(
                eid,
                dmg,
                dir * 160.0,
                false,
                false,
                crit,
                HitElement::Ink,
                1,
                events,
            );
        }
    }

    fn tick_hazard_zones(&mut self, dt: f32, events: &mut Vec<CombatEvent>) {
        let mut detonated = Vec::new();
        let mut i = 0;
        while i < self.hazard_zones.len() {
            self.hazard_zones[i].timer -= dt;
            if self.hazard_zones[i].timer <= 0.0 {
                detonated.push(self.hazard_zones.swap_remove(i));
            } else {
                i += 1;
            }
        }
        let dr = self.effective_damage_reduction();
        for hz in detonated {
            events.push(CombatEvent::HazardDetonate {
                pos: hz.pos,
                radius: hz.radius,
            });
            if self.player.pos.distance(hz.pos) <= hz.radius + self.player.radius
                && !self.player.is_invulnerable()
                && !self.god_mode
            {
                let dmg = hz.damage * (1.0 - dr);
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
    }

    fn finish_run(&mut self, victory: bool) {
        self.settlement_victory = victory;
        self.state_stack.flow = RunFlow::Settlement;
        self.state_stack.overlays.clear();
        self.draft_pending = false;
        self.save_dirty_meta = true;
        // 结算（无论胜负）都置脏局内档：落盘层据此删除 save_run.ron，
        // 否则旧快照会留在磁盘上，断点续玩可把已经阵亡 / 通关的局恢复回来。
        self.save_dirty_run = true;
        self.sync_incense_fact();

        if victory {
            match self.director.biome.route() {
                RouteId::Underworld => {
                    self.facts.set_flag("cleared_biome_1");
                    self.facts.set_flag("cleared_biome_2");
                    self.facts.set_flag("cleared_biome_3");
                    self.facts.set_flag("cleared_biome_4");
                    self.settlement_reason = "已击败阎罗天子，重启岁星轮回仪，九幽秩序复归！".into();
                }
                RouteId::HeavenGate => {
                    self.facts.set_flag("cleared_heaven_1");
                    self.facts.set_flag("cleared_heaven_2");
                    self.facts.set_flag("cleared_heaven_3");
                    self.facts.set_flag("cleared_heaven_4");
                    self.settlement_reason = "已叩开南天门，镇守巨灵放行，天庭神位重新连通！".into();
                }
            }
        } else {
            self.facts.inc_counter("death_count", 1);
            self.meta_settings.record_death();
            if self.current_room.kind == RoomKind::Boss {
                let (flag, reason) = match self.director.biome {
                    BiomeId::GhostMarket => (
                        "killed_by_boss_wuchang",
                        "被黑白无常打回还魂汤池（孟婆备好了薄荷茶）",
                    ),
                    BiomeId::BloodRiver => (
                        "killed_by_boss_hebo",
                        "沉入奈何血河，被河伯化身拍回还魂汤池",
                    ),
                    BiomeId::WrongfulCity => (
                        "killed_by_boss_zhongkui",
                        "未能通过钟馗试炼，魂魄拽回还魂汤池",
                    ),
                    BiomeId::SenluoPalace => (
                        "killed_by_boss_yanluo",
                        "败于阎罗天子驾前，重归忘川汤池",
                    ),
                    BiomeId::PaperVillage => (
                        "killed_by_boss_paper_bride",
                        "折戟纸扎荒村，被纸嫁娘送回还魂汤池",
                    ),
                    BiomeId::ShuRoad => (
                        "killed_by_boss_mist_crane",
                        "迷失雾锁蜀道，被云雾仙鹤击落汤池",
                    ),
                    BiomeId::RuinedYaochi => (
                        "killed_by_boss_fallen_immortal",
                        "败于破败瑶池堕仙剑下，魂归还魂汤池",
                    ),
                    BiomeId::SouthGate => (
                        "killed_by_boss_heaven_marshal",
                        "力竭于南天门外，被镇守巨灵打回汤池",
                    ),
                };
                self.facts.set_flag(flag);
                self.settlement_reason = reason.into();
            } else {
                self.settlement_reason = "魂魄经引魂灯拽回忘川茶肆 · 还魂汤池".into();
            }
        }

        // M-19：结算跨局功德沉淀（天劫契激活时收益 +50%）
        let base_merit = self.kills * 4 + self.director.depth * 10 + if victory { 120 } else { 15 };
        let earned_merit = ((base_merit as f32) * self.meta_settings.merit_multiplier()).round() as u32;
        self.meta_settings.merit = self.meta_settings.merit.saturating_add(earned_merit);
        self.settlement_reason
            .push_str(&format!("（本局沉淀功德 +{earned_merit}）"));
    }

    fn trigger_hex_mountain_seal(&mut self, events: &mut Vec<CombatEvent>) {
        self.player.hex_charge = 0.0;
        let center = self.player.pos;
        let radius = self.hex_tree.seal_radius();
        let base_dmg = self.hex_tree.seal_base_damage();
        let heal = self.hex_tree.seal_heal_amount();
        if heal > 0.0 {
            self.player.hp = (self.player.hp + heal).min(self.player.max_hp);
        }
        self.hitstop_frames = self.hitstop_frames.max(8);
        events.push(CombatEvent::HexCast { pos: center, radius });

        let targets: Vec<(u32, Vec2)> = self
            .enemies
            .iter()
            .filter(|e| e.pos.distance(center) <= radius + e.radius)
            .map(|e| (e.id, e.pos))
            .collect();

        for (id, pos) in targets {
            let dmg = self.compute_damage_for_enemy(id, SourceKind::Hex, base_dmg, 0, None);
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
        self.player.dash_strike_window = (self.player.dash_strike_window - FIXED_DT).max(0.0);

        // 多段冲刺逐段回充（默认 2 段，行云流水神锤 3 段）
        if self.player.dash_charges < self.player.max_dash_charges {
            self.player.dash_recharge_timer -= FIXED_DT;
            if self.player.dash_recharge_timer <= 0.0 {
                self.player.dash_charges =
                    (self.player.dash_charges + 1).min(self.player.max_dash_charges);
                self.player.dash_recharge_timer =
                    if self.player.dash_charges < self.player.max_dash_charges {
                        0.65
                    } else {
                        0.0
                    };
            }
        } else {
            self.player.dash_recharge_timer = 0.0;
        }

        let mut regen = 10.0;
        if self.arcana_board.is_equipped("arcana_qi") {
            regen += 6.0;
        }
        if let Some(p) = self.boons.power_of("moon_swift_omega") {
            regen += 7.0 * p;
        }
        let any_burning = self.enemies.iter().any(|e| e.karma_fire_stacks > 0);
        if any_burning {
            if let Some(p) = self.boons.power_of("stove_regen") {
                regen += 16.0 * p;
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

        let mut charge_rate = if self.boons.has_boon("moon_swift_omega") {
            1.35
        } else {
            1.0
        };
        if self.has_hammer(WeaponHammerId::RapidOmega) {
            charge_rate *= 1.40;
        }
        let charging_allowed = self.player.action.is_none();
        let can_charge_weapon =
            (input.attack_held || input.special_held) && self.player.magick >= Self::OMEGA_MAGICK_COST;
        let can_charge_cast = input.cast_held
            && !input.attack_held
            && !input.special_held
            && self.player.cast_cooldown <= 0.0
            && self.player.magick >= Self::OMEGA_CAST_MAGICK_COST;

        if charging_allowed && (can_charge_weapon || can_charge_cast) {
            if self.player.charge_time == 0.0 {
                self.player.charging_cast = can_charge_cast && !can_charge_weapon;
                self.player.charging_special =
                    !self.player.charging_cast && input.special_held && !input.attack_held;
            }
            self.player.charge_time += FIXED_DT * charge_rate;
        } else if self.player.charge_time >= Self::CHARGE_THRESHOLD
            && !input.attack_held
            && !input.special_held
            && !input.cast_held
        {
            let omega = if self.player.charging_cast {
                ActionInput::OmegaCast
            } else if self.player.charging_special {
                ActionInput::OmegaSpecial
            } else {
                ActionInput::OmegaAttack
            };
            self.player.charge_time = 0.0;
            self.player.charging_cast = false;
            self.player.charging_special = false;
            self.player
                .input_buffer
                .push(omega, InputBuffer::DEFAULT_FRAMES);
        } else if self.player.charge_time > 0.0
            && !input.attack_held
            && !input.special_held
            && !input.cast_held
        {
            // 未达蓄力阈值即松手：视为点按，补发普通普攻/特技/阵法
            let tap = if self.player.charging_cast {
                ActionInput::Cast
            } else if self.player.charging_special {
                ActionInput::Special
            } else {
                ActionInput::Attack
            };
            self.player.charge_time = 0.0;
            self.player.charging_cast = false;
            self.player.charging_special = false;
            self.player
                .input_buffer
                .push(tap, InputBuffer::DEFAULT_FRAMES);
        } else if !input.attack_held && !input.special_held && !input.cast_held {
            self.player.charge_time = 0.0;
            self.player.charging_cast = false;
            self.player.charging_special = false;
        }

        let current_action = self.player.action.as_ref().map(|a| (a.kind, a.frame));
        let magick = self.player.magick;
        let cast_cd = self.player.cast_cooldown;
        let dash_cd = self.player.dash_cooldown;
        let dash_charges = self.player.dash_charges;
        let hex_ready = self.player.hex_charge >= self.player.hex_max_charge;

        let consumed = self.player.input_buffer.consume_if_allowed(|next| {
            let resource_ok = match next {
                ActionInput::Cast => magick >= Self::CAST_MAGICK_COST && cast_cd <= 0.0,
                ActionInput::OmegaCast => magick >= Self::OMEGA_CAST_MAGICK_COST && cast_cd <= 0.0,
                ActionInput::OmegaAttack | ActionInput::OmegaSpecial => {
                    magick >= Self::OMEGA_MAGICK_COST
                }
                ActionInput::Dash => dash_charges > 0 && dash_cd <= 0.0,
                ActionInput::Hex => hex_ready,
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

        let w = behavior_for(self.weapon_aspect);
        if let Some(mut act) = self.player.action.take() {
            let data = ActionFrameData::for_kind(act.kind);
            let phase = data.phase_at(act.frame);

            match act.kind {
                ActionKind::Dash => {
                    let speed = if phase == ActionPhase::Active { 710.0 } else { 220.0 };
                    self.player.vel = act.dir * speed;
                }
                ActionKind::DashStrike => {
                    let lunge = if act.frame < 5 { 360.0 } else { 40.0 };
                    self.player.vel = act.dir * lunge;
                }
                ActionKind::Attack1 | ActionKind::Attack2 | ActionKind::Attack3 => {
                    let lunge = if act.frame < 5 { 170.0 } else { 0.0 };
                    self.player.vel = act.dir * lunge;
                }
                ActionKind::Special => {
                    let lunge = if act.frame < 5 { w.special_lunge_speed() } else { 0.0 };
                    self.player.vel = act.dir * lunge;
                }
                ActionKind::OmegaAttack => {
                    let lunge = if act.frame < 6 { 300.0 } else { 0.0 };
                    self.player.vel = act.dir * lunge;
                }
                ActionKind::OmegaSpecial
                | ActionKind::Cast
                | ActionKind::OmegaCast
                | ActionKind::Hex => {
                    self.player.vel = Vec2::ZERO;
                }
            }

            self.player.pos += self.player.vel * FIXED_DT;

            if phase == ActionPhase::Active {
                if act.kind == ActionKind::Attack3 && !act.ink_puddle_spawned {
                    act.ink_puddle_spawned = true;
                    self.ink_puddles.push(InkPuddle {
                        pos: self.player.pos + act.dir * 68.0,
                        radius: 62.0,
                        remaining: w.ink_puddle_duration(),
                    });
                }
                if matches!(act.kind, ActionKind::Attack3 | ActionKind::DashStrike)
                    && self.has_hammer(WeaponHammerId::InkWaveFinisher)
                    && !act.wave_spawned
                {
                    act.wave_spawned = true;
                    self.player_projectiles.push(PlayerProjectile {
                        pos: self.player.pos + act.dir * 32.0,
                        vel: act.dir * 520.0,
                        radius: 26.0,
                        damage: 34.0,
                        life: 0.72,
                        hit_ids: HashSet::new(),
                    });
                }
                if act.kind == ActionKind::Hex && !act.hex_triggered {
                    act.hex_triggered = true;
                    self.trigger_hex_mountain_seal(events);
                }
                self.check_player_hitbox(&mut act, events);
            }

            act.frame += 1;
            if act.frame < data.total() {
                self.player.action = Some(act);
            } else if act.kind == ActionKind::Dash {
                // 哈迪斯手感：冲刺结束后的 0.14s 宽容窗口内按普攻仍衔接「冲刺攻击」
                self.player.dash_strike_window = 0.14;
                if input.dash_held && move_dir.length_squared() > 0.001 {
                    self.player.sprinting = true;
                }
            }
        } else {
            if !input.dash_held || move_dir.length_squared() < 0.001 {
                self.player.sprinting = false;
            }
            let speed_mul = if self.arcana_board.is_equipped("arcana_swift") { 1.18 } else { 1.0 };
            let base_speed = if self.player.sprinting {
                415.0 * speed_mul
            } else if self.player.charge_time > 0.08 {
                125.0
            } else {
                272.0 * speed_mul
            };
            self.player.vel = move_dir * base_speed;
            self.player.pos += self.player.vel * FIXED_DT;
            if move_dir.length_squared() > 0.001 {
                self.player.facing = move_dir;
            }

            if self.player.sprinting {
                self.tick_sprint_procs(events);
            }
        }
    }

    fn tick_sprint_procs(&mut self, events: &mut Vec<CombatEvent>) {
        if let Some(p) = self.boons.power_of("stove_sprint") {
            if self.player.fire_trail_timer <= 0.0 {
                self.player.fire_trail_timer = 0.14;
                self.fire_patches.push(FirePatch {
                    pos: self.player.pos,
                    radius: 36.0,
                    remaining: 2.2 * p.min(1.8),
                    tick_timer: 0.12,
                });
            }
        }

        let thunder_sprint_power = self.boons.power_of("thunder_sprint");
        let has_duo_scorched = self.boons.has_boon("duo_scorched_thunder");
        if thunder_sprint_power.is_none() && !has_duo_scorched {
            return;
        }

        let hits: Vec<(u32, Vec2, u32)> = self
            .enemies
            .iter()
            .filter(|e| e.sprint_proc_cd <= 0.0 && e.pos.distance(self.player.pos) <= 78.0 + e.radius)
            .map(|e| (e.id, e.pos, e.karma_fire_stacks))
            .collect();

        for (id, pos, fire_stacks) in hits {
            if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                e.sprint_proc_cd = 0.55;
            }
            if let Some(p) = thunder_sprint_power {
                let (dmg, crit) = self.compute_damage_for_enemy_ext(
                    id,
                    SourceKind::Sprint,
                    18.0 * p,
                    1,
                    None,
                    false,
                    false,
                );
                events.push(CombatEvent::LightningArc {
                    from: pos + Vec2::new(0.0, 80.0),
                    to: pos,
                });
                if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                    e.shock_timer = 4.0;
                }
                self.deal_damage_to_enemy_ext(
                    id,
                    dmg,
                    Vec2::ZERO,
                    false,
                    false,
                    crit,
                    HitElement::Thunder,
                    1,
                    events,
                );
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
        let dashing_now = self
            .player
            .action
            .as_ref()
            .is_some_and(|a| a.kind == ActionKind::Dash);

        let (kind, dir) = match input {
            ActionInput::Attack => {
                if dashing_now || self.player.dash_strike_window > 0.0 {
                    // 哈迪斯核心节奏：冲刺中或冲刺刚结束立刻按普攻 -> 冲刺攻击 (Dash-Strike)
                    self.player.dash_strike_window = 0.0;
                    self.player.combo_step = 1;
                    self.player.combo_reset_timer = 0.75;
                    (ActionKind::DashStrike, aim_dir)
                } else {
                    let (k, next_step) = next_combo_attack(self.player.combo_step);
                    self.player.combo_step = next_step;
                    self.player.combo_reset_timer = 0.75;
                    (k, aim_dir)
                }
            }
            ActionInput::Special => {
                self.player.dash_strike_window = 0.0;
                self.player.combo_step = 0;
                (ActionKind::Special, aim_dir)
            }
            ActionInput::Cast => {
                self.spend_magick(Self::CAST_MAGICK_COST);
                self.player.cast_cooldown = 0.35;
                let pos = self.player.pos + aim_dir * 42.0;
                let is_fire = self.boons.has_boon("stove_cast");
                let is_thunder = self.boons.has_boon("thunder_cast");
                let is_wood = self.boons.has_boon("wood_cast");
                let radius = 104.0;
                self.cast_zones.push(CastZone {
                    pos,
                    radius,
                    remaining: 3.4,
                    max_duration: 3.4,
                    tick_timer: 0.12,
                    duo_bolt_timer: 0.5,
                    is_fire,
                    is_thunder,
                    is_wood,
                    is_omega: false,
                    omega_detonated: false,
                });
                events.push(CombatEvent::CastPlaced {
                    pos,
                    radius,
                    is_fire,
                    is_thunder,
                    is_wood,
                    is_omega: false,
                });
                (ActionKind::Cast, aim_dir)
            }
            ActionInput::OmegaCast => {
                self.spend_magick(Self::OMEGA_CAST_MAGICK_COST);
                self.player.cast_cooldown = 0.45;
                let pos = self.player.pos + aim_dir * 46.0;
                let is_fire = self.boons.has_boon("stove_cast");
                let is_thunder = self.boons.has_boon("thunder_cast");
                let is_wood = self.boons.has_boon("wood_cast");
                let radius = 144.0;
                self.cast_zones.push(CastZone {
                    pos,
                    radius,
                    remaining: 2.2,
                    max_duration: 2.2,
                    tick_timer: 0.12,
                    duo_bolt_timer: 0.42,
                    is_fire,
                    is_thunder,
                    is_wood,
                    is_omega: true,
                    omega_detonated: false,
                });
                events.push(CombatEvent::CastPlaced {
                    pos,
                    radius,
                    is_fire,
                    is_thunder,
                    is_wood,
                    is_omega: true,
                });
                (ActionKind::OmegaCast, aim_dir)
            }
            ActionInput::Dash => {
                self.player.dash_charges = self.player.dash_charges.saturating_sub(1);
                if self.player.dash_recharge_timer <= 0.0 {
                    self.player.dash_recharge_timer = 0.65;
                }
                self.player.dash_cooldown = 0.12;
                self.player.charge_time = 0.0;
                self.player.charging_cast = false;
                self.player.charging_special = false;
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
            ActionInput::Hex => {
                self.player.hex_charge = 0.0;
                self.player.combo_step = 0;
                self.player.charge_time = 0.0;
                (ActionKind::Hex, aim_dir)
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
            hex_triggered: false,
            wave_spawned: false,
        });
        events.push(CombatEvent::ActionStarted {
            kind,
            pos: self.player.pos,
            dir,
        });
    }

    fn check_player_hitbox(&mut self, act: &mut ActiveAction, events: &mut Vec<CombatEvent>) {
        let w = behavior_for(self.weapon_aspect);
        let is_dash_strike = act.kind == ActionKind::DashStrike;
        let (spec, source_kind) = match act.kind {
            ActionKind::Attack1 => (w.attack1(), SourceKind::Primary),
            ActionKind::Attack2 => (w.attack2(), SourceKind::Primary),
            ActionKind::Attack3 => (w.attack3(), SourceKind::Primary),
            ActionKind::DashStrike => (w.dash_strike(), SourceKind::Primary),
            ActionKind::Special => (w.special(), SourceKind::Special),
            ActionKind::OmegaAttack => (
                crate::combat::weapon::StrikeSpec {
                    range: 170.0,
                    min_dot: -1.0,
                    base_damage: 68.0,
                    knockback: 440.0,
                    heavy: true,
                },
                SourceKind::Omega,
            ),
            ActionKind::OmegaSpecial => (
                crate::combat::weapon::StrikeSpec {
                    range: 200.0,
                    min_dot: -1.0,
                    base_damage: 76.0,
                    knockback: 480.0,
                    heavy: true,
                },
                SourceKind::Omega,
            ),
            ActionKind::Dash | ActionKind::Cast | ActionKind::OmegaCast | ActionKind::Hex => return,
        };
        let mut range = spec.range;
        if is_dash_strike && self.has_hammer(WeaponHammerId::SwiftDashStrike) {
            range += 34.0;
        }
        if act.kind == ActionKind::Special && self.has_hammer(WeaponHammerId::TwinSpecial) {
            range *= 1.35;
        }
        let min_dot = spec.min_dot;
        let base_dmg = spec.base_damage;
        let kb_mul = self
            .boons
            .power_of("dragon_wall_slam")
            .map_or(1.0, |p| 1.0 + 0.45 * p);
        let knockback = spec.knockback * kb_mul;
        let heavy = spec.heavy;

        let hits: Vec<(u32, Vec2, Vec2, bool, u32, bool)> = self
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
                let has_ink = e.ink_mark_timer > 0.0
                    || self.ink_puddles.iter().any(|p| e.pos.distance(p.pos) <= p.radius + e.radius);
                let enemy_facing = e.facing.normalize_or_zero();
                let backstab =
                    enemy_facing.length_squared() > 0.01 && dir.dot(enemy_facing) > 0.35;
                Some((e.id, e.pos, dir, has_ink, e.karma_fire_stacks, backstab))
            })
            .collect();

        let mut hit_any = false;
        let mut broke_any = false;
        let twin_special =
            act.kind == ActionKind::Special && self.has_hammer(WeaponHammerId::TwinSpecial);

        for (id, pos, dir, has_ink, fire_stacks, backstab) in hits {
            act.hit_ids.insert(id);
            hit_any = true;

            let (dmg, crit) = self.compute_damage_for_enemy_ext(
                id,
                source_kind,
                base_dmg,
                0,
                None,
                backstab,
                is_dash_strike,
            );
            let element = match act.kind {
                ActionKind::OmegaAttack | ActionKind::OmegaSpecial => HitElement::CinnabarSeal,
                _ => HitElement::Ink,
            };
            let broke = self.deal_damage_to_enemy_ext(
                id,
                dmg,
                dir * knockback,
                heavy,
                backstab,
                crit,
                element,
                0,
                events,
            );
            if broke {
                broke_any = true;
            }

            // 欧冶神锤「双影特技」：特技命中的目标立刻吃一次 55% 威力的回响打击
            if twin_special {
                let (echo_dmg, echo_crit) = self.compute_damage_for_enemy_ext(
                    id,
                    SourceKind::Special,
                    base_dmg * 0.55,
                    1,
                    None,
                    backstab,
                    false,
                );
                let broke2 = self.deal_damage_to_enemy_ext(
                    id,
                    echo_dmg,
                    dir * (knockback * 0.45),
                    false,
                    backstab,
                    echo_crit,
                    HitElement::CinnabarSeal,
                    1,
                    events,
                );
                if broke2 {
                    broke_any = true;
                }
            }

            if act.kind == ActionKind::Attack3 {
                if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                    e.ink_mark_timer = 5.0;
                }
            }

            if act.kind == ActionKind::Special {
                match w.special_effect() {
                    SpecialTraitEffect::InkSplash(splash_base) if has_ink => {
                        let splash_ids: Vec<(u32, Vec2)> = self
                            .enemies
                            .iter()
                            .filter(|e| e.pos.distance(pos) <= 95.0 + e.radius)
                            .map(|e| (e.id, e.pos))
                            .collect();
                        for (sid, spos) in splash_ids {
                            let (splash_dmg, scrit) = self.compute_damage_for_enemy_ext(
                                sid,
                                SourceKind::Proc,
                                splash_base,
                                1,
                                None,
                                false,
                                false,
                            );
                            let sdir = (spos - pos).normalize_or_zero();
                            self.deal_damage_to_enemy_ext(
                                sid,
                                splash_dmg,
                                sdir * 60.0,
                                false,
                                false,
                                scrit,
                                HitElement::Ink,
                                1,
                                events,
                            );
                        }
                    }
                    SpecialTraitEffect::PullChainAndVulnerable { vuln_secs } => {
                        // 钟馗形态：铜钱锁链拉扯至身前并施加易伤
                        let target_pos = self.player.pos + act.dir * 52.0;
                        if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                            let pull = (target_pos - e.pos) * 0.85;
                            e.pos += pull;
                            e.vulnerable_timer = e.vulnerable_timer.max(vuln_secs);
                            e.ai_state = EnemyAiState::Stagger;
                            e.state_timer = e.state_timer.max(0.55);
                        }
                    }
                    _ => {}
                }
            }

            if matches!(source_kind, SourceKind::Primary) {
                if self.boons.has_boon("thunder_attack") {
                    self.trigger_chain_lightning(id, pos, 1, events);
                }
                if let Some(r) = self.boons.rarity_of("stove_attack") {
                    let add_stacks = if r >= BoonRarity::Epic { 2 } else { 1 };
                    let cap = if r >= BoonRarity::Rare { 10 } else { 8 };
                    if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                        e.karma_fire_stacks = (e.karma_fire_stacks + add_stacks).min(cap);
                        if e.karma_fire_tick <= 0.0 {
                            e.karma_fire_tick = 0.5;
                        }
                    }
                }
                if self.boons.has_boon("dragon_attack") {
                    if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                        e.slow_timer = e.slow_timer.max(2.5);
                    }
                }
            }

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
        let max_bounces = if self.boons.has_boon("legendary_nine_heavens") { 6 } else { 3 };
        let bolt_base = 14.0
            * self
                .boons
                .rarity_of("thunder_attack")
                .map_or(1.0, |r| r.multiplier());
        let mut visited = HashSet::new();
        visited.insert(origin_id);
        let mut curr_pos = origin_pos;

        for _ in 0..max_bounces {
            let next = self
                .enemies
                .iter()
                .filter(|e| !visited.contains(&e.id) && e.hp > 0.0)
                .map(|e| (e.id, e.pos, e.pos.distance(curr_pos)))
                .filter(|(_, _, d)| *d <= 190.0)
                .min_by(|a, b| a.2.total_cmp(&b.2));

            let Some((nid, npos, _)) = next else {
                break;
            };
            visited.insert(nid);
            events.push(CombatEvent::LightningArc { from: curr_pos, to: npos });
            let dmg = self.compute_damage_for_enemy(nid, SourceKind::Proc, bolt_base, trigger_depth, None);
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
        let ember_bonus = self
            .boons
            .rarity_of("stove_ember_cap")
            .map_or(1.0, |r| 1.0 + 0.35 * r.multiplier());
        let special_bonus = self
            .boons
            .rarity_of("stove_special")
            .map_or(1.0, |r| r.multiplier());
        let base_blast = (stacks as f32 * 18.0) * ember_bonus * special_bonus;
        events.push(CombatEvent::FireDetonate { pos: center, radius: blast_radius });

        let victims: Vec<(u32, Vec2)> = self
            .enemies
            .iter()
            .filter(|e| e.pos.distance(center) <= blast_radius + e.radius)
            .map(|e| (e.id, e.pos))
            .collect();

        for (vid, vpos) in victims {
            let dmg = self.compute_damage_for_enemy(vid, SourceKind::Proc, base_blast, trigger_depth, None);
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
        self.deal_damage_to_enemy_ext(
            id,
            damage,
            knockback,
            heavy,
            false,
            false,
            element,
            trigger_depth,
            events,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn deal_damage_to_enemy_ext(
        &mut self,
        id: u32,
        damage: f32,
        knockback: Vec2,
        heavy: bool,
        backstab: bool,
        crit: bool,
        element: HitElement,
        trigger_depth: u8,
        events: &mut Vec<CombatEvent>,
    ) -> bool {
        let mut broke = false;
        let mut shock_restore = false;
        let mut break_pos = Vec2::ZERO;
        let mut boss_broke_kind: Option<EnemyKind> = None;
        let mut dummy_hit_dmg: Option<f32> = None;

        if let Some(enemy) = self.enemies.iter_mut().find(|e| e.id == id) {
            enemy.flash_timer = 0.10;
            let (hp_dmg, was_armored, just_broke) = apply_damage(enemy, damage, knockback, heavy);
            if enemy.kind.is_dummy() {
                enemy.hp = enemy.max_hp;
                enemy.vel *= 0.35;
                dummy_hit_dmg = Some(damage);
            }
            broke = just_broke;
            break_pos = enemy.pos;
            if broke && enemy.kind.is_boss() {
                boss_broke_kind = Some(enemy.kind);
            }
            if broke && enemy.shock_timer > 0.0 && self.boons.has_boon("thunder_regen") {
                shock_restore = true;
            }
            if broke {
                events.push(CombatEvent::ArmorBreak { enemy_id: enemy.id, pos: enemy.pos });
            }
            events.push(CombatEvent::EnemyHit {
                enemy_id: enemy.id,
                pos: enemy.pos,
                dir: knockback.normalize_or_zero(),
                damage,
                armored: was_armored,
                heavy: heavy || broke || hp_dmg > 45.0,
                backstab,
                crit,
                element_tag: element,
            });
        }

        if let Some(dd) = dummy_hit_dmg {
            self.dummy_damage_history.push_back((self.hub_clock, dd));
        }

        if shock_restore {
            let mul = self
                .boons
                .power_of("thunder_regen")
                .unwrap_or(1.0);
            self.restore_magick(22.0 * mul);
        }

        // 黑白无常合击支援：击破一人护甲时，另一人立刻发动合击！
        if let Some(broken_kind) = boss_broke_kind {
            let player_pos = self.player.pos;
            let partner_info = self
                .enemies
                .iter_mut()
                .find(|e| e.kind.is_boss() && e.kind != broken_kind && e.hp > 0.0)
                .map(|p| {
                    p.ai_state = EnemyAiState::Windup;
                    p.state_timer = 0.25;
                    p.max_windup = 0.25;
                    p.facing = (player_pos - p.pos).normalize_or_zero();
                    (p.pos, p.kind, p.facing)
                });
            if let Some((ppos, pkind, pdir)) = partner_info {
                if pkind == EnemyKind::WhiteGuard {
                    for angle in [-0.32_f32, 0.0, 0.32] {
                        let d = Vec2::from_angle(pdir.to_angle() + angle);
                        self.projectiles.push(Projectile {
                            pos: ppos + d * 24.0,
                            vel: d * 320.0,
                            radius: 10.0,
                            damage: 14.0,
                            life: 2.2,
                        });
                    }
                    events.push(CombatEvent::BossAssist { pos: ppos, label: "无常合击·魂符!" });
                } else {
                    events.push(CombatEvent::BossAssist { pos: ppos, label: "无常合击·重枷!" });
                }
            }
        }

        if broke
            && self.boons.has_boon("legendary_nine_heavens")
            && trigger_depth < DamageContext::MAX_TRIGGER_DEPTH
        {
            let others: Vec<(u32, Vec2)> = self
                .enemies
                .iter()
                .filter(|e| e.id != id && e.hp > 0.0)
                .map(|e| (e.id, e.pos))
                .collect();
            for (oid, opos) in others {
                events.push(CombatEvent::LightningArc { from: break_pos, to: opos });
                let dmg = self.compute_damage_for_enemy(oid, SourceKind::Proc, 36.0, trigger_depth + 1, Some(false));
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
                        ticks.push(e.id);
                    }
                }
            }
        }
        let trail_base = 10.0 * self.boons.power_of("stove_sprint").unwrap_or(1.0);
        for id in ticks {
            let dmg = self.compute_damage_for_enemy(id, SourceKind::Sprint, trail_base, 1, None);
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
        let mut omega_blasts: Vec<(Vec2, f32)> = Vec::new();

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
            if zone.is_omega && !zone.omega_detonated && zone.remaining <= 0.12 {
                zone.omega_detonated = true;
                omega_blasts.push((zone.pos, zone.radius));
            }

            for e in &mut self.enemies {
                if e.pos.distance(zone.pos) <= zone.radius + e.radius {
                    // 哈迪斯 2 束缚法阵：阵内普通怪几乎定身（snare_timer），木阵「荆棘缠魂」束缚更持久
                    e.slow_timer = e.slow_timer.max(if zone.is_wood { 0.55 } else { 0.25 });
                    e.snare_timer = e.snare_timer.max(if zone.is_wood { 0.45 } else { 0.25 });
                    if do_tick {
                        zone_ticks.push((e.id, zone.is_fire, zone.is_thunder));
                    }
                    if do_bolt {
                        duo_bolts.push((e.id, e.pos));
                    }
                }
            }
        }

        // 「荆棘缠魂」寄生吸炁：木阵内每有 1 名敌人，按稀有度与等级持续回复真炁
        if self.boons.has_boon("wood_cast") {
            let wood_zone_count = self
                .cast_zones
                .iter()
                .filter(|z| z.is_wood)
                .count();
            if wood_zone_count > 0 {
                let trapped = self
                    .enemies
                    .iter()
                    .filter(|e| {
                        self.cast_zones.iter().any(|z| {
                            z.is_wood && e.pos.distance(z.pos) <= z.radius + e.radius
                        })
                    })
                    .count()
                    .min(8) as f32;
                if trapped > 0.0 {
                    let power = self.boons.power_of("wood_cast").unwrap_or(1.0);
                    let per_enemy = 2.4 * power;
                    self.restore_magick(per_enemy * trapped * FIXED_DT);
                }
            }
        }

        let thunder_cast_mul = self.boons.power_of("thunder_cast").unwrap_or(1.0);
        let stove_cast_mul = self.boons.power_of("stove_cast").unwrap_or(1.0);

        for (id, is_fire, is_thunder) in zone_ticks {
            let base = if is_thunder {
                12.0 * thunder_cast_mul
            } else if is_fire {
                12.0 * stove_cast_mul
            } else {
                8.0
            };
            let (dmg, crit) = self.compute_damage_for_enemy_ext(
                id,
                SourceKind::Cast,
                base,
                0,
                Some(is_fire),
                false,
                false,
            );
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
            self.deal_damage_to_enemy_ext(id, dmg, Vec2::ZERO, false, false, crit, el, 0, events);
        }

        for (id, pos) in duo_bolts {
            events.push(CombatEvent::LightningArc { from: pos + Vec2::new(0.0, 95.0), to: pos });
            let (dmg, crit) = self.compute_damage_for_enemy_ext(
                id,
                SourceKind::Proc,
                22.0,
                1,
                Some(true),
                false,
                false,
            );
            if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                e.shock_timer = 4.0;
            }
            self.deal_damage_to_enemy_ext(
                id,
                dmg,
                Vec2::ZERO,
                false,
                false,
                crit,
                HitElement::Thunder,
                1,
                events,
            );
        }

        // 哈迪斯 2 Ω 法阵引爆：大范围高额镇压爆发
        for (center, radius) in omega_blasts {
            self.hitstop_frames = self.hitstop_frames.max(5);
            events.push(CombatEvent::OmegaCastDetonate { pos: center, radius });
            let victims: Vec<(u32, Vec2)> = self
                .enemies
                .iter()
                .filter(|e| e.pos.distance(center) <= radius + e.radius)
                .map(|e| (e.id, e.pos))
                .collect();
            for (vid, vpos) in victims {
                let (dmg, crit) = self.compute_damage_for_enemy_ext(
                    vid,
                    SourceKind::Omega,
                    68.0,
                    0,
                    None,
                    false,
                    false,
                );
                let dir = (vpos - center).normalize_or_zero();
                self.deal_damage_to_enemy_ext(
                    vid,
                    dmg,
                    dir * 340.0,
                    true,
                    false,
                    crit,
                    HitElement::CinnabarSeal,
                    0,
                    events,
                );
            }
        }

        self.cast_zones.retain(|z| z.remaining > 0.0);
    }

    fn is_in_fire_cast(&self, pos: Vec2, radius: f32) -> bool {
        self.cast_zones
            .iter()
            .any(|z| z.is_fire && pos.distance(z.pos) <= z.radius + radius)
    }

    fn tick_enemies(&mut self, dt: f32, events: &mut Vec<CombatEvent>) {
        let player_pos = self.player.pos;
        let player_radius = self.player.radius;
        let damage_reduction = self.effective_damage_reduction();
        let mut fire_dots = Vec::new();
        let mut new_projectiles = Vec::new();
        let mut new_hazards = Vec::new();

        for enemy in &mut self.enemies {
            enemy.flash_timer = (enemy.flash_timer - dt).max(0.0);
            enemy.slow_timer = (enemy.slow_timer - dt).max(0.0);
            enemy.snare_timer = (enemy.snare_timer - dt).max(0.0);
            enemy.ink_mark_timer = (enemy.ink_mark_timer - dt).max(0.0);
            enemy.shock_timer = (enemy.shock_timer - dt).max(0.0);
            enemy.sprint_proc_cd = (enemy.sprint_proc_cd - dt).max(0.0);
            enemy.vulnerable_timer = (enemy.vulnerable_timer - dt).max(0.0);
            enemy.hit_wall_slam_cd = (enemy.hit_wall_slam_cd - dt).max(0.0);
            if enemy.stagger_resist_timer > 0.0 {
                enemy.stagger_resist_timer = (enemy.stagger_resist_timer - dt).max(0.0);
                if enemy.stagger_resist_timer <= 0.0 {
                    enemy.recent_staggers = 0;
                }
            }

            if enemy.kind.is_dummy() {
                // 练功木桩：不主动攻击，恒定面朝左侧（-X），方便在演武坪练习正面连招与绕后背刺
                enemy.facing = -Vec2::X;
                enemy.vel *= 0.80;
                enemy.pos += enemy.vel * dt;
                let anchor = Vec2::new(330.0, 20.0);
                enemy.pos += (anchor - enemy.pos) * (3.0 * dt).min(1.0);
                if enemy.karma_fire_stacks > 0 {
                    enemy.karma_fire_tick -= FIXED_DT;
                    if enemy.karma_fire_tick <= 0.0 {
                        enemy.karma_fire_tick = 0.55;
                        fire_dots.push((enemy.id, enemy.pos, enemy.karma_fire_stacks, false));
                    }
                }
                continue;
            }

            if enemy.kind.is_boss() && !enemy.phase2 && enemy.hp > 0.0 && enemy.hp <= enemy.max_hp * 0.5 {
                enemy.phase2 = true;
                enemy.flash_timer = 0.25;
                events.push(CombatEvent::BossAssist {
                    pos: enemy.pos,
                    label: "二阶段 · 狂澜",
                });
                let burst_count = match enemy.kind {
                    EnemyKind::YanluoBoss | EnemyKind::HeavenMarshalBoss => 12usize,
                    _ => 8usize,
                };
                for i in 0..burst_count {
                    let angle = (i as f32) * (std::f32::consts::TAU / burst_count as f32);
                    let d = Vec2::from_angle(angle);
                    new_projectiles.push(Projectile {
                        pos: enemy.pos + d * 36.0,
                        vel: d * 320.0,
                        radius: 11.0,
                        damage: 16.0,
                        life: 2.8,
                    });
                }
            }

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
            let snare_mul = if enemy.snare_timer > 0.0 {
                if enemy.kind.is_boss() { 0.55 } else { 0.10 }
            } else {
                1.0
            };
            let move_mul = slow_mul * snare_mul;
            let to_player = player_pos - enemy.pos;
            let dist = to_player.length();
            let dir_to_player = if dist > 0.001 { to_player / dist } else { Vec2::X };
            enemy.vel *= 0.84;

            match enemy.ai_state {
                EnemyAiState::Stagger => {
                    enemy.state_timer -= dt;
                    if enemy.state_timer <= 0.0 {
                        enemy.ai_state = EnemyAiState::Chase;
                    }
                }
                EnemyAiState::Chase => {
                    enemy.facing = dir_to_player;
                    let (speed, trigger_dist, windup) = match enemy.kind {
                        EnemyKind::TrainingDummy => (0.0, 0.0, 0.5),
                        EnemyKind::PaperGrunt => (135.0, 62.0, 0.42),
                        EnemyKind::BronzeYaksha => (110.0, 210.0, 0.65),
                        // Route B 特色杂兵：纸傀快速贴脸、雾鹤雏远程游走、堕仙兵重甲慢速、天兵均衡强攻
                        EnemyKind::PaperEffigy => (168.0, 70.0, 0.34),
                        EnemyKind::MistCraneMinion => (92.0, 340.0, 0.52),
                        EnemyKind::FallenSoldier => (86.0, 200.0, 0.62),
                        EnemyKind::HeavenGuard => (148.0, 220.0, 0.48),
                        EnemyKind::BlackGuard => (128.0, 240.0, 0.55),
                        EnemyKind::WhiteGuard => (95.0, 390.0, 0.58),
                        EnemyKind::RiverGod => (108.0, 360.0, 0.62),
                        EnemyKind::ZhongKuiBoss => (135.0, 280.0, 0.52),
                        EnemyKind::YanluoBoss => (125.0, 380.0, 0.55),
                        EnemyKind::PaperBrideBoss => (122.0, 330.0, 0.56),
                        EnemyKind::MistCraneBoss => (145.0, 380.0, 0.50),
                        EnemyKind::FallenImmortalBoss => (150.0, 340.0, 0.48),
                        EnemyKind::HeavenMarshalBoss => (118.0, 390.0, 0.56),
                    };
                    let desired_dir = if enemy.kind.is_ranged() && dist < 145.0 {
                        -dir_to_player
                    } else {
                        dir_to_player
                    };
                    let move_dir = steer_around_obstacles(
                        enemy.pos,
                        enemy.radius,
                        desired_dir,
                        &self.current_room.obstacles,
                    );
                    let retreat_scale = if enemy.kind.is_ranged() && dist < 145.0 {
                        0.65
                    } else {
                        1.0
                    };
                    enemy.pos += move_dir * speed * retreat_scale * move_mul * dt;
                    if dist <= trigger_dist {
                        enemy.ai_state = EnemyAiState::Windup;
                        enemy.state_timer = windup;
                        enemy.max_windup = windup;
                        enemy.attack_hit_player = false;
                        enemy.ranged_shot_done = false;
                    }
                }
                EnemyAiState::Windup => {
                    enemy.state_timer -= dt;
                    if !matches!(enemy.kind, EnemyKind::PaperGrunt | EnemyKind::PaperEffigy) {
                        enemy.facing = dir_to_player;
                    }
                    if enemy.state_timer <= 0.0 {
                        enemy.ai_state = EnemyAiState::Attack;
                        enemy.state_timer = match enemy.kind {
                            EnemyKind::TrainingDummy => 0.1,
                            EnemyKind::PaperGrunt => 0.22,
                            EnemyKind::BronzeYaksha => 0.34,
                            EnemyKind::PaperEffigy => 0.20,
                            EnemyKind::MistCraneMinion => 0.30,
                            EnemyKind::FallenSoldier => 0.42,
                            EnemyKind::HeavenGuard => 0.32,
                            EnemyKind::BlackGuard => 0.36,
                            EnemyKind::WhiteGuard => 0.22,
                            EnemyKind::RiverGod => 0.42,
                            EnemyKind::ZhongKuiBoss => 0.38,
                            EnemyKind::YanluoBoss => 0.44,
                            EnemyKind::PaperBrideBoss => 0.34,
                            EnemyKind::MistCraneBoss => 0.38,
                            EnemyKind::FallenImmortalBoss => 0.40,
                            EnemyKind::HeavenMarshalBoss => 0.48,
                        };
                    }
                }
                EnemyAiState::Attack => {
                    enemy.state_timer -= FIXED_DT;
                    let volley = match enemy.kind {
                        EnemyKind::RiverGod => Some((6usize, 265.0, 11.0, 15.0)),
                        EnemyKind::ZhongKuiBoss => Some((4, 310.0, 11.0, 17.0)),
                        EnemyKind::YanluoBoss => Some((8, 290.0, 12.0, 18.0)),
                        EnemyKind::PaperBrideBoss => Some((5, 285.0, 10.0, 14.0)),
                        EnemyKind::MistCraneBoss => Some((6, 330.0, 10.0, 16.0)),
                        EnemyKind::FallenImmortalBoss => Some((8, 320.0, 10.0, 18.0)),
                        EnemyKind::HeavenMarshalBoss => Some((10, 275.0, 12.0, 20.0)),
                        _ => None,
                    };
                    if let Some((count, speed, radius, dmg)) = volley {
                        if !enemy.ranged_shot_done {
                            enemy.ranged_shot_done = true;
                            let base_angle = enemy.facing.to_angle();
                            let actual_count = if enemy.phase2 {
                                match enemy.kind {
                                    EnemyKind::YanluoBoss => 12,
                                    EnemyKind::HeavenMarshalBoss => 14,
                                    _ => count + 4,
                                }
                            } else {
                                count
                            };
                            let actual_speed = if enemy.phase2 { speed * 1.22 } else { speed };
                            for i in 0..actual_count {
                                let angle =
                                    base_angle + (i as f32) * (std::f32::consts::TAU / actual_count as f32);
                                let d = Vec2::from_angle(angle);
                                new_projectiles.push(Projectile {
                                    pos: enemy.pos + d * 34.0,
                                    vel: d * actual_speed,
                                    radius,
                                    damage: dmg,
                                    life: 2.6,
                                });
                            }
                            if enemy.phase2 && enemy.kind == EnemyKind::YanluoBoss {
                                // 阎罗天子二阶段：反向交错内环慢速魂印
                                let offset = std::f32::consts::PI / 8.0;
                                for i in 0..8usize {
                                    let angle = base_angle + offset + (i as f32) * (std::f32::consts::TAU / 8.0);
                                    let d = Vec2::from_angle(angle);
                                    new_projectiles.push(Projectile {
                                        pos: enemy.pos + d * 24.0,
                                        vel: d * (speed * 0.72),
                                        radius: radius + 2.0,
                                        damage: dmg,
                                        life: 3.1,
                                    });
                                }
                            } else if enemy.phase2 && enemy.kind == EnemyKind::HeavenMarshalBoss {
                                // 天门镇守巨灵二阶段：额外三连枪阵追击
                                for spread in [-0.22_f32, 0.0, 0.22] {
                                    let d = Vec2::from_angle(dir_to_player.to_angle() + spread);
                                    new_projectiles.push(Projectile {
                                        pos: enemy.pos + d * 38.0,
                                        vel: d * (speed * 1.45),
                                        radius: 10.0,
                                        damage: dmg,
                                        life: 2.4,
                                    });
                                }
                            }
                            // 哈迪斯 Boss 三段式招式循环：第 3 招叠加延迟地面预警爆区
                            if enemy.pattern_step == 2 {
                                let ring_count: usize = if enemy.phase2 { 4 } else { 2 };
                                new_hazards.push(HazardZone {
                                    pos: player_pos,
                                    radius: 56.0,
                                    timer: 0.95,
                                    max_timer: 0.95,
                                    damage: dmg + 4.0,
                                });
                                for k in 0..ring_count {
                                    let a = base_angle
                                        + (k as f32) * (std::f32::consts::TAU / ring_count as f32);
                                    let mut p = player_pos + Vec2::from_angle(a) * 125.0;
                                    clamp_circle(&mut p, 56.0);
                                    new_hazards.push(HazardZone {
                                        pos: p,
                                        radius: 54.0,
                                        timer: 1.05,
                                        max_timer: 1.05,
                                        damage: dmg + 2.0,
                                    });
                                }
                            }
                        }
                    } else if enemy.kind == EnemyKind::BlackGuard
                        && enemy.pattern_step == 2
                        && !enemy.ranged_shot_done
                    {
                        // 黑无常第 3 招：铁链震地预警圈
                        enemy.ranged_shot_done = true;
                        new_hazards.push(HazardZone {
                            pos: player_pos,
                            radius: 60.0,
                            timer: 0.92,
                            max_timer: 0.92,
                            damage: 20.0,
                        });
                    }
                    if enemy.kind.is_ranged() {
                        if !enemy.ranged_shot_done {
                            enemy.ranged_shot_done = true;
                            if enemy.kind == EnemyKind::WhiteGuard {
                                // 白无常：三连魂符
                                for angle in [-0.18_f32, 0.0, 0.18] {
                                    let d = Vec2::from_angle(enemy.facing.to_angle() + angle);
                                    new_projectiles.push(Projectile {
                                        pos: enemy.pos + d * 24.0,
                                        vel: d * 300.0,
                                        radius: 9.0,
                                        damage: 12.0,
                                        life: 2.2,
                                    });
                                }
                                if enemy.pattern_step == 2 {
                                    new_hazards.push(HazardZone {
                                        pos: player_pos,
                                        radius: 52.0,
                                        timer: 0.95,
                                        max_timer: 0.95,
                                        damage: 16.0,
                                    });
                                }
                            } else {
                                // 雾鹤雏：单发雾弹，稍慢但射程远
                                let d = enemy.facing;
                                new_projectiles.push(Projectile {
                                    pos: enemy.pos + d * 22.0,
                                    vel: d * 250.0,
                                    radius: 11.0,
                                    damage: 9.0,
                                    life: 2.8,
                                });
                            }
                        }
                    } else {
                        let attack_speed = match enemy.kind {
                            EnemyKind::TrainingDummy => 0.0,
                            EnemyKind::PaperGrunt => 210.0,
                            EnemyKind::BronzeYaksha => 440.0,
                            EnemyKind::PaperEffigy => 300.0,
                            EnemyKind::MistCraneMinion => 0.0,
                            EnemyKind::FallenSoldier => 360.0,
                            EnemyKind::HeavenGuard => 480.0,
                            EnemyKind::BlackGuard => 500.0,
                            EnemyKind::WhiteGuard => 0.0,
                            EnemyKind::RiverGod => 380.0,
                            EnemyKind::ZhongKuiBoss => 520.0,
                            EnemyKind::YanluoBoss => 460.0,
                            EnemyKind::PaperBrideBoss => 360.0,
                            EnemyKind::MistCraneBoss => 480.0,
                            EnemyKind::FallenImmortalBoss => 540.0,
                            EnemyKind::HeavenMarshalBoss => 420.0,
                        };
                        enemy.pos += enemy.facing * attack_speed * move_mul * FIXED_DT;

                        let hit_range = enemy.radius + player_radius + 12.0;
                        if !enemy.attack_hit_player && enemy.pos.distance(player_pos) <= hit_range {
                            enemy.attack_hit_player = true;
                            if !self.player.is_invulnerable() && !self.god_mode {
                                let base_dmg = match enemy.kind {
                                    EnemyKind::TrainingDummy => 0.0,
                                    EnemyKind::PaperGrunt => 10.0,
                                    EnemyKind::BronzeYaksha => 18.0,
                                    EnemyKind::PaperEffigy => 11.0,
                                    EnemyKind::MistCraneMinion => 0.0,
                                    EnemyKind::FallenSoldier => 22.0,
                                    EnemyKind::HeavenGuard => 26.0,
                                    EnemyKind::BlackGuard => 22.0,
                                    EnemyKind::WhiteGuard => 0.0,
                                    EnemyKind::RiverGod => 24.0,
                                    EnemyKind::ZhongKuiBoss => 26.0,
                                    EnemyKind::YanluoBoss => 30.0,
                                    EnemyKind::PaperBrideBoss => 20.0,
                                    EnemyKind::MistCraneBoss => 22.0,
                                    EnemyKind::FallenImmortalBoss => 26.0,
                                    EnemyKind::HeavenMarshalBoss => 32.0,
                                };
                                let dmg = base_dmg * (1.0 - damage_reduction);
                                self.player.hp = (self.player.hp - dmg).max(0.0);
                                self.player.flash_timer = 0.16;
                                self.player.invuln_timer = 0.45;
                                self.hitstop_frames = self.hitstop_frames.max(4);
                                events.push(CombatEvent::PlayerHit { pos: self.player.pos, damage: dmg });
                            }
                        }
                    }

                    if enemy.state_timer <= 0.0 {
                        if enemy.kind.is_boss() {
                            enemy.pattern_step = (enemy.pattern_step + 1) % 3;
                        }
                        enemy.ai_state = EnemyAiState::Recover;
                        enemy.state_timer = match enemy.kind {
                            EnemyKind::TrainingDummy => 0.2,
                            EnemyKind::PaperGrunt => 0.45,
                            EnemyKind::BronzeYaksha => 0.65,
                            EnemyKind::PaperEffigy => 0.34,
                            EnemyKind::MistCraneMinion => 0.70,
                            EnemyKind::FallenSoldier => 0.80,
                            EnemyKind::HeavenGuard => 0.52,
                            EnemyKind::BlackGuard => 0.58,
                            EnemyKind::WhiteGuard => 0.85,
                            EnemyKind::RiverGod => 0.72,
                            EnemyKind::ZhongKuiBoss => 0.62,
                            EnemyKind::YanluoBoss => 0.68,
                            EnemyKind::PaperBrideBoss => 0.62,
                            EnemyKind::MistCraneBoss => 0.60,
                            EnemyKind::FallenImmortalBoss => 0.58,
                            EnemyKind::HeavenMarshalBoss => 0.70,
                        };
                        if enemy.phase2 {
                            enemy.state_timer *= 0.75;
                        }
                    }
                }
                EnemyAiState::Recover => {
                    enemy.state_timer -= dt;
                    if enemy.state_timer <= 0.0 {
                        enemy.ai_state = EnemyAiState::Chase;
                    }
                }
            }

            enemy.pos += enemy.vel * dt;
        }

        self.projectiles.extend(new_projectiles);
        self.hazard_zones.extend(new_hazards);

        let fire_bonus = self
            .boons
            .power_of("stove_ember_cap")
            .map_or(1.0, |p| 1.0 + 0.35 * p);
        for (id, _pos, stacks, _armored) in fire_dots {
            let dmg = self.compute_damage_for_enemy(
                id,
                SourceKind::Proc,
                (stacks as f32 * 5.0) * fire_bonus,
                1,
                None,
            );
            self.deal_damage_to_enemy(id, dmg, Vec2::ZERO, false, HitElement::Fire, 1, events);
        }
    }

    fn tick_projectiles(&mut self, dt: f32, events: &mut Vec<CombatEvent>) {
        let mut i = 0;
        while i < self.projectiles.len() {
            let p = &mut self.projectiles[i];
            p.pos += p.vel * dt;
            p.life -= dt;

            let hit_wall = p.pos.x.abs() > ARENA_HALF_W || p.pos.y.abs() > ARENA_HALF_H;
            let hit_obs = self.current_room.obstacles.iter().any(|o| {
                (p.pos.x - o.center.x).abs() <= o.half_size.x + p.radius
                    && (p.pos.y - o.center.y).abs() <= o.half_size.y + p.radius
            });
            let hit_player = p.pos.distance(self.player.pos) <= p.radius + self.player.radius;

            if hit_player {
                if !self.player.is_invulnerable() && !self.god_mode {
                    let dmg = p.damage * (1.0 - self.effective_damage_reduction());
                    self.player.hp = (self.player.hp - dmg).max(0.0);
                    self.player.flash_timer = 0.16;
                    self.player.invuln_timer = 0.40;
                    events.push(CombatEvent::PlayerHit { pos: self.player.pos, damage: dmg });
                }
                self.projectiles.swap_remove(i);
                continue;
            }
            if p.life <= 0.0 || hit_wall || hit_obs {
                self.projectiles.swap_remove(i);
                continue;
            }
            i += 1;
        }
    }

    fn cleanup_dead_enemies(&mut self, events: &mut Vec<CombatEvent>) {
        let mut i = 0;
        while i < self.enemies.len() {
            if self.enemies[i].hp <= 0.0 && !self.enemies[i].kind.is_dummy() {
                let e = self.enemies.swap_remove(i);
                self.kills += 1;
                self.coins += if e.kind.is_boss() { 80 } else { 8 };
                if e.shock_timer > 0.0 {
                    if let Some(p) = self.boons.power_of("thunder_regen") {
                        self.restore_magick(18.0 * p);
                    }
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

    fn clamp_all_entities(&mut self, events: &mut Vec<CombatEvent>) {
        clamp_circle(&mut self.player.pos, self.player.radius);
        for obs in &self.current_room.obstacles {
            push_circle_out_of_aabb(&mut self.player.pos, self.player.radius, obs);
        }
        let mut wall_slams: Vec<(u32, Vec2, f32)> = Vec::new();
        for e in &mut self.enemies {
            let mut hit_boundary = clamp_circle(&mut e.pos, e.radius);
            for obs in &self.current_room.obstacles {
                if push_circle_out_of_aabb(&mut e.pos, e.radius, obs) {
                    hit_boundary = true;
                }
            }
            if hit_boundary && !e.kind.is_dummy() {
                // 冲锋怪撞墙自我眩晕（引导玩家用闪避诱敌撞墙/柱）
                if e.kind.is_charger() && e.ai_state == EnemyAiState::Attack {
                    e.ai_state = EnemyAiState::Stagger;
                    e.state_timer = 0.95;
                    e.vel = Vec2::ZERO;
                }
                // 哈迪斯撞墙追伤（Wall Slam）：被击飞高速撞上围墙或石柱触发额外重击与硬直
                let speed = e.vel.length();
                if speed > 190.0 && e.hit_wall_slam_cd <= 0.0 {
                    e.hit_wall_slam_cd = 0.45;
                    e.vel *= -0.15;
                    wall_slams.push((e.id, e.pos, speed));
                }
            }
        }

        if !wall_slams.is_empty() {
            let slam_mul = self
                .boons
                .power_of("dragon_wall_slam")
                .map_or(1.0, |p| 1.0 + 0.85 * p);
            for (eid, pos, speed) in wall_slams {
                let base = (22.0 + (speed - 190.0).max(0.0) * 0.04).clamp(22.0, 45.0) * slam_mul;
                let (dmg, crit) = self.compute_damage_for_enemy_ext(
                    eid,
                    SourceKind::Proc,
                    base,
                    1,
                    None,
                    false,
                    false,
                );
                self.deal_damage_to_enemy_ext(
                    eid,
                    dmg,
                    Vec2::ZERO,
                    true,
                    false,
                    crit,
                    HitElement::CinnabarSeal,
                    1,
                    events,
                );
                events.push(CombatEvent::WallSlam { pos, damage: dmg });
                self.hitstop_frames = self.hitstop_frames.max(4);
            }
        }
    }
}

fn clamp_circle(pos: &mut Vec2, radius: f32) -> bool {
    let old = *pos;
    pos.x = pos.x.clamp(-(ARENA_HALF_W - radius), ARENA_HALF_W - radius);
    pos.y = pos.y.clamp(-(ARENA_HALF_H - radius), ARENA_HALF_H - radius);
    (pos.x - old.x).abs() > 0.01 || (pos.y - old.y).abs() > 0.01
}

fn push_circle_out_of_aabb(pos: &mut Vec2, radius: f32, obs: &ObstacleRect) -> bool {
    let min = obs.center - obs.half_size;
    let max = obs.center + obs.half_size;
    let closest = Vec2::new(pos.x.clamp(min.x, max.x), pos.y.clamp(min.y, max.y));
    let delta = *pos - closest;
    let dist_sq = delta.length_squared();
    if dist_sq < radius * radius {
        if dist_sq > 0.0001 {
            let dist = dist_sq.sqrt();
            *pos += (delta / dist) * (radius - dist);
        } else {
            pos.y = min.y - radius;
        }
        return true;
    }
    false
}

/// 简易障碍切向避障（M-16）：探测前方 1.2 个身位是否撞柱，若受阻则沿左右切向中更顺路的一侧绕行
fn steer_around_obstacles(
    pos: Vec2,
    radius: f32,
    desired_dir: Vec2,
    obstacles: &[ObstacleRect],
) -> Vec2 {
    if desired_dir.length_squared() < 0.001 || obstacles.is_empty() {
        return desired_dir;
    }
    let probe = pos + desired_dir * (radius * 1.2 + 12.0);
    let blocked = obstacles.iter().find(|obs| {
        let margin = radius + 4.0;
        (probe.x - obs.center.x).abs() < obs.half_size.x + margin
            && (probe.y - obs.center.y).abs() < obs.half_size.y + margin
    });
    let Some(obs) = blocked else {
        return desired_dir;
    };
    let left = Vec2::new(-desired_dir.y, desired_dir.x);
    let right = -left;
    let to_obs = (obs.center - pos).normalize_or_zero();
    // 选择背离障碍中心的一侧切向，再微融目标方向
    let tangent = if left.dot(to_obs) < right.dot(to_obs) {
        left
    } else {
        right
    };
    (tangent * 0.85 + desired_dir * 0.15).normalize_or_zero()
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
                enemy.recent_staggers = 0;
                enemy.stagger_resist_timer = 0.0;
                return (overflow, false, true);
            }
            enemy.vel += knockback * 0.12;
            return (0.0, true, false);
        }
    }

    enemy.hp = (enemy.hp - damage).max(0.0);
    enemy.vel += knockback * if enemy.kind.is_boss() { 0.35 } else { 1.1 };

    // M-13：Boss 默认霸体（仅破甲或重击触发硬直）；无甲小怪连续受击硬直递减，3 次后进入短暂霸体
    if enemy.kind.is_boss() && !heavy {
        return (damage, false, false);
    }

    let mult = match enemy.recent_staggers {
        0 => 1.0,
        1 => 0.6,
        2 => 0.3,
        _ => 0.0,
    };
    enemy.recent_staggers = enemy.recent_staggers.saturating_add(1);
    enemy.stagger_resist_timer = 1.5;

    if mult > 0.0 {
        let base_stagger = if heavy { 0.42 } else { 0.22 };
        enemy.ai_state = EnemyAiState::Stagger;
        enemy.state_timer = base_stagger * mult;
    }
    (damage, false, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_a_all_four_biomes_chain_to_yanluo_victory() {
        let mut s = CombatSandbox::new(77);
        let _ = s.jump_to_biome(BiomeId::GhostMarket, RoomKind::Boss);
        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert!(s.facts.has_flag("cleared_biome_1"));
        assert_eq!(s.doors[0].reward, DoorReward::NextBiome);

        let _ = s.enter_door(0);
        assert_eq!(s.director.biome, BiomeId::BloodRiver);
        let _ = s.jump_to_biome(BiomeId::BloodRiver, RoomKind::Boss);
        assert_eq!(s.enemies[0].kind, EnemyKind::RiverGod);
        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert!(s.facts.has_flag("cleared_biome_2"));

        let _ = s.enter_door(0);
        assert_eq!(s.director.biome, BiomeId::WrongfulCity);
        let _ = s.jump_to_biome(BiomeId::WrongfulCity, RoomKind::Boss);
        assert_eq!(s.enemies[0].kind, EnemyKind::ZhongKuiBoss);
        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert!(s.facts.has_flag("cleared_biome_3"));

        let _ = s.enter_door(0);
        assert_eq!(s.director.biome, BiomeId::SenluoPalace);
        let _ = s.jump_to_biome(BiomeId::SenluoPalace, RoomKind::Boss);
        assert_eq!(s.enemies[0].kind, EnemyKind::YanluoBoss);
        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert_eq!(s.state_stack.flow, RunFlow::Settlement);
        assert!(s.settlement_victory);
        assert!(s.facts.has_flag("cleared_biome_4"));
    }

    #[test]
    fn route_b_all_four_biomes_chain_to_south_gate_victory() {
        let mut s = CombatSandbox::new(88);
        s.start_run_on_route(RouteId::HeavenGate);
        assert_eq!(s.director.biome, BiomeId::PaperVillage);

        let _ = s.jump_to_biome(BiomeId::PaperVillage, RoomKind::Boss);
        assert_eq!(s.enemies[0].kind, EnemyKind::PaperBrideBoss);
        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert!(s.facts.has_flag("cleared_heaven_1"));

        let _ = s.enter_door(0);
        assert_eq!(s.director.biome, BiomeId::ShuRoad);
        let _ = s.jump_to_biome(BiomeId::ShuRoad, RoomKind::Boss);
        assert_eq!(s.enemies[0].kind, EnemyKind::MistCraneBoss);
        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert!(s.facts.has_flag("cleared_heaven_2"));

        let _ = s.enter_door(0);
        assert_eq!(s.director.biome, BiomeId::RuinedYaochi);
        let _ = s.jump_to_biome(BiomeId::RuinedYaochi, RoomKind::Boss);
        assert_eq!(s.enemies[0].kind, EnemyKind::FallenImmortalBoss);
        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert!(s.facts.has_flag("cleared_heaven_3"));

        let _ = s.enter_door(0);
        assert_eq!(s.director.biome, BiomeId::SouthGate);
        let _ = s.jump_to_biome(BiomeId::SouthGate, RoomKind::Boss);
        assert_eq!(s.enemies[0].kind, EnemyKind::HeavenMarshalBoss);
        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert_eq!(s.state_stack.flow, RunFlow::Settlement);
        assert!(s.settlement_victory);
        assert!(s.facts.has_flag("cleared_heaven_4"));
    }

    #[test]
    fn zhongkui_special_pulls_enemy_and_applies_vulnerable() {
        let mut s = CombatSandbox::new(101);
        s.set_weapon_aspect(WeaponAspectId::JudgeBrushZhongKui);
        s.start_new_run();
        s.enemies.truncate(1);
        s.enemies[0].pos = s.player.pos + Vec2::new(220.0, 0.0);
        let initial_dist = s.enemies[0].pos.distance(s.player.pos);

        let _ = s.tick(FrameInput {
            special_pressed: true,
            aim_dir: Vec2::X,
            ..Default::default()
        });
        for _ in 0..10 {
            let _ = s.tick(FrameInput {
                aim_dir: Vec2::X,
                ..Default::default()
            });
        }
        assert!(s.enemies[0].pos.distance(s.player.pos) < initial_dist * 0.6);
        assert!(s.enemies[0].vulnerable_timer > 1.0);
    }

    #[test]
    fn nested_shop_to_draft_to_shop_works() {
        let mut s = CombatSandbox::new(42);
        s.coins = 100;
        let _ = s.jump_to_room_kind(RoomKind::Shop);
        assert_eq!(s.state_stack.flow, RunFlow::RoomShop);
        assert!(!s.state_stack.is_combat_paused());

        assert!(s.buy_shop_offer(0)); // 盲盒 -> 压栈 BoonDraft
        assert_eq!(s.state_stack.top_overlay(), Some(Overlay::BoonDraft));
        assert!(s.state_stack.is_combat_paused());

        assert!(s.pick_draft(0)); // 选完弹栈回商店
        assert_eq!(s.state_stack.top_overlay(), None);
        assert_eq!(s.state_stack.flow, RunFlow::RoomShop);
        assert_eq!(s.coins, 55);
    }

    #[test]
    fn wuchang_boss_death_records_world_facts() {
        let mut s = CombatSandbox::new(9);
        let _ = s.jump_to_room_kind(RoomKind::Boss);
        assert_eq!(s.enemies.len(), 2);

        s.player.hp = 0.0;
        let _ = s.tick(FrameInput::default());
        assert_eq!(s.state_stack.flow, RunFlow::Settlement);
        assert!(!s.settlement_victory);
        assert!(s.facts.has_flag("killed_by_boss_wuchang"));
    }

    #[test]
    fn metal_infusion_clamps_damage_to_30() {
        let mut s = CombatSandbox::new(3);
        let base_dmg = s.compute_damage(SourceKind::Proc, 12.0, 1, false, false);
        assert!((base_dmg - 12.0).abs() < 0.01);

        // 锐金破邪的前置是 3 道「其它」金系神敕（自身不计入）
        s.grant_boon_by_id("thunder_attack", BoonRarity::Common);
        s.grant_boon_by_id("thunder_special", BoonRarity::Common);
        s.grant_boon_by_id("thunder_cast", BoonRarity::Common);
        s.grant_boon_by_id("thunder_infusion", BoonRarity::Common);
        let clamped_dmg = s.compute_damage(SourceKind::Proc, 12.0, 1, false, false);
        assert!((clamped_dmg - 30.0).abs() < 0.01);
    }

    #[test]
    fn infusion_effects_recheck_prereq_after_core_slot_swap() {
        let mut s = CombatSandbox::new(6);
        s.start_new_run();
        // 四象太阴圆满：金(thunder_attack)/火(stove_omega_blast)/水(dragon_wall_slam)/木(wood_cast)
        for id in [
            "thunder_attack",
            "stove_omega_blast",
            "dragon_wall_slam",
            "wood_cast",
            "infusion_five_elements",
        ] {
            s.grant_boon_by_id(id, BoonRarity::Common);
        }
        let boosted = s.compute_damage(SourceKind::Primary, 100.0, 0, false, false);
        assert!((boosted - 135.0).abs() < 0.01, "四象齐备时应 1.35×，实际 {boosted}");

        // 用火系招式顶掉唯一金系核心槽：金属归零，前置跌破，1.35× 应随之失效
        s.grant_boon_by_id("stove_attack", BoonRarity::Common);
        assert!(!s.boons.element_counts().contains_key("metal"));
        let after = s.compute_damage(SourceKind::Primary, 100.0, 0, false, false);
        assert!(
            (after - 100.0).abs() < 0.01,
            "元素前置跌破后不应继续享受四象乘区，实际 {after}"
        );
    }

    #[test]
    fn metal_infusion_drops_when_metal_sources_are_swapped_out() {
        let mut s = CombatSandbox::new(12);
        s.start_new_run();
        for id in ["thunder_attack", "thunder_special", "thunder_cast", "thunder_infusion"] {
            s.grant_boon_by_id(id, BoonRarity::Common);
        }
        let before = s.compute_damage(SourceKind::Proc, 12.0, 1, false, false);
        assert!((before - 30.0).abs() < 0.01, "3 道金系核心在场时应钳制到 30，实际 {before}");

        // 顶掉一个金系核心槽 → 剩余金系（不含自身）只有 2 道，跌破阈值
        s.grant_boon_by_id("stove_attack", BoonRarity::Common);
        let after = s.compute_damage(SourceKind::Proc, 12.0, 1, false, false);
        assert!((after - 12.0).abs() < 0.01, "金属跌破 3 点后不应继续钳制，实际 {after}");
    }

    #[test]
    fn new_biome_first_room_grants_no_hidden_boon_draft() {
        for route in [RouteId::Underworld, RouteId::HeavenGate] {
            let mut s = CombatSandbox::new(7);
            s.start_run_on_route(route);
            assert_eq!(
                s.director.current_reward,
                DoorReward::NoReward,
                "{route:?} 首房不应携带默认神敕奖励"
            );

            s.enemies.clear();
            let evs = s.tick(FrameInput::default());
            assert!(!s.draft_pending, "{route:?} 首房清房后不应弹出三选一");
            assert!(s.state_stack.top_overlay().is_none());
            assert!(s.boons.owned.is_empty(), "{route:?} 首房不应白送神敕");
            assert!(s.doors_unlocked, "清房后仍应正常开门");
            assert!(evs.iter().any(|e| matches!(
                e,
                CombatEvent::RoomCleared { reward: DoorReward::NoReward, .. }
            )));
        }
    }

    #[test]
    fn entering_next_biome_does_not_reward_thunder() {
        let mut s = CombatSandbox::new(77);
        let _ = s.jump_to_biome(BiomeId::GhostMarket, RoomKind::Boss);
        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert_eq!(s.doors[0].reward, DoorReward::NextBiome);

        let _ = s.enter_door(0);
        assert_eq!(s.director.biome, BiomeId::BloodRiver);
        assert_eq!(s.director.current_reward, DoorReward::NoReward);

        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert!(!s.draft_pending, "进入新生态区后的首房不应弹出雷部三选一");
        assert!(s.boons.owned.is_empty());
    }

    #[test]
    fn finish_run_marks_run_save_dirty_for_cleanup() {
        // 阵亡结算：必须置脏 run 档，落盘层才会删除 save_run.ron
        let mut s = CombatSandbox::new(9);
        let _ = s.jump_to_room_kind(RoomKind::Combat);
        s.save_dirty_run = false;
        s.player.hp = 0.0;
        let _ = s.tick(FrameInput::default());
        assert_eq!(s.state_stack.flow, RunFlow::Settlement);
        assert!(!s.settlement_victory);
        assert!(s.save_dirty_run, "阵亡结算应置脏 run 档以便删除陈旧快照");

        // 通关结算同理
        let mut s = CombatSandbox::new(88);
        s.start_run_on_route(RouteId::HeavenGate);
        let _ = s.jump_to_biome(BiomeId::SouthGate, RoomKind::Boss);
        s.save_dirty_run = false;
        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert!(s.settlement_victory);
        assert_eq!(s.state_stack.flow, RunFlow::Settlement);
        assert!(s.save_dirty_run, "通关结算也应置脏 run 档");
    }

    #[test]
    fn thunder_fire_hall_duo_fires_lightning_in_fire_cast() {
        let mut s = CombatSandbox::new(5);
        s.start_new_run();
        s.enemies.truncate(1);
        s.enemies[0].pos = s.player.pos + Vec2::new(42.0, 0.0);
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
        assert!(saw_bolt);
    }

    #[test]
    fn boss_armor_break_triggers_partner_assist() {
        let mut s = CombatSandbox::new(13);
        let _ = s.jump_to_room_kind(RoomKind::Boss);
        let black_id = s.enemies.iter().find(|e| e.kind == EnemyKind::BlackGuard).unwrap().id;
        let mut evs = Vec::new();
        s.deal_damage_to_enemy(black_id, 200.0, Vec2::ZERO, true, HitElement::Thunder, 0, &mut evs);
        assert!(evs.iter().any(|e| matches!(e, CombatEvent::BossAssist { .. })));
        assert!(!s.projectiles.is_empty());
    }

    #[test]
    fn boss_enters_phase2_at_half_hp_and_fires_burst() {
        let mut s = CombatSandbox::new(42);
        s.start_new_run();
        let _ = s.jump_to_biome(BiomeId::SenluoPalace, RoomKind::Boss);
        assert_eq!(s.enemies[0].kind, EnemyKind::YanluoBoss);
        assert!(!s.enemies[0].phase2);
        s.enemies[0].hp = s.enemies[0].max_hp * 0.45;
        let evs = s.tick(FrameInput::default());
        assert!(s.enemies[0].phase2);
        assert!(evs.iter().any(|e| matches!(e, CombatEvent::BossAssist { label, .. } if *label == "二阶段 · 狂澜")));
        assert_eq!(s.projectiles.len(), 12);
    }

    #[test]
    fn wood_cast_drains_magick_from_trapped_enemies_and_binds_them() {
        let mut s = CombatSandbox::new(77);
        s.start_new_run();
        s.enemies.truncate(1);
        s.enemies[0].pos = s.player.pos + Vec2::new(42.0, 0.0);
        s.player.magick = 50.0;
        s.grant_boon_by_id("wood_cast", BoonRarity::Common);

        let evs = s.tick(FrameInput {
            cast_pressed: true,
            aim_dir: Vec2::X,
            ..Default::default()
        });
        assert!(evs.iter().any(|e| matches!(
            e,
            CombatEvent::CastPlaced { is_wood: true, .. }
        )));
        assert!(s.cast_zones.iter().any(|z| z.is_wood));

        let magick_before = s.player.magick;
        let mut saw_strong_bind = false;
        for _ in 0..30 {
            let _ = s.tick(FrameInput {
                aim_dir: Vec2::X,
                ..Default::default()
            });
            if s.enemies.iter().any(|e| e.slow_timer > 0.4) {
                saw_strong_bind = true;
            }
        }
        assert!(saw_strong_bind, "木阵内敌人应受到更强束缚（slow_timer > 0.4）");
        assert!(
            s.player.magick > magick_before,
            "木阵应持续从被困敌人吸取真炁（{magick_before} -> {}）",
            s.player.magick
        );
    }

    #[test]
    fn route_b_biomes_spawn_their_own_signature_minions() {
        let expectations = [
            (BiomeId::PaperVillage, EnemyKind::PaperEffigy),
            (BiomeId::ShuRoad, EnemyKind::MistCraneMinion),
            (BiomeId::RuinedYaochi, EnemyKind::PaperEffigy),
            (BiomeId::SouthGate, EnemyKind::HeavenGuard),
        ];
        for (biome, expected_light) in expectations {
            let mut s = CombatSandbox::new(2026);
            let _ = s.jump_to_biome(biome, RoomKind::Combat);
            assert!(
                s.enemies.iter().any(|e| e.kind == expected_light),
                "{biome:?} 应生成特色杂兵 {expected_light:?}，实际为 {:?}",
                s.enemies.iter().map(|e| e.kind).collect::<Vec<_>>()
            );
            assert!(
                s.enemies.iter().all(|e| e.kind.is_route_b_minion()),
                "{biome:?} 不应混入 Route A 杂兵"
            );
        }
    }

    #[test]
    fn route_a_biomes_still_spawn_legacy_minions() {
        for biome in [
            BiomeId::GhostMarket,
            BiomeId::BloodRiver,
            BiomeId::WrongfulCity,
            BiomeId::SenluoPalace,
        ] {
            let mut s = CombatSandbox::new(2026);
            let _ = s.jump_to_biome(biome, RoomKind::Combat);
            assert!(
                s.enemies.iter().all(|e| matches!(
                    e.kind,
                    EnemyKind::PaperGrunt | EnemyKind::BronzeYaksha
                )),
                "{biome:?} 应沿用 A 线杂兵"
            );
        }
    }

    #[test]
    fn shop_blind_boon_follows_current_route_pool() {
        let mut s = CombatSandbox::new(77);
        s.start_run_on_route(RouteId::HeavenGate);
        let _ = s.jump_to_biome(BiomeId::PaperVillage, RoomKind::Shop);
        s.coins = 100;
        assert!(s.buy_shop_offer(0));
        assert!(s.draft_pending);
        assert!(
            s.draft_options
                .iter()
                .all(|opt| !matches!(opt.boon.god.as_str(), "thunder" | "stove")),
            "B 线商店盲盒不应出现雷/火神敕"
        );
    }

    #[test]
    fn core_slot_replacement_caps_upgrade_at_epic() {
        let mut s = CombatSandbox::new(19);
        s.start_new_run();
        assert!(s.grant_boon_by_id("thunder_attack", BoonRarity::Epic));
        assert!(s.grant_boon_by_id("stove_attack", BoonRarity::Common));
        assert_eq!(
            s.boons.rarity_of("stove_attack"),
            Some(BoonRarity::Epic),
            "极品核心槽换神应止步极品，不应自动升至绝品"
        );
    }

    #[test]
    fn deal_damage_to_enemy_matches_compute_damage_trace() {
        let mut s = CombatSandbox::new(31);
        s.start_new_run();
        let _ = s.jump_to_biome(BiomeId::GhostMarket, RoomKind::Combat);
        assert!(s.grant_boon_by_id("duo_earth_water_mud", BoonRarity::Heroic));
        assert!(s.grant_boon_by_id("duo_earth_fire_magma", BoonRarity::Heroic));

        let id = s.enemies[0].id;
        s.enemies[0].vulnerable_timer = 2.0;
        s.enemies[0].slow_timer = 2.0;
        s.enemies[0].karma_fire_stacks = 3;

        // 普攻不应触发地火熔岩（仅特技与镇山大印生效）
        let primary_dmg = s.compute_damage_for_enemy(id, SourceKind::Primary, 100.0, 0, Some(false));
        let primary_trace = s.damage_logs.back().unwrap().total;
        assert!((primary_dmg - primary_trace).abs() < 0.01);
        assert!(
            !s.damage_logs
                .back()
                .unwrap()
                .steps
                .iter()
                .any(|st| st.label.contains("duo_earth_fire_magma"))
        );

        // 特技对业火+减速+易伤目标结算：Event.damage 必须严格等于 Trace total
        let special_dmg = s.compute_damage_for_enemy(id, SourceKind::Special, 100.0, 0, Some(false));
        let trace_total = s.damage_logs.back().unwrap().total;
        let mut evs = Vec::new();
        s.deal_damage_to_enemy(id, special_dmg, Vec2::ZERO, true, HitElement::Fire, 0, &mut evs);
        let hit_dmg = evs
            .iter()
            .find_map(|e| match e {
                CombatEvent::EnemyHit { damage, .. } => Some(*damage),
                _ => None,
            })
            .expect("应产生 EnemyHit 事件");
        assert!((hit_dmg - trace_total).abs() < 0.01);
        assert!(hit_dmg > primary_dmg);
    }

    #[test]
    fn killed_by_boss_flag_matches_biome() {
        let cases = [
            (BiomeId::GhostMarket, "killed_by_boss_wuchang"),
            (BiomeId::BloodRiver, "killed_by_boss_hebo"),
            (BiomeId::PaperVillage, "killed_by_boss_paper_bride"),
            (BiomeId::SouthGate, "killed_by_boss_heaven_marshal"),
        ];
        for (biome, expected_flag) in cases {
            let mut s = CombatSandbox::new(55);
            s.start_new_run();
            let _ = s.jump_to_biome(biome, RoomKind::Boss);
            s.finish_run(false);
            assert!(
                s.facts.has_flag(expected_flag),
                "{biome:?} Boss 战败应记录 {expected_flag}"
            );
            if biome != BiomeId::GhostMarket {
                assert!(!s.facts.has_flag("killed_by_boss_wuchang"));
            }
        }
    }

    #[test]
    fn reroll_draft_ignores_when_not_in_boon_draft_overlay() {
        let mut s = CombatSandbox::new(88);
        s.start_new_run();
        s.open_hex_tree();
        let before = s.rerolls_left;
        s.reroll_draft();
        assert_eq!(s.rerolls_left, before);
        assert_eq!(s.state_stack.top_overlay(), Some(Overlay::HexTree));
    }

    #[test]
    fn hold_attack_charges_omega_without_normal_attack() {
        let mut s = CombatSandbox::new(11);
        s.start_new_run();
        let _ = s.jump_to_biome(BiomeId::GhostMarket, RoomKind::Combat);
        // 站立按下并持续按住普攻 30 帧（0.50s > 0.42s 阈值）
        for i in 0..30 {
            let _ = s.tick(FrameInput {
                attack_pressed: i == 0,
                attack_held: true,
                ..Default::default()
            });
            assert!(
                s.player.action.is_none(),
                "站立长按蓄力第 {i} 帧不应先打出普通普攻"
            );
        }
        assert!(s.player.charge_time >= CombatSandbox::CHARGE_THRESHOLD);
        // 松手立即释放 OmegaAttack
        let _ = s.tick(FrameInput::default());
        assert_eq!(
            s.player.action.as_ref().map(|a| a.kind),
            Some(ActionKind::OmegaAttack)
        );
    }

    #[test]
    fn short_tap_attack_fires_normal_attack_on_release() {
        let mut s = CombatSandbox::new(12);
        s.start_new_run();
        let _ = s.jump_to_biome(BiomeId::GhostMarket, RoomKind::Combat);
        for i in 0..3 {
            let _ = s.tick(FrameInput {
                attack_pressed: i == 0,
                attack_held: true,
                ..Default::default()
            });
        }
        // 未达阈值松手 -> 补发普通 Attack1
        let _ = s.tick(FrameInput::default());
        assert_eq!(
            s.player.action.as_ref().map(|a| a.kind),
            Some(ActionKind::Attack1)
        );
    }

    #[test]
    fn hex_seal_runs_through_action_frames_with_startup() {
        let mut s = CombatSandbox::new(23);
        s.start_new_run();
        let _ = s.jump_to_biome(BiomeId::GhostMarket, RoomKind::Combat);
        s.player.hex_charge = s.player.hex_max_charge;

        let ev0 = s.tick(FrameInput {
            hex_pressed: true,
            ..Default::default()
        });
        assert_eq!(s.player.action.as_ref().map(|a| a.kind), Some(ActionKind::Hex));
        assert!(
            !ev0.iter().any(|e| matches!(e, CombatEvent::HexCast { .. })),
            "镇山大印前摇期间不应瞬发结算"
        );

        let mut cast_seen = false;
        for _ in 0..10 {
            let evs = s.tick(FrameInput::default());
            if evs.iter().any(|e| matches!(e, CombatEvent::HexCast { .. })) {
                cast_seen = true;
                break;
            }
        }
        assert!(cast_seen, "镇山大印进入 Active 帧后应触发 HexCast");
    }

    #[test]
    fn unarmored_stagger_diminishes_and_boss_resists_light_stagger() {
        let mut s = CombatSandbox::new(29);
        s.start_new_run();
        let _ = s.jump_to_biome(BiomeId::GhostMarket, RoomKind::Combat);
        let grunt = s
            .enemies
            .iter_mut()
            .find(|e| e.armor.is_none())
            .expect("应有无甲小怪");
        grunt.hp = 500.0;
        let _ = apply_damage(grunt, 10.0, Vec2::ZERO, false);
        let t1 = grunt.state_timer;
        let _ = apply_damage(grunt, 10.0, Vec2::ZERO, false);
        let t2 = grunt.state_timer;
        let _ = apply_damage(grunt, 10.0, Vec2::ZERO, false);
        let t3 = grunt.state_timer;
        assert!(t1 > t2 && t2 > t3, "连续受击硬直时间应递减");

        // 第 4 次进入短暂霸体，不打断 Chase
        grunt.ai_state = EnemyAiState::Chase;
        let _ = apply_damage(grunt, 10.0, Vec2::ZERO, false);
        assert_eq!(grunt.ai_state, EnemyAiState::Chase);

        // Boss 无甲时轻击也不打断
        let _ = s.jump_to_biome(BiomeId::SenluoPalace, RoomKind::Boss);
        let boss = &mut s.enemies[0];
        boss.armor = None;
        boss.ai_state = EnemyAiState::Chase;
        let _ = apply_damage(boss, 15.0, Vec2::ZERO, false);
        assert_eq!(boss.ai_state, EnemyAiState::Chase);
    }

    #[test]
    fn run_save_v3_restores_magick_hex_charge_and_room_id() {
        let mut s = CombatSandbox::new(66);
        s.start_run_on_route(RouteId::HeavenGate);
        let _ = s.jump_to_biome(BiomeId::ShuRoad, RoomKind::Combat);
        let expected_room = s.current_room.id.clone();
        s.player.magick = 37.5;
        s.player.hex_charge = 64.0;
        let snap = s.to_run_save();

        let mut restored = CombatSandbox::new(1);
        restored.apply_run_save(snap);
        assert_eq!(restored.current_room.id, expected_room);
        assert!((restored.player.magick - 37.5).abs() < 0.01);
        assert!((restored.player.hex_charge - 64.0).abs() < 0.01);
    }

    #[test]
    fn finish_run_awards_merit_with_oath_bonus_and_expands_arcana() {
        let mut s = CombatSandbox::new(71);
        s.meta_settings.oath_hard_armor = true;
        s.start_new_run();
        s.kills = 10;
        s.finish_run(true);
        // base = 10*4 + 1*10 + 120 = 170; * 1.5 = 255
        assert_eq!(s.meta_settings.merit, 255);
        let old_cap = s.arcana_board.capacity;
        assert!(s.expand_arcana_capacity());
        assert_eq!(s.arcana_board.capacity, old_cap + 1);
        assert_eq!(s.meta_settings.merit, 255 - MetaSettings::ARCANA_EXPAND_COST);
    }

    #[test]
    fn steer_around_obstacles_deflects_away_from_blocking_pillar() {
        let obs = vec![ObstacleRect {
            center: Vec2::new(40.0, 0.0),
            half_size: Vec2::new(24.0, 24.0),
        }];
        let steered = steer_around_obstacles(Vec2::ZERO, 18.0, Vec2::X, &obs);
        assert!(steered.y.abs() > 0.5, "前方有柱子时应切向偏转绕行: {steered:?}");
    }

    #[test]
    fn dash_strike_cancels_dash_and_consumes_multi_dash_charge() {
        let mut s = CombatSandbox::new(101);
        s.start_new_run();
        let initial_charges = s.player.dash_charges;
        assert_eq!(initial_charges, 2);

        // 发起冲刺
        let _ = s.tick(FrameInput {
            dash_pressed: true,
            move_dir: Vec2::X,
            aim_dir: Vec2::X,
            ..Default::default()
        });
        assert_eq!(s.player.action.as_ref().map(|a| a.kind), Some(ActionKind::Dash));
        assert_eq!(s.player.dash_charges, 1);

        // 冲刺第 3 帧后输入普攻，取消冲刺进入 DashStrike
        for _ in 0..3 {
            let _ = s.tick(FrameInput {
                aim_dir: Vec2::X,
                ..Default::default()
            });
        }
        let _ = s.tick(FrameInput {
            attack_pressed: true,
            aim_dir: Vec2::X,
            ..Default::default()
        });
        assert_eq!(
            s.player.action.as_ref().map(|a| a.kind),
            Some(ActionKind::DashStrike),
            "冲刺期间按普攻应触发哈迪斯冲刺斩"
        );
    }

    #[test]
    fn backstab_grants_50_pct_and_115_pct_with_hammer() {
        let mut s = CombatSandbox::new(102);
        s.start_new_run();
        s.enemies.truncate(1);
        s.enemies[0].armor = None;
        s.enemies[0].hp = 500.0;
        s.enemies[0].pos = Vec2::new(40.0, 0.0);
        // 敌人背对玩家（面向 +X），玩家在其身后（-X 处）向 +X 攻击 -> 背刺
        s.enemies[0].facing = Vec2::X;
        s.player.pos = Vec2::new(0.0, 0.0);

        let front = s.compute_damage_for_enemy_ext(
            s.enemies[0].id,
            SourceKind::Primary,
            40.0,
            0,
            Some(false),
            false,
            false,
        ).0;
        let back = s.compute_damage_for_enemy_ext(
            s.enemies[0].id,
            SourceKind::Primary,
            40.0,
            0,
            Some(false),
            true,
            false,
        ).0;
        assert!((back / front - 1.50).abs() < 0.02, "基础背刺应为 1.50×，实际 {}", back / front);

        s.hammers.push(WeaponHammerId::RuthlessBackstab);
        let hammer_back = s.compute_damage_for_enemy_ext(
            s.enemies[0].id,
            SourceKind::Primary,
            40.0,
            0,
            Some(false),
            true,
            false,
        ).0;
        assert!(
            (hammer_back / front - 2.15).abs() < 0.02,
            "持有背刺绝杀神锤应为 2.15×，实际 {}",
            hammer_back / front
        );
    }

    #[test]
    fn wall_slam_triggers_bonus_damage_and_event() {
        let mut s = CombatSandbox::new(103);
        s.start_new_run();
        s.enemies.truncate(1);
        s.enemies[0].armor = None;
        s.enemies[0].hp = 300.0;
        s.enemies[0].pos = Vec2::new(ARENA_HALF_W - 10.0, 0.0);
        s.enemies[0].vel = Vec2::new(420.0, 0.0);
        let hp_before = s.enemies[0].hp;

        let evs = s.tick(FrameInput::default());
        assert!(
            evs.iter().any(|e| matches!(e, CombatEvent::WallSlam { .. })),
            "敌人高速撞墙应触发 WallSlam 事件"
        );
        assert!(s.enemies[0].hp < hp_before, "撞墙应造成额外追伤");
    }

    #[test]
    fn death_defiance_revives_player_and_clears_nearby_bullets() {
        let mut s = CombatSandbox::new(104);
        s.start_new_run();
        let start_dd = s.player.death_defiances;
        assert!(start_dd >= 1);
        s.projectiles.push(Projectile {
            pos: s.player.pos + Vec2::new(50.0, 0.0),
            vel: Vec2::ZERO,
            radius: 10.0,
            damage: 10.0,
            life: 2.0,
        });
        s.player.hp = 0.0;

        let evs = s.tick(FrameInput::default());
        assert_ne!(s.state_stack.flow, RunFlow::Settlement);
        assert_eq!(s.player.death_defiances, start_dd - 1);
        assert!((s.player.hp - s.player.max_hp * 0.5).abs() < 0.1);
        assert!(s.projectiles.is_empty(), "逆天改命应震散近身弹幕");
        assert!(evs.iter().any(|e| matches!(
            e,
            CombatEvent::DeathDefiance { remaining, .. } if *remaining == start_dd - 1
        )));
    }

    #[test]
    fn omega_cast_roots_non_boss_and_detonates() {
        let mut s = CombatSandbox::new(105);
        s.start_new_run();
        s.enemies.truncate(1);
        s.enemies[0].armor = None;
        s.enemies[0].hp = 400.0;
        s.enemies[0].pos = s.player.pos + Vec2::new(46.0, 0.0);
        let hp_before = s.enemies[0].hp;

        // 长按法阵 30 帧蓄满 Ω 法阵并松手释放
        for i in 0..30 {
            let _ = s.tick(FrameInput {
                cast_pressed: i == 0,
                cast_held: true,
                aim_dir: Vec2::X,
                ..Default::default()
            });
        }
        let evs = s.tick(FrameInput {
            aim_dir: Vec2::X,
            ..Default::default()
        });
        assert!(
            evs.iter().any(|e| matches!(e, CombatEvent::CastPlaced { is_omega: true, .. })),
            "长按法阵松手应释放 Ω 法阵"
        );

        let mut saw_detonate = false;
        let mut saw_snare = false;
        for _ in 0..145 {
            let tick_evs = s.tick(FrameInput::default());
            if s.enemies.iter().any(|e| e.snare_timer > 0.0) {
                saw_snare = true;
            }
            if tick_evs.iter().any(|e| matches!(e, CombatEvent::OmegaCastDetonate { .. })) {
                saw_detonate = true;
                break;
            }
        }
        assert!(saw_snare, "法阵内非 Boss 敌人应被束缚定身");
        assert!(saw_detonate, "Ω 法阵结束前应引爆");
        assert!(s.enemies[0].hp < hp_before - 50.0);
    }

    #[test]
    fn physical_room_pickup_unlocks_doors_and_applies_hammer_pom_heart() {
        let mut s = CombatSandbox::new(106);
        s.start_new_run();
        s.grant_boon_by_id("thunder_attack", BoonRarity::Common);
        assert_eq!(s.boons.level_of("thunder_attack"), 1);

        // 模拟房间奖励为灵石淬炼（石榴）
        s.director.current_reward = DoorReward::PomOfPower;
        s.pending_waves.clear();
        s.pending_spawns.clear();
        s.enemies.clear();
        let _ = s.tick(FrameInput::default());
        assert!(s.pending_pickup.is_some(), "清房应掉落实体奖励物");
        assert!(!s.doors_unlocked, "拾取奖励前出口门应保持锁定");

        // 靠近奖励并交互拾取
        s.player.pos = s.pending_pickup.as_ref().unwrap().pos;
        let _ = s.interact(false);
        assert!(s.doors_unlocked, "拾取奖励后应解锁出口门");
        assert!(s.pom_pending);
        assert!(s.pick_pom_upgrade(0));
        assert_eq!(s.boons.level_of("thunder_attack"), 2);

        // 欧冶神锤与续命桃核
        let old_max_hp = s.player.max_hp;
        s.pending_pickup = Some(RoomPickup {
            pos: s.player.pos,
            reward: DoorReward::CentaurHeart,
        });
        assert!(s.claim_pending_pickup());
        assert!((s.player.max_hp - (old_max_hp + 25.0)).abs() < 0.01);

        s.open_hammer_draft();
        assert_eq!(s.hammer_options.len(), 3);
        assert!(s.pick_hammer(0));
        assert_eq!(s.hammers.len(), 1);
    }

    #[test]
    fn walkable_hub_has_immortal_training_dummy_and_tracks_dps() {
        let mut s = CombatSandbox::new(107);
        assert_eq!(s.state_stack.flow, RunFlow::Hub);
        assert!(s.enemies.iter().any(|e| e.kind == EnemyKind::TrainingDummy));

        let dummy_pos = s.enemies[0].pos;
        s.player.pos = dummy_pos - Vec2::new(40.0, 0.0);
        let _ = s.tick(FrameInput {
            attack_pressed: true,
            aim_dir: Vec2::X,
            ..Default::default()
        });
        for _ in 0..15 {
            let _ = s.tick(FrameInput {
                aim_dir: Vec2::X,
                ..Default::default()
            });
        }
        assert!(s.dummy_dps > 0.0, "攻击演武坪练功木桩应实时统计 DPS");
        assert_eq!(
            s.enemies.iter().filter(|e| e.kind == EnemyKind::TrainingDummy).count(),
            1,
            "木桩应永生不被清理"
        );
    }
}
