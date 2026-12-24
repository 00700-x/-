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
    info!(flow = ?core.stack.flow, "《幽冥停摆》· 哈迪斯动作循环 + 极简线条渲染启动");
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
                        title: "《幽冥停摆》 · 极简线条动作肉鸽".into(),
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
            ProceduralAudioPlugin,
            TouchControlsPlugin,
            SavePlugin,
            CapturePlugin,
        ))
        .add_systems(Startup, setup)
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::gizmos::config::{DefaultGizmoConfigGroup, GizmoConfig, GizmoConfigStore};
    use bevy::gizmos::gizmos::GizmoStorage;
    use bevy_egui::EguiUserTextures;

    /// 端到端无头 ECS 调度冒烟测试：验证全部核心插件与 UI 系统无 B0001 查询冲突与缺资源 panic，
    /// 并且能在茶肆庭院与实战/Boss/商店房间下稳定跑通 PreStartup / Startup / Update / FixedUpdate / PostUpdate。
    #[test]
    fn app_core_schedules_boot_and_tick_without_ecs_conflict() {
        let mut gizmo_store = GizmoConfigStore::default();
        gizmo_store.insert(GizmoConfig::default(), DefaultGizmoConfigGroup);

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Font>>()
            .init_resource::<ClearColor>()
            .init_resource::<UiScale>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Touches>()
            .init_resource::<plugins::audio::PendingSfx>()
            .insert_resource(gizmo_store)
            .init_resource::<GizmoStorage<DefaultGizmoConfigGroup, ()>>()
            .init_resource::<EguiUserTextures>()
            .init_resource::<CoreState>()
            .init_resource::<VfxRng>()
            .add_plugins((
                UiThemePlugin,
                CombatSandboxPlugin,
                TouchControlsPlugin,
                SavePlugin,
            ))
            .add_systems(Startup, setup);
        DebugPanelPlugin::add_ui_systems(&mut app);

        // 1. 忘川茶肆可走动庭院跑 5 帧
        for _ in 0..5 {
            app.update();
        }
        // 2. 切入实战与 Boss 房间跑 5 帧
        {
            let mut sb = app
                .world_mut()
                .resource_mut::<plugins::combat_sandbox::SandboxRes>();
            sb.0.start_new_run();
            let _ = sb.0.jump_to_biome(
                game_core::room::layout::BiomeId::GhostMarket,
                game_core::room::layout::RoomKind::Boss,
            );
        }
        for _ in 0..5 {
            app.update();
        }
        // 3. 切入商店房间跑 3 帧
        {
            let mut sb = app
                .world_mut()
                .resource_mut::<plugins::combat_sandbox::SandboxRes>();
            let _ = sb.0.jump_to_room_kind(game_core::room::layout::RoomKind::Shop);
        }
        for _ in 0..3 {
            app.update();
        }
    }
}
