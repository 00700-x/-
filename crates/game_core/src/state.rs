use serde::{Deserialize, Serialize};

/// 主流程状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum RunFlow {
    #[default]
    MainMenu,
    Hub,
    RunInit,
    RoomCombat,
    RoomShop,
    RoomNpc,
    RoomBoss,
    Settlement,
}

/// 模态覆盖栈顶层界面
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Overlay {
    BoonDraft,
    HammerDraft,
    PomUpgrade,
    WeaponRack,
    HubOverview,
    HexTree,
    Dialogue,
    Pause,
    BuildView,
    ArcanaBoard,
    DebugConsole,
}

/// 分层状态栈：支持嵌套流程（如 Shop -> BoonDraft -> Shop）与动作冻结
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameStateStack {
    pub flow: RunFlow,
    pub overlays: Vec<Overlay>,
}

impl GameStateStack {
    pub fn new(flow: RunFlow) -> Self {
        Self {
            flow,
            overlays: Vec::new(),
        }
    }

    pub fn push_overlay(&mut self, overlay: Overlay) {
        self.overlays.push(overlay);
    }

    pub fn pop_overlay(&mut self) -> Option<Overlay> {
        self.overlays.pop()
    }

    pub fn top_overlay(&self) -> Option<Overlay> {
        self.overlays.last().copied()
    }

    /// 当覆盖栈非空时，默认暂停 FixedUpdate 战斗模拟
    pub fn is_combat_paused(&self) -> bool {
        !self.overlays.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_stack_pauses_and_restores() {
        let mut stack = GameStateStack::new(RunFlow::RoomShop);
        assert!(!stack.is_combat_paused());

        stack.push_overlay(Overlay::BoonDraft);
        assert!(stack.is_combat_paused());
        assert_eq!(stack.top_overlay(), Some(Overlay::BoonDraft));

        assert_eq!(stack.pop_overlay(), Some(Overlay::BoonDraft));
        assert!(!stack.is_combat_paused());
        assert_eq!(stack.flow, RunFlow::RoomShop);
    }
}
