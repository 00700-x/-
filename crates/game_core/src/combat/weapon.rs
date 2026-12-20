use serde::{Deserialize, Serialize};

/// 武器与器灵形态 ID（遵循 80/20 原则：基础参数数据化，破格机制用 Rust Trait 实现）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum WeaponAspectId {
    /// 判官笔 · 崔府君形态（默认：墨迹延长、墨汁溅射强化）
    #[default]
    JudgeBrushCui,
    /// 判官笔 · 钟馗形态（特技改写为抓鬼铜钱锁链：拉扯远处敌人并施加易伤）
    JudgeBrushZhongKui,
    /// 玄铁折扇 / 镇魂伞（宽幅扇形气浪、阵地旋切）
    IronFan,
    /// 勾魂双锁 / 无常刃（极速双持连砍、高机动突进）
    SoulChains,
}

impl WeaponAspectId {
    pub const ALL: &'static [WeaponAspectId] = &[
        WeaponAspectId::JudgeBrushCui,
        WeaponAspectId::JudgeBrushZhongKui,
        WeaponAspectId::IronFan,
        WeaponAspectId::SoulChains,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            WeaponAspectId::JudgeBrushCui => "判官笔 · 崔府君",
            WeaponAspectId::JudgeBrushZhongKui => "判官笔 · 钟馗（锁链）",
            WeaponAspectId::IronFan => "玄铁折扇 · 镇魂伞",
            WeaponAspectId::SoulChains => "勾魂双锁 · 无常刃",
        }
    }

    pub fn fact_flag(self) -> &'static str {
        match self {
            WeaponAspectId::JudgeBrushCui | WeaponAspectId::JudgeBrushZhongKui => {
                "equipped_weapon:judge_brush"
            }
            WeaponAspectId::IronFan => "equipped_weapon:iron_fan",
            WeaponAspectId::SoulChains => "equipped_weapon:soul_chains",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            WeaponAspectId::JudgeBrushCui => "滞留墨迹延至 6s，特技「墨刃穿刺」触发溅射 +40%",
            WeaponAspectId::JudgeBrushZhongKui => "特技改写为铜钱锁链：将远处敌人拽至身前并施加 4s 易伤",
            WeaponAspectId::IronFan => "宽幅扇形气浪（超远距离），特技周身旋切击退",
            WeaponAspectId::SoulChains => "极速高伤连砍，特技附带高速突进位移",
        }
    }
}

/// 单段攻击的几何与数值规格
#[derive(Debug, Clone, Copy)]
pub struct StrikeSpec {
    pub range: f32,
    pub min_dot: f32,
    pub base_damage: f32,
    pub knockback: f32,
    pub heavy: bool,
}

/// 破格特技机制（由 Rust Trait 返回，驱动 CombatSandbox）
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpecialTraitEffect {
    /// 崔府君：触发墨迹溅射（参数为溅射基础伤害）
    InkSplash(f32),
    /// 钟馗：将敌人拉至身前并施加易伤秒数
    PullChainAndVulnerable { vuln_secs: f32 },
    /// 镇魂伞：大范围强力击退
    FanSweep,
    /// 勾魂双锁：高速突进贴脸
    ChainBlink,
}

/// 20% 破格机制策略 Trait
pub trait WeaponBehavior: Send + Sync {
    fn id(&self) -> WeaponAspectId;
    fn ink_puddle_duration(&self) -> f32 {
        4.0
    }
    fn special_lunge_speed(&self) -> f32 {
        110.0
    }
    fn special_effect(&self) -> SpecialTraitEffect;
    fn attack1(&self) -> StrikeSpec;
    fn attack2(&self) -> StrikeSpec;
    fn attack3(&self) -> StrikeSpec;
    fn special(&self) -> StrikeSpec;
}

pub struct CuiBrushBehavior;
impl WeaponBehavior for CuiBrushBehavior {
    fn id(&self) -> WeaponAspectId {
        WeaponAspectId::JudgeBrushCui
    }
    fn ink_puddle_duration(&self) -> f32 {
        6.0
    }
    fn special_effect(&self) -> SpecialTraitEffect {
        SpecialTraitEffect::InkSplash(22.4) // 基础 16 * 1.4
    }
    fn attack1(&self) -> StrikeSpec {
        StrikeSpec { range: 98.0, min_dot: 0.20, base_damage: 20.0, knockback: 200.0, heavy: false }
    }
    fn attack2(&self) -> StrikeSpec {
        StrikeSpec { range: 104.0, min_dot: 0.15, base_damage: 23.0, knockback: 220.0, heavy: false }
    }
    fn attack3(&self) -> StrikeSpec {
        StrikeSpec { range: 128.0, min_dot: -0.05, base_damage: 42.0, knockback: 360.0, heavy: true }
    }
    fn special(&self) -> StrikeSpec {
        StrikeSpec { range: 165.0, min_dot: 0.25, base_damage: 28.0, knockback: 240.0, heavy: false }
    }
}

