mod plugins;
mod vfx_rng;

use bevy::prelude::*;
use game_core::facts::WorldFacts;
use game_core::rng::SeededRngSet;
use game_core::state::{GameStateStack, RunFlow};
use plugins::combat_sandbox::CombatSandboxPlugin;
use vfx_rng::VfxRng;

#[derive(Resource)]
struct CoreState {
    stack: GameStateStack,
    _rng: SeededRngSet,
    _facts: WorldFacts,
}

impl Default for CoreState {
    fn default() -> Self {
        Self {
            stack: GameStateStack::new(RunFlow::RoomCombat),
            _rng: SeededRngSet::from_seed(0x2026_1220),
            _facts: WorldFacts::default(),
        }
    }
}

fn setup(mut commands: Commands, core: Res<CoreState>) {
    commands.spawn(Camera2d);
    info!(flow = ?core.stack.flow, "水墨风动作肉鸽 · 阶段 1 动作沙盒启动");
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Ink Roguelite - Stage 1 Combat Sandbox".into(),
                resolution: (1280.0_f32, 720.0_f32).into(),
                ..default()
            }),
            ..default()
        }))
        // 宣纸底色
        .insert_resource(ClearColor(Color::srgb(0.95, 0.94, 0.91)))
        .init_resource::<CoreState>()
        .init_resource::<VfxRng>()
        .add_plugins(CombatSandboxPlugin)
        .add_systems(Startup, setup)
        .run();
}
