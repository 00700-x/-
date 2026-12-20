use serde::{Deserialize, Serialize};

/// 伤害来源类型：防止派生伤害无限递归
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SourceKind {
    Primary,
    Special,
    Omega,
    Cast,
    Sprint,
    Hex,
    Proc,
}

/// 严格五阶段结算顺序
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DamagePhase {
    Base = 0,
    Additive = 1,
    Multiplicative = 2,
    FinalModify = 3,
    Clamp = 4,
}

/// 伤害溯源记录（用于 Debug 台 Trace 面板）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DamageTraceStep {
    pub phase: DamagePhase,
    pub label: String,
    pub before: f32,
    pub after: f32,
}

/// 伤害结算上下文
#[derive(Debug, Clone)]
pub struct DamageContext {
    pub source_kind: SourceKind,
    pub trigger_depth: u8,
    pub base_damage: f32,
    pub current_damage: f32,
    pub additive_bonus: f32,
    pub multiplicative: f32,
    pub final_mult: f32,
    pub min_damage: f32,
    pub max_damage: f32,
    pub is_crit: bool,
    pub target_armored: bool,
    pub target_in_cast: bool,
    pub trace: Vec<DamageTraceStep>,
}

impl DamageContext {
    pub const MAX_TRIGGER_DEPTH: u8 = 3;

    pub fn new(source_kind: SourceKind, base_damage: f32, trigger_depth: u8) -> Self {
        Self {
            source_kind,
            trigger_depth,
            base_damage,
            current_damage: base_damage,
            additive_bonus: 0.0,
            multiplicative: 1.0,
            final_mult: 1.0,
            min_damage: 1.0,
            max_damage: 9999.0,
            is_crit: false,
            target_armored: false,
            target_in_cast: false,
            trace: Vec::new(),
        }
    }

    /// 是否超过最大派生递归深度
    pub fn exceeds_depth(&self) -> bool {
        self.trigger_depth > Self::MAX_TRIGGER_DEPTH
    }

    pub fn record(&mut self, phase: DamagePhase, label: impl Into<String>, before: f32, after: f32) {
        self.trace.push(DamageTraceStep {
            phase,
            label: label.into(),
            before,
            after,
        });
    }
}
