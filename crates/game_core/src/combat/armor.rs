use serde::{Deserialize, Serialize};

/// 护甲状态：有护甲时不吃受击硬直；破甲瞬间触发大硬直事件
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Armor {
    pub current: f32,
    pub max: f32,
}

impl Armor {
    pub fn new(max: f32) -> Self {
        Self { current: max, max }
    }

    pub fn is_active(&self) -> bool {
        self.current > 0.0
    }

    /// 对护甲造成伤害，返回 (溢出到生命值的伤害, 是否刚刚破甲)
    pub fn absorb(&mut self, amount: f32) -> (f32, bool) {
        if self.current <= 0.0 {
            return (amount, false);
        }
        let before = self.current;
        self.current = (self.current - amount).max(0.0);
        if self.current <= 0.0 {
            let overflow = (amount - before).max(0.0);
            (overflow, true)
        } else {
            (0.0, false)
        }
    }
}