pub struct ZhongKuiBrushBehavior;
impl WeaponBehavior for ZhongKuiBrushBehavior {
    fn id(&self) -> WeaponAspectId {
        WeaponAspectId::JudgeBrushZhongKui
    }
    fn special_effect(&self) -> SpecialTraitEffect {
        SpecialTraitEffect::PullChainAndVulnerable { vuln_secs: 4.0 }
    }
    fn attack1(&self) -> StrikeSpec {
        StrikeSpec { range: 98.0, min_dot: 0.20, base_damage: 22.0, knockback: 180.0, heavy: false }
    }
    fn attack2(&self) -> StrikeSpec {
        StrikeSpec { range: 104.0, min_dot: 0.15, base_damage: 25.0, knockback: 200.0, heavy: false }
    }
    fn attack3(&self) -> StrikeSpec {
        StrikeSpec { range: 132.0, min_dot: -0.05, base_damage: 46.0, knockback: 340.0, heavy: true }
    }
    fn special(&self) -> StrikeSpec {
        // 铜钱锁链超远距离抓取
        StrikeSpec { range: 285.0, min_dot: 0.45, base_damage: 24.0, knockback: 0.0, heavy: true }
    }
}

pub struct IronFanBehavior;
impl WeaponBehavior for IronFanBehavior {
    fn id(&self) -> WeaponAspectId {
        WeaponAspectId::IronFan
    }
    fn special_lunge_speed(&self) -> f32 {
        40.0
    }
    fn special_effect(&self) -> SpecialTraitEffect {
        SpecialTraitEffect::FanSweep
    }
    fn attack1(&self) -> StrikeSpec {
        StrikeSpec { range: 142.0, min_dot: -0.10, base_damage: 18.0, knockback: 260.0, heavy: false }
    }
    fn attack2(&self) -> StrikeSpec {
        StrikeSpec { range: 148.0, min_dot: -0.15, base_damage: 21.0, knockback: 280.0, heavy: false }
    }
    fn attack3(&self) -> StrikeSpec {
        StrikeSpec { range: 162.0, min_dot: -0.35, base_damage: 36.0, knockback: 420.0, heavy: true }
    }
    fn special(&self) -> StrikeSpec {
        StrikeSpec { range: 155.0, min_dot: -1.0, base_damage: 32.0, knockback: 440.0, heavy: true }
    }
}

pub struct SoulChainsBehavior;
impl WeaponBehavior for SoulChainsBehavior {
    fn id(&self) -> WeaponAspectId {
        WeaponAspectId::SoulChains
    }
    fn special_lunge_speed(&self) -> f32 {
        560.0 // 高速突进贴脸
    }
    fn special_effect(&self) -> SpecialTraitEffect {
        SpecialTraitEffect::ChainBlink
    }
    fn attack1(&self) -> StrikeSpec {
        StrikeSpec { range: 86.0, min_dot: 0.10, base_damage: 24.0, knockback: 120.0, heavy: false }
    }
    fn attack2(&self) -> StrikeSpec {
        StrikeSpec { range: 88.0, min_dot: 0.05, base_damage: 27.0, knockback: 130.0, heavy: false }
    }
    fn attack3(&self) -> StrikeSpec {
        StrikeSpec { range: 102.0, min_dot: -0.25, base_damage: 48.0, knockback: 240.0, heavy: true }
    }
    fn special(&self) -> StrikeSpec {
        StrikeSpec { range: 130.0, min_dot: 0.10, base_damage: 36.0, knockback: 210.0, heavy: true }
    }
}

pub fn behavior_for(id: WeaponAspectId) -> &'static dyn WeaponBehavior {
    match id {
        WeaponAspectId::JudgeBrushCui => &CuiBrushBehavior,
        WeaponAspectId::JudgeBrushZhongKui => &ZhongKuiBrushBehavior,
        WeaponAspectId::IronFan => &IronFanBehavior,
        WeaponAspectId::SoulChains => &SoulChainsBehavior,
    }
}
