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
    /// 冲刺攻击（Dash-Strike）：略宽、偏快、自带突进余势
    fn dash_strike(&self) -> StrikeSpec {
        let a1 = self.attack1();
        StrikeSpec {
            range: a1.range + 22.0,
            min_dot: (a1.min_dot - 0.25).max(-0.5),
            base_damage: a1.base_damage * 1.18,
            knockback: a1.knockback * 0.85,
            heavy: false,
        }
    }
}

/// 欧冶神锤（对标哈迪斯「代达罗斯之锤」）：单局内改变武器招式形态与打法节奏
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeaponHammerId {
    /// 疾影双斩：冲刺攻击伤害 +65%，攻击范围 +34
    SwiftDashStrike,
    /// 裂空墨浪：第三段重击与冲刺攻击额外挥出一道穿透全场的墨刃剑气
    InkWaveFinisher,
    /// 回风连诀：特技范围 +35%，命中后额外追击一次 55% 回响斩
    TwinSpecial,
    /// 背刺绝杀：背刺增伤由 +50% 跃升至 +115%
    RuthlessBackstab,
    /// 蓄势破甲：Ω 蓄力速度 +40%，对护甲额外 +55% 破甲伤
    RapidOmega,
    /// 行云流水：冲刺充能上限 +1（可连续三段闪避），充能冷却 -25%
    PhantomStep,
}

impl WeaponHammerId {
    pub const ALL: &'static [WeaponHammerId] = &[
        WeaponHammerId::SwiftDashStrike,
        WeaponHammerId::InkWaveFinisher,
        WeaponHammerId::TwinSpecial,
        WeaponHammerId::RuthlessBackstab,
        WeaponHammerId::RapidOmega,
        WeaponHammerId::PhantomStep,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            WeaponHammerId::SwiftDashStrike => "疾影双斩",
            WeaponHammerId::InkWaveFinisher => "裂空墨浪",
            WeaponHammerId::TwinSpecial => "回风连诀",
            WeaponHammerId::RuthlessBackstab => "背刺绝杀",
            WeaponHammerId::RapidOmega => "蓄势破甲",
            WeaponHammerId::PhantomStep => "行云流水",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            WeaponHammerId::SwiftDashStrike => "冲刺斩",
            WeaponHammerId::InkWaveFinisher => "剑气波",
            WeaponHammerId::TwinSpecial => "连诀",
            WeaponHammerId::RuthlessBackstab => "背刺",
            WeaponHammerId::RapidOmega => "Ω破甲",
            WeaponHammerId::PhantomStep => "三段闪",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            WeaponHammerId::SwiftDashStrike => "冲刺攻击（Dash-Strike）伤害 +65%，斩击范围扩大 34px",
            WeaponHammerId::InkWaveFinisher => "普攻第三段与冲刺攻击释放穿透全场的墨刃剑气波",
            WeaponHammerId::TwinSpecial => "特技范围 +35%，命中敌人后追加一次 55% 回响连斩",
            WeaponHammerId::RuthlessBackstab => "从敌人背后攻击时，背刺伤害倍率由 +50% 提升至 +115%",
            WeaponHammerId::RapidOmega => "Ω 蓄力速度提升 40%，且 Ω 招式对护甲伤害额外 +55%",
            WeaponHammerId::PhantomStep => "闪避充能上限 +1（支持连续三段冲刺），闪避回复提速 25%",
        }
    }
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
