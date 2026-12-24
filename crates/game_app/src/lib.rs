mod capture;
mod plugins;
mod save_store;
mod vfx_rng;

use bevy::prelude::*;
use capture::CapturePlugin;
use game_core::facts::WorldFacts;
use game_core::rng::SeededRngSet;
use game_core::state::{GameStateStack, RunFlow};
use plugins::audio::ProceduralAudioPlugin;
use plugins::combat_sandbox::CombatSandboxPlugin;
use plugins::debug_panel::DebugPanelPlugin;
use plugins::ink_shader::InkShaderPlugin;
use plugins::route_b_art::RouteBArtPlugin;
use plugins::touch_controls::TouchControlsPlugin;
use plugins::ui_theme::UiThemePlugin;
use save_store::SavePlugin;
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
            stack: GameStateStack::new(RunFlow::Hub),
            _rng: SeededRngSet::from_seed(0x2026_1220),
            _facts: WorldFacts::default(),
        }
    }
}

fn setup(mut commands: Commands, core: Res<CoreState>) {
    let projection = OrthographicProjection {
        scaling_mode: bevy::render::camera::ScalingMode::AutoMin {
            min_width: 1280.0,
            min_height: 720.0,
        },
        ..OrthographicProjection::default_2d()
    };
    #[cfg(target_os = "android")]
    commands.spawn((Camera2d, projection, Msaa::Off));
    #[cfg(not(target_os = "android"))]
    commands.spawn((Camera2d, projection));
    info!(flow = ?core.stack.flow, "《幽冥停摆》· 双路线（九幽 / 天门）+ 程序化音频启动");
}

#[bevy_main]
pub fn main() {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(bevy::asset::AssetPlugin {
                    meta_check: bevy::asset::AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "《幽冥停摆》 - Route A & B + Procedural Audio".into(),
                        resolution: (1280.0_f32, 720.0_f32).into(),
                        canvas: Some("#youming-canvas".into()),
                        fit_canvas_to_parent: true,
                        prevent_default_event_handling: true,
                        ..default()
                    }),
                    ..default()
                }),
        )
        // 宣纸底色
        .insert_resource(ClearColor(Color::srgb(0.95, 0.94, 0.91)))
        .init_resource::<CoreState>()
        .init_resource::<VfxRng>()
        .add_plugins((
            UiThemePlugin,
            CombatSandboxPlugin,
            DebugPanelPlugin,
            InkShaderPlugin,
            RouteBArtPlugin,
            ProceduralAudioPlugin,
            TouchControlsPlugin,
            SavePlugin,
            CapturePlugin,
        ))
        .add_systems(Startup, setup)
        .run();
}
