use serde::{Deserialize, Serialize};

/// 动作输入类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActionInput {
    Attack,
    Special,
    Cast,
    Dash,
    OmegaAttack,
    OmegaSpecial,
}

/// 预输入缓冲（100~150ms，60Hz 下约 8~9 帧）
#[derive(Debug, Clone, Default)]
pub struct InputBuffer {
    pub pending: Option<(ActionInput, u8)>,
}

impl InputBuffer {
    pub const DEFAULT_FRAMES: u8 = 8; // 8 / 60s ≈ 133ms

    pub fn push(&mut self, input: ActionInput, frames: u8) {
        self.pending = Some((input, frames));
    }

    pub fn tick(&mut self) {
        if let Some((_, left)) = &mut self.pending {
            *left = left.saturating_sub(1);
            if *left == 0 {
                self.pending = None;
            }
        }
    }

    /// 仅当当前动作进入可取消窗口时，才消费缓冲输入
    pub fn consume_if_allowed<F: FnOnce(ActionInput) -> bool>(
        &mut self,
        can_cancel: F,
    ) -> Option<ActionInput> {
        let (input, _) = self.pending?;
        if can_cancel(input) {
            self.pending = None;
            Some(input)
        } else {
            None
        }
    }
}

/// 动作类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActionKind {
    Attack1,
    Attack2,
    Attack3,
    Special,
    Cast,
    Dash,
    OmegaAttack,
    OmegaSpecial,
}

/// 动作阶段
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionPhase {
    Startup,
    Active,
    Recovery,
}

/// 单个动作的 60Hz 帧数配置
#[derive(Debug, Clone, Copy)]
pub struct ActionFrameData {
    pub startup: u16,
    pub active: u16,
    pub recovery: u16,
    /// 可被闪避取消的起始帧（从动作开始计数）
    pub dash_cancel_from: u16,
    /// 可被下一段攻击/特技取消的起始帧
    pub combo_cancel_from: u16,
    /// 无敌帧区间 [start, end)
    pub iframe_range: Option<(u16, u16)>,
}

impl ActionFrameData {
    pub fn total(&self) -> u16 {
        self.startup + self.active + self.recovery
    }

    pub fn phase_at(&self, frame: u16) -> ActionPhase {
        if frame < self.startup {
            ActionPhase::Startup
        } else if frame < self.startup + self.active {
            ActionPhase::Active
        } else {
            ActionPhase::Recovery
        }
    }

    pub fn is_iframe(&self, frame: u16) -> bool {
        matches!(self.iframe_range, Some((s, e)) if frame >= s && frame < e)
    }

    pub fn for_kind(kind: ActionKind) -> Self {
        match kind {
            ActionKind::Attack1 => Self {
                startup: 4,
                active: 5,
                recovery: 11,
                dash_cancel_from: 5,
                combo_cancel_from: 10,
                iframe_range: None,
            },
            ActionKind::Attack2 => Self {
                startup: 4,
                active: 5,
                recovery: 12,
                dash_cancel_from: 5,
                combo_cancel_from: 11,
                iframe_range: None,
            },
            ActionKind::Attack3 => Self {
                startup: 7,
                active: 7,
                recovery: 16,
                dash_cancel_from: 9,
                combo_cancel_from: 20,
                iframe_range: None,
            },
            ActionKind::Special => Self {
                startup: 6,
                active: 8,
                recovery: 14,
                dash_cancel_from: 8,
                combo_cancel_from: 18,
                iframe_range: None,
            },
            ActionKind::Cast => Self {
                startup: 4,
                active: 4,
                recovery: 10,
                dash_cancel_from: 5,
                combo_cancel_from: 11,
                iframe_range: None,
            },
            ActionKind::Dash => Self {
                startup: 0,
                active: 11,
                recovery: 4,
                dash_cancel_from: 15,
                combo_cancel_from: 9,
                iframe_range: Some((0, 12)), // 约 200ms 无敌帧
            },
            ActionKind::OmegaAttack => Self {
                startup: 4,
                active: 10,
                recovery: 16,
                dash_cancel_from: 10,
                combo_cancel_from: 20,
                iframe_range: Some((0, 6)),
            },
            ActionKind::OmegaSpecial => Self {
                startup: 5,
                active: 12,
                recovery: 16,
                dash_cancel_from: 12,
                combo_cancel_from: 22,
                iframe_range: None,
            },
        }
    }
}

/// 动作取消矩阵：判定在当前动作第 `frame` 帧，是否允许被 `next` 取消
pub fn can_cancel(current: ActionKind, frame: u16, next: ActionInput) -> bool {
    let data = ActionFrameData::for_kind(current);
    match next {
        ActionInput::Dash => frame >= data.dash_cancel_from,
        ActionInput::Attack | ActionInput::Special | ActionInput::Cast => {
            frame >= data.combo_cancel_from
        }
        ActionInput::OmegaAttack | ActionInput::OmegaSpecial => frame >= data.combo_cancel_from,
    }
}

/// 根据当前连招索引选择下一个普攻动作
pub fn next_combo_attack(combo_step: u8) -> (ActionKind, u8) {
    match combo_step {
        0 => (ActionKind::Attack1, 1),
        1 => (ActionKind::Attack2, 2),
        _ => (ActionKind::Attack3, 0),
    }
}
