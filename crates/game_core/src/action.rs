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
    OmegaCast,
    Hex,
}

impl ActionInput {
    /// 同帧或双槽并存时的消费优先级（闪避与大印最高）
    pub fn priority(self) -> u8 {
        match self {
            ActionInput::Dash => 6,
            ActionInput::Hex => 5,
            ActionInput::OmegaAttack | ActionInput::OmegaSpecial | ActionInput::OmegaCast => 4,
            ActionInput::Cast => 3,
            ActionInput::Special => 2,
            ActionInput::Attack => 1,
        }
    }
}

/// 预输入缓冲（100~150ms，60Hz 下约 8 帧；双槽保底，避免高密度连按吞输入）
#[derive(Debug, Clone, Default)]
pub struct InputBuffer {
    pub slots: Vec<(ActionInput, u8)>,
}

impl InputBuffer {
    pub const DEFAULT_FRAMES: u8 = 8; // 8 / 60s ≈ 133ms
    pub const MAX_SLOTS: usize = 2;

    pub fn push(&mut self, input: ActionInput, frames: u8) {
        if let Some(existing) = self.slots.iter_mut().find(|(i, _)| *i == input) {
            existing.1 = existing.1.max(frames);
            return;
        }
        if self.slots.len() >= Self::MAX_SLOTS {
            self.slots.remove(0);
        }
        self.slots.push((input, frames));
    }

    pub fn tick(&mut self) {
        for (_, left) in &mut self.slots {
            *left = left.saturating_sub(1);
        }
        self.slots.retain(|(_, left)| *left > 0);
    }

    /// 仅当当前动作进入可取消窗口时，才消费缓冲输入（优先消费更高优先级的可执行输入）
    pub fn consume_if_allowed<F: FnMut(ActionInput) -> bool>(
        &mut self,
        mut can_cancel: F,
    ) -> Option<ActionInput> {
        let best_idx = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, (input, _))| can_cancel(*input))
            .max_by_key(|(_, (input, _))| input.priority())
            .map(|(idx, _)| idx)?;
        Some(self.slots.remove(best_idx).0)
    }
}

/// 动作类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActionKind {
    Attack1,
    Attack2,
    Attack3,
    /// 哈迪斯标志性「冲刺攻击」：闪避中或闪避后瞬间接普攻触发，起手极快且自带突进宽斩
    DashStrike,
    Special,
    Cast,
    OmegaCast,
    Dash,
    OmegaAttack,
    OmegaSpecial,
    Hex,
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
            ActionKind::DashStrike => Self {
                startup: 2,
                active: 6,
                recovery: 10,
                dash_cancel_from: 7,
                combo_cancel_from: 10,
                iframe_range: Some((0, 4)),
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
                startup: 3,
                active: 4,
                recovery: 9,
                dash_cancel_from: 4,
                combo_cancel_from: 10,
                iframe_range: None,
            },
            ActionKind::OmegaCast => Self {
                startup: 4,
                active: 5,
                recovery: 11,
                dash_cancel_from: 6,
                combo_cancel_from: 12,
                iframe_range: None,
            },
            ActionKind::Dash => Self {
                startup: 0,
                active: 11,
                recovery: 4,
                dash_cancel_from: 15,
                combo_cancel_from: 8,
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
            ActionKind::Hex => Self {
                startup: 6,
                active: 4,
                recovery: 14,
                dash_cancel_from: 10,
                combo_cancel_from: 16,
                iframe_range: Some((0, 10)),
            },
        }
    }
}

/// 动作取消矩阵：判定在当前动作第 `frame` 帧，是否允许被 `next` 取消
pub fn can_cancel(current: ActionKind, frame: u16, next: ActionInput) -> bool {
    let data = ActionFrameData::for_kind(current);
    match next {
        ActionInput::Dash => frame >= data.dash_cancel_from,
        ActionInput::Hex => current != ActionKind::Hex && frame >= data.dash_cancel_from,
        // 冲刺中第 3 帧起即可无缝取消进入「冲刺攻击」(Dash-Strike)
        ActionInput::Attack if current == ActionKind::Dash => frame >= 3,
        ActionInput::Attack | ActionInput::Special | ActionInput::Cast => {
            frame >= data.combo_cancel_from
        }
        ActionInput::OmegaAttack | ActionInput::OmegaSpecial | ActionInput::OmegaCast => {
            frame >= data.combo_cancel_from
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_buffer_keeps_two_pending_inputs_and_prefers_higher_priority() {
        let mut buf = InputBuffer::default();
        buf.push(ActionInput::Attack, 8);
        buf.push(ActionInput::Dash, 8);
        assert_eq!(buf.slots.len(), 2);

        // 两者都允许时优先消费 Dash，同时保留 Attack 供后续窗口消费
        assert_eq!(buf.consume_if_allowed(|_| true), Some(ActionInput::Dash));
        assert_eq!(buf.slots.len(), 1);
        assert_eq!(buf.consume_if_allowed(|_| true), Some(ActionInput::Attack));
        assert!(buf.slots.is_empty());
    }
}
