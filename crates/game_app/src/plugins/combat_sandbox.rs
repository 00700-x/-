use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use game_core::action::ActionKind;
use game_core::combat::arena::{
    CombatEvent, CombatSandbox, Enemy, EnemyAiState, EnemyKind, FrameInput, HitElement,
    HubStationId, InteractOutcome, ARENA_HALF_H, ARENA_HALF_W,
};
use game_core::combat::weapon::WeaponAspectId;
use game_core::room::layout::{BiomeId, DoorReward};
use game_core::state::RunFlow;
use rand::Rng;

use crate::plugins::audio::{PendingSfx, SfxKind};
use crate::plugins::touch_controls::TouchControlsState;
use crate::plugins::ui_theme::{palette, UiFontHandle};
use crate::save_store::SavePaths;
use crate::vfx_rng::VfxRng;

// 极简线条水墨配色（高对比宣纸底 + 浓墨线 + 朱砂/泥金/石青语义线）
const INK_DEEP: Color = Color::srgb(0.11, 0.10, 0.10);
const INK_MID: Color = Color::srgb(0.30, 0.28, 0.26);
const INK_LIGHT: Color = Color::srgba(0.22, 0.21, 0.20, 0.30);
const INK_GRID: Color = Color::srgba(0.22, 0.21, 0.20, 0.08);
const VERMILION: Color = Color::srgb(0.76, 0.20, 0.15);
const THUNDER_GOLD: Color = Color::srgb(0.78, 0.56, 0.12);
const KARMA_FIRE: Color = Color::srgb(0.86, 0.33, 0.10);
const JADE_MAGICK: Color = Color::srgb(0.16, 0.45, 0.45);
const WOOD_THORN: Color = Color::srgb(0.24, 0.52, 0.26);
const PAPER_FLASH: Color = Color::srgb(0.99, 0.98, 0.95);
const SOUL_CYAN: Color = Color::srgb(0.16, 0.54, 0.62);
const PURPLE_POM: Color = Color::srgb(0.46, 0.24, 0.56);
const STONE_GRAY: Color = Color::srgb(0.40, 0.39, 0.36);

#[derive(Resource)]
pub struct SandboxRes(pub CombatSandbox);

impl Default for SandboxRes {
    fn default() -> Self {
        Self(CombatSandbox::new(0x2026_1220))
    }
}

/// 由 UI 层（Update）同步鼠标是否悬停在 egui 面板上，供输入捕获与 FixedUpdate 只读使用
#[derive(Resource, Default)]
pub struct UiPointerState {
    pub pointer_over_ui: bool,
}

#[derive(Resource, Default)]
pub struct PendingInputs {
    pub attack_pressed: bool,
    pub special_pressed: bool,
    pub cast_pressed: bool,
    pub dash_pressed: bool,
    pub hex_pressed: bool,
    pub interact_pressed: bool,
}

#[derive(Resource)]
pub struct ViewState {
    shake_intensity: f32,
    shake_dir: Vec2,
    cam_pos: Vec2,
    last_aim_dir: Vec2,
    pub show_hitbox: bool,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            shake_intensity: 0.0,
            shake_dir: Vec2::ZERO,
            cam_pos: Vec2::ZERO,
            last_aim_dir: Vec2::Y,
            show_hitbox: false,
        }
    }
}

#[derive(Resource, Default)]
struct WorldLabelCache {
    signature: u64,
}

#[derive(Component)]
struct WorldLabel;

#[derive(Component)]
struct InkParticle {
    vel: Vec2,
    life: f32,
    max_life: f32,
    size: f32,
}

#[derive(Component)]
struct FloatingText {
    vel: Vec2,
    life: f32,
}

#[derive(Component)]
struct SlashArc {
    pos: Vec2,
    dir: Vec2,
    radius: f32,
    life: f32,
    max_life: f32,
    color: Color,
    wide: bool,
}

#[derive(Component)]
struct LightningBoltVfx {
    from: Vec2,
    to: Vec2,
    life: f32,
    max_life: f32,
}

#[derive(Component)]
struct ShockwaveRing {
    pos: Vec2,
    max_radius: f32,
    life: f32,
    max_life: f32,
    color: Color,
}

#[derive(Component)]
struct DashAfterimage {
    life: f32,
    max_life: f32,
    is_strike: bool,
}

// ===== HUD 标记组件 =====
#[derive(Component)]
struct HudCombatRoot;

#[derive(Component)]
struct HudTopRightRoot;

#[derive(Component)]
struct HudTopRightText;

#[derive(Component)]
struct HudBossRoot;

#[derive(Component)]
struct HudBossTitleText;

#[derive(Component)]
struct HudBossHpFill;

#[derive(Component)]
struct HudBossArmorTrack;

#[derive(Component)]
struct HudBossArmorFill;

#[derive(Component)]
struct HudBoonStripRoot;

#[derive(Component)]
struct HudBoonStripText;

#[derive(Component)]
struct HudInteractRoot;

#[derive(Component)]
struct HudInteractText;

#[derive(Component)]
struct HudControlsHint;

#[derive(Component)]
struct HudHpFill;

#[derive(Component)]
struct HudMagickFill;

#[derive(Component)]
struct HudHexFill;

#[derive(Component)]
struct HudStatsText;

#[derive(Component)]
struct HudVitalsText;

pub struct CombatSandboxPlugin;

impl Plugin for CombatSandboxPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(60.0))
            .init_resource::<SandboxRes>()
            .init_resource::<UiPointerState>()
            .init_resource::<PendingInputs>()
            .init_resource::<ViewState>()
            .init_resource::<WorldLabelCache>()
            .add_systems(Startup, setup_hud)
            .add_systems(
                Update,
                (
                    sync_responsive_ui_scale,
                    capture_input,
                    update_vfx,
                    update_camera_follow_and_shake,
                    sync_world_labels,
                    update_hud,
                ),
            )
            .add_systems(FixedUpdate, step_sandbox)
            .add_systems(PostUpdate, render_sandbox_gizmos);
    }
}

fn setup_hud(mut commands: Commands, ui_font: Res<UiFontHandle>) {
    let font = ui_font.0.clone();

    // 1. 左上角：主角气血 / 真炁 / 镇山印 / 逆天改命 / 冲刺充能（茶肆演武坪与地牢全程可见）
    commands
        .spawn((
            HudCombatRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                left: Val::Px(18.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.2)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            },
            BackgroundColor(palette::BEVY_PAPER_PANEL),
            BorderColor(palette::BEVY_INK_BORDER),
            BorderRadius::all(Val::Px(6.0)),
        ))
        .with_children(|parent| {
            parent.spawn((
                HudStatsText,
                Text::new("忘川茶肆 · 演武庭院"),
                TextFont {
                    font: font.clone(),
                    font_size: 13.5,
                    ..default()
                },
                TextColor(palette::BEVY_INK_DEEP),
            ));

            // 气血条（朱砂）
            parent
                .spawn((
                    Node {
                        width: Val::Px(246.0),
                        height: Val::Px(11.0),
                        border: UiRect::all(Val::Px(1.2)),
                        ..default()
                    },
                    BackgroundColor(palette::BEVY_INK_TRACK),
                    BorderColor(palette::BEVY_INK_DEEP),
                    BorderRadius::all(Val::Px(3.0)),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        HudHpFill,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(palette::BEVY_VERMILION),
                        BorderRadius::all(Val::Px(2.0)),
                    ));
                });

            // 真炁（石青）与镇山印（泥金）并排
            parent
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(8.0),
                    width: Val::Px(246.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Node {
                            width: Val::Px(144.0),
                            height: Val::Px(7.0),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(palette::BEVY_INK_TRACK),
                        BorderColor(palette::BEVY_INK_BORDER),
                        BorderRadius::all(Val::Px(2.0)),
                    ))
                    .with_children(|bar| {
                        bar.spawn((
                            HudMagickFill,
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(palette::BEVY_JADE),
                            BorderRadius::all(Val::Px(1.5)),
                        ));
                    });

                    row.spawn((
                        Node {
                            width: Val::Px(94.0),
                            height: Val::Px(7.0),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(palette::BEVY_INK_TRACK),
                        BorderColor(palette::BEVY_GOLD),
                        BorderRadius::all(Val::Px(2.0)),
                    ))
                    .with_children(|bar| {
                        bar.spawn((
                            HudHexFill,
                            Node {
                                width: Val::Percent(0.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(palette::BEVY_GOLD),
                            BorderRadius::all(Val::Px(1.5)),
                        ));
                    });
                });

            parent.spawn((
                HudVitalsText,
                Text::new("血 100/100 · 炁 100 · 改命 ◆ · 闪 ●●"),
                TextFont {
                    font: font.clone(),
                    font_size: 11.5,
                    ..default()
                },
                TextColor(palette::BEVY_INK_MID),
            ));
        });

    // 2. 左侧精简构筑竖条（哈迪斯风格：常驻展示当前核心神敕等级与欧冶神锤）
    commands
        .spawn((
            HudBoonStripRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(104.0),
                left: Val::Px(18.0),
                max_width: Val::Px(215.0),
                padding: UiRect::axes(Val::Px(9.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(palette::BEVY_PAPER_SOFT),
            BorderColor(palette::BEVY_INK_BORDER),
            BorderRadius::all(Val::Px(5.0)),
            Visibility::Hidden,
        ))
        .with_children(|parent| {
            parent.spawn((
                HudBoonStripText,
                Text::new(""),
                TextFont {
                    font: font.clone(),
                    font_size: 11.0,
                    ..default()
                },
                TextColor(palette::BEVY_INK_DEEP),
            ));
        });

    // 3. 顶部居中：哈迪斯 Boss 大血条（Boss 战激活）
    commands
        .spawn((
            HudBossRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                left: Val::Percent(29.0),
                width: Val::Percent(42.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                border: UiRect::all(Val::Px(1.5)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(palette::BEVY_PAPER_PANEL),
            BorderColor(palette::BEVY_VERMILION),
            BorderRadius::all(Val::Px(5.0)),
            Visibility::Hidden,
        ))
        .with_children(|parent| {
            parent.spawn((
                HudBossTitleText,
                Text::new("阎罗天子"),
                TextFont {
                    font: font.clone(),
                    font_size: 14.5,
                    ..default()
                },
                TextColor(palette::BEVY_INK_DEEP),
            ));

            // 护甲金条（有护甲时显示）
            parent
                .spawn((
                    HudBossArmorTrack,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(6.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(palette::BEVY_INK_TRACK),
                    BorderColor(palette::BEVY_GOLD),
                    BorderRadius::all(Val::Px(2.0)),
                    Visibility::Hidden,
                ))
                .with_children(|bar| {
                    bar.spawn((
                        HudBossArmorFill,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(palette::BEVY_GOLD),
                    ));
                });

            // Boss 主血条（朱砂）
            parent
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(12.0),
                        border: UiRect::all(Val::Px(1.2)),
                        ..default()
                    },
                    BackgroundColor(palette::BEVY_INK_TRACK),
                    BorderColor(palette::BEVY_INK_DEEP),
                    BorderRadius::all(Val::Px(3.0)),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        HudBossHpFill,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(palette::BEVY_VERMILION),
                        BorderRadius::all(Val::Px(2.0)),
                    ));
                });
        });

    // 4. 右上角：房间/波次/香火/骰子/击杀胶囊（触控关闭时在右上角，触控开启时自动下移让出快捷按钮）
    commands
        .spawn((
            HudTopRightRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                right: Val::Px(18.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                border: UiRect::all(Val::Px(1.2)),
                ..default()
            },
            BackgroundColor(palette::BEVY_PAPER_PANEL),
            BorderColor(palette::BEVY_INK_BORDER),
            BorderRadius::all(Val::Px(6.0)),
            Visibility::Hidden,
        ))
        .with_children(|parent| {
            parent.spawn((
                HudTopRightText,
                Text::new("鬼市灯街 1/8 · 香火 35"),
                TextFont {
                    font: font.clone(),
                    font_size: 12.5,
                    ..default()
                },
                TextColor(palette::BEVY_INK_DEEP),
            ));
        });

    // 5. 底部居中：哈迪斯式上下文 [E] 互动提示条
    commands
        .spawn((
            HudInteractRoot,
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(54.0),
                left: Val::Percent(32.0),
                width: Val::Percent(36.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                border: UiRect::all(Val::Px(1.5)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(palette::BEVY_PAPER_LIGHT),
            BorderColor(palette::BEVY_VERMILION),
            BorderRadius::all(Val::Px(6.0)),
            Visibility::Hidden,
        ))
        .with_children(|parent| {
            parent.spawn((
                HudInteractText,
                Text::new("[E] 互动"),
                TextFont {
                    font: font.clone(),
                    font_size: 14.0,
                    ..default()
                },
                TextColor(palette::BEVY_INK_DEEP),
            ));
        });

    // 6. 左下角：桌面键位提示
    commands.spawn((
        HudControlsHint,
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(12.0),
            left: Val::Px(18.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(palette::BEVY_PAPER_SOFT),
        BorderColor(palette::BEVY_INK_BORDER),
        BorderRadius::all(Val::Px(4.0)),
        Text::new(
            "WASD 移动 · 左键/J 普攻(长按Ω) · 右键/K 特技 · Q 束缚阵(长按Ω) · 空格 闪避/冲刺斩 · E 互动 · F 镇山印 · Tab 构筑 · F4 触控",
        ),
        TextFont {
            font,
            font_size: 11.2,
            ..default()
        },
        TextColor(palette::BEVY_INK_MID),
    ));
}

fn capture_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    ui_ptr: Res<UiPointerState>,
    mut pending: ResMut<PendingInputs>,
    mut sandbox: ResMut<SandboxRes>,
    mut view: ResMut<ViewState>,
) {
    let pointer_on_ui = ui_ptr.pointer_over_ui;

    if keys.just_pressed(KeyCode::KeyJ)
        || (!pointer_on_ui && mouse.just_pressed(MouseButton::Left))
    {
        pending.attack_pressed = true;
    }
    if keys.just_pressed(KeyCode::KeyK)
        || (!pointer_on_ui && mouse.just_pressed(MouseButton::Right))
    {
        pending.special_pressed = true;
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        pending.cast_pressed = true;
    }
    if keys.just_pressed(KeyCode::KeyE) {
        pending.interact_pressed = true;
    }
    if keys.just_pressed(KeyCode::Space)
        || keys.just_pressed(KeyCode::ShiftLeft)
        || keys.just_pressed(KeyCode::ShiftRight)
    {
        pending.dash_pressed = true;
    }
    if keys.just_pressed(KeyCode::KeyF) {
        pending.hex_pressed = true;
    }
    if keys.just_pressed(KeyCode::KeyR) && sandbox.0.state_stack.flow != RunFlow::Hub {
        sandbox.0.reset();
    }
    if keys.just_pressed(KeyCode::KeyH) {
        view.show_hitbox = !view.show_hitbox;
    }
    // 快捷选门（保留 1/2/3 与贴近按 E 双路径）
    if sandbox.0.doors_unlocked
        && sandbox.0.pending_pickup.is_none()
        && sandbox.0.state_stack.flow != RunFlow::Hub
        && !sandbox.0.state_stack.is_combat_paused()
    {
        if keys.just_pressed(KeyCode::Digit1) {
            let _ = sandbox.0.enter_door(0);
        } else if keys.just_pressed(KeyCode::Digit2) {
            let _ = sandbox.0.enter_door(1);
        } else if keys.just_pressed(KeyCode::Digit3) {
            let _ = sandbox.0.enter_door(2);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_sandbox(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    ui_ptr: Res<UiPointerState>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    mut pending: ResMut<PendingInputs>,
    mut sandbox: ResMut<SandboxRes>,
    mut view: ResMut<ViewState>,
    mut vfx_rng: ResMut<VfxRng>,
    mut sfx: ResMut<PendingSfx>,
    touch: Res<TouchControlsState>,
    ui_font: Res<UiFontHandle>,
    save_paths: Res<SavePaths>,
) {
    if sandbox.0.state_stack.flow == RunFlow::Settlement
        || sandbox.0.state_stack.is_combat_paused()
    {
        pending.attack_pressed = false;
        pending.special_pressed = false;
        pending.cast_pressed = false;
        pending.dash_pressed = false;
        pending.hex_pressed = false;
        pending.interact_pressed = false;
        return;
    }

    // 处理上下文互动 [E] / 触控「互动」（拾取奖励、进门、买货摊、与茶肆设施/NPC 交互）
    if pending.interact_pressed {
        pending.interact_pressed = false;
        let has_run_save = save_paths.pending_run_save.is_some();
        if let Some(outcome) = sandbox.0.interact(has_run_save) {
            sfx.0.push(SfxKind::RoomClear);
            if outcome == InteractOutcome::ResumeRunRequested {
                if let Some(run) = save_paths.pending_run_save.clone() {
                    sandbox.0.apply_run_save(run);
                }
            }
            return;
        }
    }

    let mut move_dir = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        move_dir.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        move_dir.y -= 1.0;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        move_dir.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        move_dir.x += 1.0;
    }
    if touch.enabled && touch.move_vec.length_squared() > 0.001 {
        move_dir = touch.move_vec;
    }

    let mut aim_dir = Vec2::ZERO;
    if touch.enabled {
        // 移动端触控自动索敌最近目标（含演武坪木桩），无目标时跟随移动方向
        if let Some(target) = sandbox.0.enemies.iter().min_by(|a, b| {
            a.pos
                .distance_squared(sandbox.0.player.pos)
                .total_cmp(&b.pos.distance_squared(sandbox.0.player.pos))
        }) {
            let d = target.pos - sandbox.0.player.pos;
            if d.length_squared() > 1.0 && d.length() < 460.0 {
                aim_dir = d.normalize();
            }
        }
        if aim_dir.length_squared() < 0.01 && move_dir.length_squared() > 0.01 {
            aim_dir = move_dir.normalize();
        }
    } else if let (Ok(window), Ok((camera, cam_tx))) = (windows.get_single(), camera_q.get_single())
    {
        if let Some(cursor) = window.cursor_position() {
            if let Ok(world_pos) = camera.viewport_to_world_2d(cam_tx, cursor) {
                let d = world_pos - sandbox.0.player.pos;
                if d.length_squared() > 1.0 {
                    aim_dir = d.normalize();
                }
            }
        }
    }
    if aim_dir.length_squared() > 0.01 {
        view.last_aim_dir = aim_dir;
    }

    let pointer_on_ui = ui_ptr.pointer_over_ui;

    let frame_input = FrameInput {
        move_dir,
        aim_dir,
        attack_pressed: pending.attack_pressed,
        attack_held: keys.pressed(KeyCode::KeyJ)
            || (!pointer_on_ui && mouse.pressed(MouseButton::Left))
            || touch.attack_held,
        special_pressed: pending.special_pressed,
        special_held: keys.pressed(KeyCode::KeyK)
            || (!pointer_on_ui && mouse.pressed(MouseButton::Right))
            || touch.special_held,
        cast_pressed: pending.cast_pressed,
        cast_held: keys.pressed(KeyCode::KeyQ) || touch.cast_held,
        dash_pressed: pending.dash_pressed,
        dash_held: keys.pressed(KeyCode::Space)
            || keys.pressed(KeyCode::ShiftLeft)
            || keys.pressed(KeyCode::ShiftRight)
            || touch.dash_held,
        hex_pressed: pending.hex_pressed,
        interact_pressed: false,
    };

    pending.attack_pressed = false;
    pending.special_pressed = false;
    pending.cast_pressed = false;
    pending.dash_pressed = false;
    pending.hex_pressed = false;

    let events = sandbox.0.tick(frame_input);

    if let Some(act) = &sandbox.0.player.action {
        if matches!(act.kind, ActionKind::Dash | ActionKind::DashStrike) && act.frame % 2 == 0 {
            commands.spawn((
                DashAfterimage {
                    life: 0.18,
                    max_life: 0.18,
                    is_strike: act.kind == ActionKind::DashStrike,
                },
                Transform::from_translation(sandbox.0.player.pos.extend(1.0)),
            ));
        }
    }

    for ev in events {
        handle_combat_event(
            &mut commands,
            ev,
            &mut view,
            &mut vfx_rng,
            &mut sfx,
            &ui_font.0,
            sandbox.0.pending_pickup.is_some(),
        );
    }
}

fn spawn_callout(
    commands: &mut Commands,
    font: &Handle<Font>,
    text: String,
    size: f32,
    color: Color,
    pos: Vec2,
    vel: Vec2,
    life: f32,
    z: f32,
) {
    commands.spawn((
        FloatingText { vel, life },
        Text2d::new(text),
        TextFont {
            font: font.clone(),
            font_size: size,
            ..default()
        },
        TextColor(color),
        Transform::from_translation(pos.extend(z)),
    ));
}

fn handle_combat_event(
    commands: &mut Commands,
    ev: CombatEvent,
    view: &mut ViewState,
    vfx_rng: &mut VfxRng,
    sfx: &mut PendingSfx,
    font: &Handle<Font>,
    has_pending_pickup: bool,
) {
    match ev {
        CombatEvent::ActionStarted { kind, pos, dir } => {
            if !matches!(
                kind,
                ActionKind::Dash | ActionKind::Cast | ActionKind::OmegaCast | ActionKind::Hex
            ) {
                sfx.0.push(SfxKind::Slash);
            }
            let (radius, color, life, wide) = match kind {
                ActionKind::Attack1 | ActionKind::Attack2 => (98.0, INK_DEEP, 0.16, false),
                ActionKind::Attack3 => (128.0, VERMILION, 0.24, true),
                ActionKind::DashStrike => (124.0, VERMILION, 0.20, true),
                ActionKind::Special => (168.0, JADE_MAGICK, 0.20, false),
                ActionKind::OmegaAttack => (170.0, VERMILION, 0.30, true),
                ActionKind::OmegaSpecial => (200.0, VERMILION, 0.34, true),
                ActionKind::Dash | ActionKind::Cast | ActionKind::OmegaCast | ActionKind::Hex => {
                    return;
                }
            };
            if matches!(kind, ActionKind::OmegaAttack | ActionKind::OmegaSpecial) {
                view.shake_intensity = view.shake_intensity.max(9.0);
                view.shake_dir = dir;
                commands.spawn(ShockwaveRing {
                    pos,
                    max_radius: radius,
                    life: 0.28,
                    max_life: 0.28,
                    color: VERMILION,
                });
            }
            commands.spawn(SlashArc {
                pos,
                dir,
                radius,
                life,
                max_life: life,
                color,
                wide,
            });
        }
        CombatEvent::EnemyHit {
            pos,
            dir,
            damage,
            armored,
            heavy,
            backstab,
            crit,
            element_tag,
            ..
        } => {
            sfx.0.push(SfxKind::Hit);
            view.shake_intensity = view
                .shake_intensity
                .max(if heavy || crit { 6.5 } else { 2.5 });
            view.shake_dir = dir;
            let color = if crit {
                THUNDER_GOLD
            } else if backstab {
                VERMILION
            } else if armored {
                THUNDER_GOLD
            } else {
                match element_tag {
                    HitElement::Thunder => THUNDER_GOLD,
                    HitElement::Fire => KARMA_FIRE,
                    HitElement::CinnabarSeal => VERMILION,
                    HitElement::Ink => INK_DEEP,
                }
            };
            spawn_ink_burst(
                commands,
                pos,
                dir,
                if heavy || crit { 10 } else { 4 },
                color,
                vfx_rng,
            );
            let jitter_x: f32 = vfx_rng.0.gen_range(-16.0..16.0);
            let label = match (backstab, crit) {
                (true, true) => format!("背刺暴击 {:.0}!", damage),
                (true, false) => format!("背刺 {:.0}", damage),
                (false, true) => format!("暴击 {:.0}!", damage),
                (false, false) => format!("{:.0}", damage),
            };
            let font_size = if backstab || crit {
                23.0
            } else if heavy {
                20.0
            } else {
                15.0
            };
            spawn_callout(
                commands,
                font,
                label,
                font_size,
                color,
                pos + Vec2::new(0.0, 26.0),
                Vec2::new(jitter_x, 70.0),
                if backstab || crit { 0.72 } else { 0.54 },
                22.0,
            );
        }
        CombatEvent::WallSlam { pos, damage } => {
            sfx.0.push(SfxKind::ArmorBreak);
            view.shake_intensity = view.shake_intensity.max(10.5);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 14, VERMILION, vfx_rng);
            commands.spawn(ShockwaveRing {
                pos,
                max_radius: 75.0,
                life: 0.24,
                max_life: 0.24,
                color: VERMILION,
            });
            spawn_callout(
                commands,
                font,
                format!("撞墙 +{:.0}!", damage),
                22.0,
                VERMILION,
                pos + Vec2::new(0.0, 36.0),
                Vec2::new(0.0, 66.0),
                0.78,
                26.0,
            );
        }
        CombatEvent::DeathDefiance { pos, remaining } => {
            sfx.0.push(SfxKind::MountainSeal);
            view.shake_intensity = view.shake_intensity.max(16.0);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 34, THUNDER_GOLD, vfx_rng);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 22, VERMILION, vfx_rng);
            commands.spawn(ShockwaveRing {
                pos,
                max_radius: 260.0,
                life: 0.48,
                max_life: 0.48,
                color: THUNDER_GOLD,
            });
            spawn_callout(
                commands,
                font,
                format!("逆天改命! (余 {remaining})"),
                28.0,
                VERMILION,
                pos + Vec2::new(0.0, 52.0),
                Vec2::new(0.0, 34.0),
                1.25,
                35.0,
            );
        }
        CombatEvent::LightningArc { from, to } => {
            sfx.0.push(SfxKind::Lightning);
            commands.spawn(LightningBoltVfx {
                from,
                to,
                life: 0.16,
                max_life: 0.16,
            });
        }
        CombatEvent::FireDetonate { pos, radius } => {
            sfx.0.push(SfxKind::FireBlast);
            view.shake_intensity = view.shake_intensity.max(7.5);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 16, KARMA_FIRE, vfx_rng);
            commands.spawn(ShockwaveRing {
                pos,
                max_radius: radius,
                life: 0.25,
                max_life: 0.25,
                color: KARMA_FIRE,
            });
        }
        CombatEvent::OmegaCastDetonate { pos, radius } => {
            sfx.0.push(SfxKind::FireBlast);
            view.shake_intensity = view.shake_intensity.max(11.0);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 22, VERMILION, vfx_rng);
            commands.spawn(ShockwaveRing {
                pos,
                max_radius: radius,
                life: 0.32,
                max_life: 0.32,
                color: VERMILION,
            });
            spawn_callout(
                commands,
                font,
                "Ω法阵引爆!".into(),
                22.0,
                VERMILION,
                pos + Vec2::new(0.0, 34.0),
                Vec2::new(0.0, 48.0),
                0.78,
                28.0,
            );
        }
        CombatEvent::HazardDetonate { pos, radius } => {
            sfx.0.push(SfxKind::FireBlast);
            view.shake_intensity = view.shake_intensity.max(6.5);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 12, VERMILION, vfx_rng);
            commands.spawn(ShockwaveRing {
                pos,
                max_radius: radius,
                life: 0.22,
                max_life: 0.22,
                color: VERMILION,
            });
        }
        CombatEvent::ArmorBreak { pos, .. } => {
            sfx.0.push(SfxKind::ArmorBreak);
            view.shake_intensity = view.shake_intensity.max(12.0);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 22, THUNDER_GOLD, vfx_rng);
            commands.spawn(ShockwaveRing {
                pos,
                max_radius: 120.0,
                life: 0.30,
                max_life: 0.30,
                color: THUNDER_GOLD,
            });
            spawn_callout(
                commands,
                font,
                "破甲!".into(),
                26.0,
                THUNDER_GOLD,
                pos + Vec2::new(0.0, 42.0),
                Vec2::new(0.0, 76.0),
                0.85,
                28.0,
            );
        }
        CombatEvent::BossAssist { pos, label } => {
            view.shake_intensity = view.shake_intensity.max(9.0);
            commands.spawn(ShockwaveRing {
                pos,
                max_radius: 150.0,
                life: 0.36,
                max_life: 0.36,
                color: SOUL_CYAN,
            });
            spawn_callout(
                commands,
                font,
                label.to_owned(),
                23.0,
                VERMILION,
                pos + Vec2::new(0.0, 48.0),
                Vec2::new(0.0, 38.0),
                1.0,
                30.0,
            );
        }
        CombatEvent::WaveIncoming { wave, total_waves } => {
            sfx.0.push(SfxKind::RoomClear);
            spawn_callout(
                commands,
                font,
                format!("第 {wave}/{total_waves} 波增援降临"),
                22.0,
                VERMILION,
                Vec2::new(0.0, 145.0),
                Vec2::new(0.0, 18.0),
                1.1,
                30.0,
            );
        }
        CombatEvent::PickupSpawned { pos, reward } => {
            commands.spawn(ShockwaveRing {
                pos,
                max_radius: 95.0,
                life: 0.42,
                max_life: 0.42,
                color: door_color(reward),
            });
            spawn_callout(
                commands,
                font,
                format!("掉落 · {}", reward.label()),
                21.0,
                door_color(reward),
                pos + Vec2::new(0.0, 42.0),
                Vec2::new(0.0, 22.0),
                1.25,
                30.0,
            );
        }
        CombatEvent::EnemyKilled { pos, .. } => {
            spawn_ink_burst(commands, pos, Vec2::ZERO, 14, INK_DEEP, vfx_rng);
        }
        CombatEvent::PlayerHit { pos, damage } => {
            view.shake_intensity = view.shake_intensity.max(8.5);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 10, VERMILION, vfx_rng);
            spawn_callout(
                commands,
                font,
                format!("-{:.0}", damage),
                20.0,
                VERMILION,
                pos + Vec2::new(0.0, 30.0),
                Vec2::new(0.0, 60.0),
                0.60,
                24.0,
            );
        }
        CombatEvent::CastPlaced {
            pos,
            radius,
            is_fire,
            is_thunder,
            is_wood,
            is_omega,
        } => {
            let color = if is_fire {
                KARMA_FIRE
            } else if is_thunder {
                THUNDER_GOLD
            } else if is_wood {
                WOOD_THORN
            } else {
                JADE_MAGICK
            };
            spawn_ink_burst(commands, pos, Vec2::ZERO, if is_omega { 18 } else { 10 }, color, vfx_rng);
            if is_omega {
                commands.spawn(ShockwaveRing {
                    pos,
                    max_radius: radius,
                    life: 0.28,
                    max_life: 0.28,
                    color,
                });
            }
        }
        CombatEvent::HexCast { pos, radius } => {
            sfx.0.push(SfxKind::MountainSeal);
            view.shake_intensity = view.shake_intensity.max(16.0);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 36, INK_DEEP, vfx_rng);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 22, VERMILION, vfx_rng);
            commands.spawn(ShockwaveRing {
                pos,
                max_radius: radius,
                life: 0.42,
                max_life: 0.42,
                color: VERMILION,
            });
            spawn_callout(
                commands,
                font,
                "镇山大印!".into(),
                30.0,
                VERMILION,
                pos + Vec2::new(0.0, 56.0),
                Vec2::new(0.0, 36.0),
                1.05,
                32.0,
            );
        }
        CombatEvent::RoomCleared { .. } => {
            sfx.0.push(SfxKind::RoomClear);
            let msg = if has_pending_pickup {
                "清房 · 靠近按 [E] 拾取奖励"
            } else {
                "清房 · 门扉开启 [E / 1-3]"
            };
            spawn_callout(
                commands,
                font,
                msg.to_owned(),
                22.0,
                JADE_MAGICK,
                Vec2::new(0.0, 155.0),
                Vec2::new(0.0, 16.0),
                1.35,
                30.0,
            );
        }
        CombatEvent::RoomEntered { depth, total, name } => {
            spawn_callout(
                commands,
                font,
                format!("第 {depth}/{total} 室 · {name}"),
                22.0,
                INK_DEEP,
                Vec2::new(0.0, 128.0),
                Vec2::new(0.0, 16.0),
                1.20,
                30.0,
            );
        }
    }
}

fn spawn_ink_burst(
    commands: &mut Commands,
    pos: Vec2,
    base_dir: Vec2,
    count: usize,
    color: Color,
    vfx_rng: &mut VfxRng,
) {
    for _ in 0..count {
        let angle = if base_dir.length_squared() > 0.01 {
            base_dir.to_angle() + vfx_rng.0.gen_range(-1.1..1.1)
        } else {
            vfx_rng.0.gen_range(0.0..std::f32::consts::TAU)
        };
        let speed = vfx_rng.0.gen_range(90.0..280.0);
        let life = vfx_rng.0.gen_range(0.18..0.42);
        let size = vfx_rng.0.gen_range(2.5..6.0);
        commands.spawn((
            InkParticle {
                vel: Vec2::from_angle(angle) * speed,
                life,
                max_life: life,
                size,
            },
            Sprite {
                color,
                custom_size: Some(Vec2::splat(size)),
                ..default()
            },
            Transform::from_translation(pos.extend(12.0)),
        ));
    }
}

fn update_vfx(
    mut commands: Commands,
    time: Res<Time>,
    mut particles: Query<(Entity, &mut InkParticle, &mut Transform, &mut Sprite)>,
    mut texts: Query<(Entity, &mut FloatingText, &mut Transform), Without<InkParticle>>,
    mut slashes: Query<(Entity, &mut SlashArc)>,
    mut bolts: Query<(Entity, &mut LightningBoltVfx)>,
    mut rings: Query<(Entity, &mut ShockwaveRing)>,
    mut ghosts: Query<(Entity, &mut DashAfterimage)>,
) {
    let dt = time.delta_secs();
    for (e, mut p, mut tx, mut sprite) in &mut particles {
        p.life -= dt;
        if p.life <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        p.vel *= 0.90;
        tx.translation += (p.vel * dt).extend(0.0);
        let ratio = (p.life / p.max_life).clamp(0.0, 1.0);
        sprite.custom_size = Some(Vec2::splat(p.size * ratio));
        sprite.color = sprite.color.with_alpha(ratio);
    }

    for (e, mut t, mut tx) in &mut texts {
        t.life -= dt;
        if t.life <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        tx.translation += (t.vel * dt).extend(0.0);
        t.vel.y *= 0.94;
    }

    for (e, mut s) in &mut slashes {
        s.life -= dt;
        if s.life <= 0.0 {
            commands.entity(e).despawn();
        }
    }

    for (e, mut b) in &mut bolts {
        b.life -= dt;
        if b.life <= 0.0 {
            commands.entity(e).despawn();
        }
    }

    for (e, mut r) in &mut rings {
        r.life -= dt;
        if r.life <= 0.0 {
            commands.entity(e).despawn();
        }
    }

    for (e, mut g) in &mut ghosts {
        g.life -= dt;
        if g.life <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}

/// 哈迪斯式动态镜头跟随 + 瞄准前瞻 + 方向性受击微震
fn update_camera_follow_and_shake(
    time: Res<Time>,
    sandbox: Res<SandboxRes>,
    mut view: ResMut<ViewState>,
    mut vfx_rng: ResMut<VfxRng>,
    mut cam_q: Query<&mut Transform, With<Camera2d>>,
) {
    let Ok(mut tx) = cam_q.get_single_mut() else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    let target = if sandbox.0.state_stack.flow == RunFlow::Settlement {
        Vec2::ZERO
    } else {
        let p = sandbox.0.player.pos;
        let lookahead = view.last_aim_dir * 22.0;
        Vec2::new(
            (p.x * 0.16 + lookahead.x).clamp(-90.0, 90.0),
            (p.y * 0.16 + lookahead.y).clamp(-55.0, 55.0),
        )
    };
    let smooth = 1.0 - (-8.5 * dt).exp();
    view.cam_pos = view.cam_pos.lerp(target, smooth);

    let mut shake_offset = Vec2::ZERO;
    if view.shake_intensity > 0.1 {
        let ox = vfx_rng.0.gen_range(-view.shake_intensity..view.shake_intensity);
        let oy = vfx_rng.0.gen_range(-view.shake_intensity..view.shake_intensity);
        shake_offset = Vec2::new(ox, oy) + view.shake_dir * (view.shake_intensity * 0.25);
        view.shake_intensity = (view.shake_intensity - 42.0 * dt).max(0.0);
    }

    tx.translation.x = view.cam_pos.x + shake_offset.x;
    tx.translation.y = view.cam_pos.y + shake_offset.y;
}

fn sync_responsive_ui_scale(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut ui_scale: ResMut<UiScale>,
) {
    let Ok(window) = windows.get_single() else {
        return;
    };
    let w = window.width();
    let h = window.height();
    if w <= 1.0 || h <= 1.0 {
        return;
    }
    let target = (h / 720.0).min(w / 1280.0).clamp(0.60, 1.25);
    if (ui_scale.0 - target).abs() > 0.01 {
        ui_scale.0 = target;
    }
}

/// 仅在房间/交互物变化时刷新世界空间标签（茶肆设施名、未读对话、出口奖励、实体掉落、商店货台）
fn sync_world_labels(
    mut commands: Commands,
    sandbox: Res<SandboxRes>,
    save_paths: Res<SavePaths>,
    ui_font: Res<UiFontHandle>,
    mut cache: ResMut<WorldLabelCache>,
    existing: Query<Entity, With<WorldLabel>>,
) {
    let sb = &sandbox.0;
    let has_run_save = save_paths.pending_run_save.is_some();

    let mut sig: u64 = (sb.state_stack.flow as u64)
        ^ ((sb.director.depth as u64) << 8)
        ^ ((sb.director.biome as u64) << 16)
        ^ ((sb.doors_unlocked as u64) << 24)
        ^ ((sb.doors.len() as u64) << 28)
        ^ ((has_run_save as u64) << 32)
        ^ ((sb.npc_resolved as u64) << 33);

    if let Some(p) = &sb.pending_pickup {
        sig ^= (p.reward as u64 + 1) << 36;
    }
    for (idx, off) in sb.shop_offers.iter().enumerate() {
        if off.sold {
            sig ^= 1u64 << (44 + idx);
        }
    }
    for (idx, npc) in ["mengpo", "wenpan", "zhongkui", "mamian"].iter().enumerate() {
        if sb.npc_has_unread_dialogue(npc) {
            sig ^= 1u64 << (50 + idx);
        }
    }
    if sb.state_stack.flow == RunFlow::Hub {
        sig ^= (sb.weapon_aspect as u64 + 1) << 56;
    }

    if cache.signature == sig {
        return;
    }
    cache.signature = sig;

    for e in &existing {
        commands.entity(e).despawn();
    }

    let font = ui_font.0.clone();
    let mut put = |text: String, pos: Vec2, color: Color, size: f32| {
        commands.spawn((
            WorldLabel,
            Text2d::new(text),
            TextFont {
                font: font.clone(),
                font_size: size,
                ..default()
            },
            TextColor(color),
            Transform::from_translation(pos.extend(15.0)),
        ));
    };

    if sb.state_stack.flow == RunFlow::Hub {
        for st in sb.hub_stations(has_run_save) {
            let (text, col, dy) = match st.id {
                HubStationId::WeaponRack => (
                    format!("兵器架 · {}", sb.weapon_aspect.display_name()),
                    INK_DEEP,
                    42.0,
                ),
                HubStationId::ArcanaAltar => ("命格坛 · 符盘/天劫契".to_owned(), JADE_MAGICK, 42.0),
                HubStationId::Npc(npc_id) => {
                    let unread = sb.npc_has_unread_dialogue(npc_id);
                    let suffix = if unread { " [!]" } else { "" };
                    (
                        format!("{}{}", st.label, suffix),
                        if unread { VERMILION } else { INK_MID },
                        34.0,
                    )
                }
                HubStationId::GateUnderworld => ("下探 · 九幽冥府".to_owned(), VERMILION, -34.0),
                HubStationId::GateHeaven => ("上行 · 登天门".to_owned(), THUNDER_GOLD, -34.0),
                HubStationId::ResumeRun => ("续玩 · 引魂灯".to_owned(), SOUL_CYAN, -30.0),
            };
            put(text, st.pos + Vec2::new(0.0, dy), col, 13.0);
        }
        put(
            "演武坪 · 练功木桩（右方绕后=背刺）".to_owned(),
            Vec2::new(330.0, 152.0),
            INK_MID,
            12.5,
        );
        return;
    }

    if sb.state_stack.flow == RunFlow::Settlement {
        return;
    }

    // 实体房间掉落物
    if let Some(p) = &sb.pending_pickup {
        put(
            format!("{} [E]", p.reward.label()),
            p.pos + Vec2::new(0.0, 34.0),
            door_color(p.reward),
            13.5,
        );
    }

    // 出口门标注
    if sb.doors_unlocked {
        for d in &sb.doors {
            put(
                format!("[{}] {}", d.index + 1, d.reward.label()),
                d.pos + Vec2::new(0.0, -34.0),
                door_color(d.reward),
                12.5,
            );
        }
    }

    // 实体商店货台标注
    if sb.state_stack.flow == RunFlow::RoomShop {
        let pedestals = sb.shop_pedestal_positions();
        for (idx, offer) in sb.shop_offers.iter().enumerate() {
            let pos = pedestals[idx.min(3)];
            if offer.sold {
                put("已售罄".to_owned(), pos + Vec2::new(0.0, 30.0), INK_MID, 11.5);
            } else {
                put(
                    format!("{} · {}香火", offer.name, offer.cost),
                    pos + Vec2::new(0.0, 32.0),
                    INK_DEEP,
                    12.0,
                );
            }
        }
    }

    // 奇遇茶棚 NPC 标注
    if sb.state_stack.flow == RunFlow::RoomNpc && !sb.npc_resolved {
        put(
            "茶棚掌柜 · 奇遇抉择".to_owned(),
            Vec2::new(0.0, 82.0),
            PURPLE_POM,
            13.5,
        );
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_hud(
    sandbox: Res<SandboxRes>,
    save_paths: Res<SavePaths>,
    touch: Option<Res<TouchControlsState>>,
    mut clear_color: ResMut<ClearColor>,
    mut vis_set: ParamSet<(
        Query<&mut Visibility, With<HudCombatRoot>>,
        Query<&mut Visibility, With<HudControlsHint>>,
        Query<&mut Visibility, With<HudTopRightRoot>>,
        Query<&mut Visibility, With<HudBossRoot>>,
        Query<&mut Visibility, With<HudBossArmorTrack>>,
        Query<&mut Visibility, With<HudBoonStripRoot>>,
        Query<&mut Visibility, With<HudInteractRoot>>,
    )>,
    mut bar_set: ParamSet<(
        Query<&mut Node, With<HudHpFill>>,
        Query<&mut Node, With<HudMagickFill>>,
        Query<&mut Node, With<HudHexFill>>,
        Query<&mut Node, With<HudBossHpFill>>,
        Query<&mut Node, With<HudBossArmorFill>>,
        Query<&mut Node, With<HudTopRightRoot>>,
    )>,
    mut texts: ParamSet<(
        Query<&mut Text, With<HudStatsText>>,
        Query<&mut Text, With<HudVitalsText>>,
        Query<&mut Text, With<HudTopRightText>>,
        Query<&mut Text, With<HudBossTitleText>>,
        Query<&mut Text, With<HudBoonStripText>>,
        Query<&mut Text, With<HudInteractText>>,
    )>,
) {
    let sb = &sandbox.0;
    let in_settlement = sb.state_stack.flow == RunFlow::Settlement;
    let in_hub = sb.state_stack.flow == RunFlow::Hub;
    let paused = sb.state_stack.is_combat_paused();
    let touch_on = touch.as_ref().is_some_and(|t| t.enabled);

    for mut vis in &mut vis_set.p0() {
        *vis = if in_settlement {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    for mut vis in &mut vis_set.p1() {
        *vis = if in_settlement || touch_on {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }

    // 宣纸清雅底色（纯线条模式下保持统一高可读浅纸色，按生态区微调色温）
    clear_color.0 = if in_hub {
        Color::srgb(0.955, 0.942, 0.910)
    } else {
        match sb.director.biome {
            BiomeId::GhostMarket => Color::srgb(0.95, 0.94, 0.91),
            BiomeId::BloodRiver => Color::srgb(0.90, 0.94, 0.93),
            BiomeId::WrongfulCity => Color::srgb(0.95, 0.91, 0.88),
            BiomeId::SenluoPalace => Color::srgb(0.92, 0.90, 0.93),
            BiomeId::PaperVillage => Color::srgb(0.97, 0.94, 0.93),
            BiomeId::ShuRoad => Color::srgb(0.93, 0.95, 0.96),
            BiomeId::RuinedYaochi => Color::srgb(0.96, 0.94, 0.87),
            BiomeId::SouthGate => Color::srgb(0.96, 0.92, 0.87),
        }
    };

    let p = &sb.player;
    if let Ok(mut node) = bar_set.p0().get_single_mut() {
        node.width = Val::Percent((p.hp / p.max_hp * 100.0).clamp(0.0, 100.0));
    }
    if let Ok(mut node) = bar_set.p1().get_single_mut() {
        node.width = Val::Percent((p.magick / p.max_magick * 100.0).clamp(0.0, 100.0));
    }
    let hex_pct = (p.hex_charge / p.hex_max_charge * 100.0).clamp(0.0, 100.0);
    if let Ok(mut node) = bar_set.p2().get_single_mut() {
        node.width = Val::Percent(hex_pct);
    }

    // 左上角标题 + 数值
    if let Ok(mut text) = texts.p0().get_single_mut() {
        if in_hub {
            text.0 = format!(
                "忘川茶肆 · {}  |  功德 {}",
                sb.weapon_aspect.display_name(),
                sb.meta_settings.merit,
            );
        } else {
            text.0 = format!(
                "{} · {}",
                sb.weapon_aspect.display_name(),
                sb.current_room.name,
            );
        }
    }
    if let Ok(mut vitals) = texts.p1().get_single_mut() {
        let mut dd = String::new();
        for i in 0..p.max_death_defiances {
            dd.push(if i < p.death_defiances { '◆' } else { '◇' });
        }
        let mut dashes = String::new();
        for i in 0..p.max_dash_charges {
            dashes.push(if i < p.dash_charges { '●' } else { '○' });
        }
        if in_hub {
            vitals.0 = format!(
                "血 {:.0}/{:.0} · 闪 {} · 木桩 DPS {:.0}",
                p.hp.max(0.0),
                p.max_hp,
                dashes,
                sb.dummy_dps,
            );
        } else {
            let seal = if p.hex_charge >= p.hex_max_charge {
                "印满[F]".to_owned()
            } else {
                format!("印{:.0}%", hex_pct)
            };
            vitals.0 = format!(
                "血 {:.0}/{:.0} · 炁 {:.0} · 改命{} · 闪{} · {}",
                p.hp.max(0.0),
                p.max_hp,
                p.magick.max(0.0),
                dd,
                dashes,
                seal
            );
        }
    }

    // 右上角：房间/波次/香火胶囊
    for mut vis in &mut vis_set.p2() {
        *vis = if in_hub || in_settlement {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    for mut node in &mut bar_set.p5() {
        node.top = Val::Px(if touch_on { 62.0 } else { 12.0 });
    }
    if let Ok(mut tr) = texts.p2().get_single_mut() {
        let wave_str = if sb.total_waves > 1 && !sb.doors_unlocked {
            format!(" · 波 {}/{}", sb.current_wave, sb.total_waves)
        } else {
            String::new()
        };
        tr.0 = format!(
            "{} {}/{}{}  |  香火 {} · 骰 {} · 斩 {}",
            sb.director.biome.display_name(),
            sb.director.depth,
            sb.director.total_rooms,
            wave_str,
            sb.coins,
            sb.rerolls_left,
            sb.kills,
        );
    }

    // 顶部居中：Boss 大血条
    let bosses: Vec<&Enemy> = sb
        .enemies
        .iter()
        .filter(|e| e.kind.is_boss() && e.hp > 0.0)
        .collect();
    let show_boss = !bosses.is_empty() && !in_settlement && !in_hub;
    for mut vis in &mut vis_set.p3() {
        *vis = if show_boss {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if show_boss {
        let total_hp: f32 = bosses.iter().map(|b| b.hp.max(0.0)).sum();
        let total_max_hp: f32 = bosses.iter().map(|b| b.max_hp).sum::<f32>().max(1.0);
        let total_ar: f32 = bosses
            .iter()
            .filter_map(|b| b.armor.as_ref().map(|a| a.current.max(0.0)))
            .sum();
        let total_max_ar: f32 = bosses
            .iter()
            .filter_map(|b| b.armor.as_ref().map(|a| a.max))
            .sum();
        let any_phase2 = bosses.iter().any(|b| b.phase2);
        let names = bosses
            .iter()
            .map(|b| b.kind.display_name())
            .collect::<Vec<_>>()
            .join(" / ");
        if let Ok(mut bt) = texts.p3().get_single_mut() {
            let phase_tag = if any_phase2 { " · 二阶段" } else { "" };
            bt.0 = format!("{names}{phase_tag}  ({total_hp:.0}/{total_max_hp:.0})");
        }
        if let Ok(mut fill) = bar_set.p3().get_single_mut() {
            fill.width = Val::Percent((total_hp / total_max_hp * 100.0).clamp(0.0, 100.0));
        }
        let has_armor = total_ar > 0.5 && total_max_ar > 0.5;
        for mut avis in &mut vis_set.p4() {
            *avis = if has_armor {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        if has_armor {
            if let Ok(mut afill) = bar_set.p4().get_single_mut() {
                afill.width = Val::Percent((total_ar / total_max_ar * 100.0).clamp(0.0, 100.0));
            }
        }
    } else {
        for mut avis in &mut vis_set.p4() {
            *avis = Visibility::Hidden;
        }
    }

    // 左侧精简构筑竖条（神锤 + 已获神敕等级）
    let show_strip =
        !in_hub && !in_settlement && (!sb.boons.owned.is_empty() || !sb.hammers.is_empty());
    for mut vis in &mut vis_set.p5() {
        *vis = if show_strip {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if show_strip {
        if let Ok(mut st) = texts.p4().get_single_mut() {
            let mut lines = Vec::new();
            for h in &sb.hammers {
                lines.push(format!("[锤] {}", h.display_name()));
            }
            for owned in sb.boons.owned.iter().take(6) {
                let name = sb
                    .catalog
                    .iter()
                    .find(|d| d.id == owned.id)
                    .map(|d| d.name.as_str())
                    .unwrap_or(owned.id.as_str());
                lines.push(format!("{} Lv.{}", name, owned.level));
            }
            if sb.boons.owned.len() > 6 {
                lines.push(format!("…共 {} 道神敕 [Tab]", sb.boons.owned.len()));
            }
            st.0 = lines.join("\n");
        }
    }

    // 底部居中上下文 [E] 互动提示条
    let near = if !in_settlement && !paused {
        sb.nearest_interactable(save_paths.pending_run_save.is_some())
    } else {
        None
    };
    for mut vis in &mut vis_set.p6() {
        *vis = if near.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if let Some(target) = near {
        if let Ok(mut it) = texts.p5().get_single_mut() {
            let key_tag = if touch_on { "点击「互动」" } else { "[E]" };
            it.0 = format!("{key_tag} {}", target.prompt_text());
        }
    }
}

fn door_color(reward: DoorReward) -> Color {
    match reward {
        DoorReward::BoonThunder => THUNDER_GOLD,
        DoorReward::BoonStove => KARMA_FIRE,
        DoorReward::BoonDragon => SOUL_CYAN,
        DoorReward::BoonWood => WOOD_THORN,
        DoorReward::BoonEarth => Color::srgb(0.50, 0.36, 0.22),
        DoorReward::BoonMoon => Color::srgb(0.24, 0.30, 0.52),
        DoorReward::CentaurHeart => VERMILION,
        DoorReward::PomOfPower => PURPLE_POM,
        DoorReward::DaedalusHammer => THUNDER_GOLD,
        DoorReward::IncenseCoin => THUNDER_GOLD,
        DoorReward::HealTea => JADE_MAGICK,
        DoorReward::Shop => SOUL_CYAN,
        DoorReward::Npc => PURPLE_POM,
        DoorReward::Boss => VERMILION,
        DoorReward::NextBiome => JADE_MAGICK,
        DoorReward::NoReward => INK_MID,
    }
}

// ============================================================================
// 纯简洁线条绘制原语（无贴图、高可读、哈迪斯战术辨识度）
// ============================================================================

fn draw_polygon(gizmos: &mut Gizmos, center: Vec2, radius: f32, sides: usize, rot: f32, col: Color) {
    if sides < 3 {
        return;
    }
    let step = std::f32::consts::TAU / sides as f32;
    let mut prev = center + Vec2::from_angle(rot) * radius;
    for i in 1..=sides {
        let next = center + Vec2::from_angle(rot + step * i as f32) * radius;
        gizmos.line_2d(prev, next, col);
        prev = next;
    }
}

fn draw_diamond(gizmos: &mut Gizmos, center: Vec2, rx: f32, ry: f32, col: Color) {
    let top = center + Vec2::new(0.0, ry);
    let right = center + Vec2::new(rx, 0.0);
    let bottom = center + Vec2::new(0.0, -ry);
    let left = center + Vec2::new(-rx, 0.0);
    gizmos.line_2d(top, right, col);
    gizmos.line_2d(right, bottom, col);
    gizmos.line_2d(bottom, left, col);
    gizmos.line_2d(left, top, col);
}

fn draw_arc(
    gizmos: &mut Gizmos,
    center: Vec2,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    segments: usize,
    col: Color,
) {
    let mut prev = center + Vec2::from_angle(start_angle) * radius;
    for i in 1..=segments {
        let t = i as f32 / segments as f32;
        let a = start_angle + (end_angle - start_angle) * t;
        let next = center + Vec2::from_angle(a) * radius;
        gizmos.line_2d(prev, next, col);
        prev = next;
    }
}

fn draw_reward_emblem(gizmos: &mut Gizmos, center: Vec2, reward: DoorReward, col: Color) {
    match reward {
        DoorReward::CentaurHeart => {
            draw_diamond(gizmos, center, 11.0, 13.0, col);
            gizmos.line_2d(center + Vec2::new(-5.0, 0.0), center + Vec2::new(5.0, 0.0), col);
            gizmos.line_2d(center + Vec2::new(0.0, -5.0), center + Vec2::new(0.0, 5.0), col);
        }
        DoorReward::DaedalusHammer => {
            // 简洁铁锤线稿
            gizmos.line_2d(
                center + Vec2::new(-7.0, -9.0),
                center + Vec2::new(5.0, 5.0),
                INK_DEEP,
            );
            gizmos.rect_2d(
                Isometry2d::from_translation(center + Vec2::new(5.0, 6.0)),
                Vec2::new(14.0, 7.0),
                col,
            );
        }
        DoorReward::PomOfPower => {
            draw_polygon(gizmos, center, 11.0, 6, 0.0, col);
            draw_polygon(gizmos, center, 6.0, 6, 0.52, col);
        }
        DoorReward::BoonThunder => {
            // 闪电折线
            gizmos.line_2d(center + Vec2::new(3.0, 11.0), center + Vec2::new(-4.0, 1.0), col);
            gizmos.line_2d(center + Vec2::new(-4.0, 1.0), center + Vec2::new(3.0, -1.0), col);
            gizmos.line_2d(center + Vec2::new(3.0, -1.0), center + Vec2::new(-3.0, -11.0), col);
        }
        DoorReward::BoonStove => {
            draw_polygon(gizmos, center, 11.0, 3, std::f32::consts::FRAC_PI_2, col);
            draw_polygon(gizmos, center + Vec2::new(0.0, -2.0), 6.0, 3, std::f32::consts::FRAC_PI_2, col);
        }
        DoorReward::Boss => {
            draw_polygon(gizmos, center, 12.0, 5, std::f32::consts::FRAC_PI_2, col);
            gizmos.line_2d(center + Vec2::new(-6.0, -4.0), center + Vec2::new(6.0, 4.0), col);
            gizmos.line_2d(center + Vec2::new(-6.0, 4.0), center + Vec2::new(6.0, -4.0), col);
        }
        DoorReward::IncenseCoin => {
            gizmos.circle_2d(center, 10.0, col);
            gizmos.rect_2d(Isometry2d::from_translation(center), Vec2::splat(6.0), col);
        }
        _ => {
            draw_diamond(gizmos, center, 10.0, 10.0, col);
            gizmos.circle_2d(center, 4.5, col);
        }
    }
}

fn draw_weapon_lines(gizmos: &mut Gizmos, pos: Vec2, dir: Vec2, aspect: WeaponAspectId) {
    let f = dir.normalize_or_zero();
    let right = Vec2::new(-f.y, f.x);
    let ang = f.to_angle();
    match aspect {
        WeaponAspectId::JudgeBrushCui => {
            // 判官笔 · 崔府君：修长笔杆 + 朱砂锋毫
            gizmos.line_2d(pos - f * 6.0 + right * 8.0, pos + f * 30.0 + right * 4.0, INK_DEEP);
            gizmos.line_2d(pos + f * 26.0 + right * 5.0, pos + f * 38.0 + right * 2.0, VERMILION);
        }
        WeaponAspectId::JudgeBrushZhongKui => {
            // 判官笔 · 钟馗（锁链）：重锋墨剑 + 铜钱环链
            gizmos.line_2d(pos + f * 6.0 - right * 10.0, pos + f * 6.0 + right * 10.0, THUNDER_GOLD);
            gizmos.line_2d(pos + f * 6.0 + right * 4.0, pos + f * 34.0, INK_DEEP);
            gizmos.line_2d(pos + f * 6.0 - right * 4.0, pos + f * 34.0, INK_DEEP);
            gizmos.circle_2d(pos + f * 35.0, 4.0, THUNDER_GOLD);
        }
        WeaponAspectId::IronFan => {
            // 玄铁折扇 · 镇魂伞：张开的五骨折扇线稿
            let fan_origin = pos + f * 8.0;
            draw_arc(gizmos, fan_origin, 28.0, ang - 0.65, ang + 0.65, 6, VERMILION);
            for k in -2..=2 {
                let d = Vec2::from_angle(ang + (k as f32) * 0.30);
                gizmos.line_2d(fan_origin, fan_origin + d * 28.0, INK_DEEP);
            }
        }
        WeaponAspectId::SoulChains => {
            // 勾魂双锁 · 无常刃：左右双月牙短刃
            gizmos.line_2d(pos + right * 11.0, pos + f * 24.0 + right * 16.0, INK_DEEP);
            gizmos.line_2d(pos - right * 11.0, pos + f * 24.0 - right * 16.0, VERMILION);
            gizmos.line_2d(pos + right * 11.0, pos - f * 6.0 + right * 14.0, THUNDER_GOLD);
            gizmos.line_2d(pos - right * 11.0, pos - f * 6.0 - right * 14.0, THUNDER_GOLD);
        }
    }
}

fn draw_enemy_line_art(gizmos: &mut Gizmos, e: &Enemy, clock: f32) {
    let f = e.facing.normalize_or_zero();
    let angle = f.to_angle();
    let right = Vec2::new(-f.y, f.x);

    // 脚底淡淡墨影
    gizmos.ellipse_2d(
        Vec2::new(e.pos.x, e.pos.y - e.radius * 0.65),
        Vec2::new(e.radius * 0.85, e.radius * 0.30),
        INK_LIGHT,
    );

    if e.kind.is_dummy() {
        // 练功木桩（Skelly 对标）：十字木桩 + 靶心双环 + 朝向箭头 + 背面虚弧（提示背刺区）
        let col = if e.flash_timer > 0.0 { VERMILION } else { INK_DEEP };
        gizmos.circle_2d(e.pos, e.radius, col);
        gizmos.circle_2d(e.pos, e.radius * 0.55, INK_MID);
        gizmos.line_2d(
            e.pos + Vec2::new(0.0, -e.radius - 6.0),
            e.pos + Vec2::new(0.0, e.radius + 8.0),
            col,
        );
        gizmos.line_2d(
            e.pos + Vec2::new(-e.radius - 4.0, 2.0),
            e.pos + Vec2::new(e.radius + 4.0, 2.0),
            col,
        );
        // 朝向（左）箭头与背后（右）背刺提示弧
        gizmos.line_2d(e.pos + f * e.radius, e.pos + f * (e.radius + 14.0), INK_DEEP);
        draw_arc(
            gizmos,
            e.pos,
            e.radius + 9.0,
            -0.85,
            0.85,
            8,
            VERMILION.with_alpha(0.55),
        );
        return;
    }

    let stroke = if e.flash_timer > 0.0 {
        VERMILION
    } else if e.ai_state == EnemyAiState::Stagger {
        STONE_GRAY
    } else if e.kind.is_boss() {
        INK_DEEP
    } else {
        INK_DEEP
    };

    // 按敌人原型绘制极具辨识度的简洁几何线稿
    if e.kind.is_boss() {
        let accent = if e.phase2 { VERMILION } else { THUNDER_GOLD };
        draw_polygon(gizmos, e.pos, e.radius, 8, clock * 0.5, stroke);
        draw_polygon(gizmos, e.pos, e.radius * 0.72, 4, angle, accent);
        gizmos.circle_2d(e.pos, e.radius * 0.35, stroke);
        // 指向前方的 Boss 兵器矢量线
        gizmos.line_2d(e.pos + f * (e.radius * 0.6), e.pos + f * (e.radius + 18.0), VERMILION);
        if e.phase2 {
            // 二阶段外圈锋芒尖刺
            for i in 0..8 {
                let a = clock * 1.4 + i as f32 * (std::f32::consts::TAU / 8.0);
                let d = Vec2::from_angle(a);
                gizmos.line_2d(
                    e.pos + d * (e.radius + 3.0),
                    e.pos + d * (e.radius + 12.0),
                    VERMILION.with_alpha(0.8),
                );
            }
        }
    } else if e.kind.is_charger() {
        // 重甲冲锋怪（铜甲夜叉 / 堕仙兵）：厚重六边形 + 前置双角冲锋矛
        draw_polygon(gizmos, e.pos, e.radius, 6, angle, stroke);
        draw_polygon(gizmos, e.pos, e.radius * 0.68, 6, angle, INK_MID);
        gizmos.line_2d(
            e.pos + right * 8.0 + f * 6.0,
            e.pos + right * 6.0 + f * (e.radius + 13.0),
            VERMILION,
        );
        gizmos.line_2d(
            e.pos - right * 8.0 + f * 6.0,
            e.pos - right * 6.0 + f * (e.radius + 13.0),
            VERMILION,
        );
    } else if e.kind.is_ranged() {
        // 远程怪（雾鹤雏）：锐利双翼三角 + 悬浮符核
        let tip = e.pos + f * (e.radius + 5.0);
        let wl = e.pos - f * (e.radius * 0.7) + right * (e.radius + 2.0);
        let wr = e.pos - f * (e.radius * 0.7) - right * (e.radius + 2.0);
        gizmos.line_2d(tip, wl, stroke);
        gizmos.line_2d(tip, wr, stroke);
        gizmos.line_2d(wl, e.pos - f * 4.0, stroke);
        gizmos.line_2d(wr, e.pos - f * 4.0, stroke);
        draw_diamond(gizmos, e.pos, 6.0, 6.0, SOUL_CYAN);
    } else {
        // 敏捷近战怪（纸扎游卒 / 纸扎傀儡 / 天兵）：箭头风筝线稿，朝向一目了然
        let tip = e.pos + f * (e.radius + 4.0);
        let side_l = e.pos + right * (e.radius * 0.85);
        let side_r = e.pos - right * (e.radius * 0.85);
        let tail = e.pos - f * (e.radius * 0.9);
        gizmos.line_2d(tip, side_l, stroke);
        gizmos.line_2d(side_l, tail, stroke);
        gizmos.line_2d(tail, side_r, stroke);
        gizmos.line_2d(side_r, tip, stroke);
        gizmos.line_2d(e.pos, tip, INK_MID);
    }

    // 清晰背刺弧提示（淡淡的半弧在敌人正后方，方便走位绕背）
    draw_arc(
        gizmos,
        e.pos,
        e.radius + 3.0,
        angle + std::f32::consts::PI - 0.65,
        angle + std::f32::consts::PI + 0.65,
        6,
        INK_LIGHT,
    );

    // 护甲 / 异常状态简洁线环
    if let Some(armor) = &e.armor {
        if armor.is_active() {
            draw_polygon(gizmos, e.pos, e.radius + 6.0, 8, 0.0, THUNDER_GOLD);
            draw_polygon(
                gizmos,
                e.pos,
                e.radius + 9.0,
                8,
                0.39,
                THUNDER_GOLD.with_alpha(0.55),
            );
        }
    }
    if e.snare_timer > 0.0 {
        // 哈迪斯 2 束缚定身：脚底石青棱框锁链
        draw_diamond(gizmos, e.pos, e.radius + 7.0, e.radius + 7.0, JADE_MAGICK);
    }
    if e.shock_timer > 0.0 {
        gizmos.circle_2d(e.pos, e.radius + 4.0, THUNDER_GOLD.with_alpha(0.85));
    }
    if e.karma_fire_stacks > 0 {
        draw_polygon(
            gizmos,
            e.pos,
            e.radius + 10.0,
            3,
            clock * 3.0,
            KARMA_FIRE.with_alpha(0.85),
        );
    }
    if e.vulnerable_timer > 0.0 {
        let s = e.radius * 0.6;
        gizmos.line_2d(e.pos + Vec2::new(-s, -s), e.pos + Vec2::new(s, s), PURPLE_POM);
        gizmos.line_2d(e.pos + Vec2::new(-s, s), e.pos + Vec2::new(s, -s), PURPLE_POM);
    }

    // 哈迪斯式进度填充攻击前摇预警（progress 0→1 越紧越亮）
    if e.ai_state == EnemyAiState::Windup {
        let progress = (1.0 - e.state_timer / e.max_windup.max(0.05)).clamp(0.0, 1.0);
        if e.kind.is_ranged() {
            let len = 280.0;
            let spread = (1.0 - progress) * 14.0;
            gizmos.line_2d(
                e.pos + right * spread,
                e.pos + f * len + right * (spread * 0.3),
                SOUL_CYAN.with_alpha(0.35 + 0.65 * progress),
            );
            gizmos.line_2d(
                e.pos - right * spread,
                e.pos + f * len - right * (spread * 0.3),
                SOUL_CYAN.with_alpha(0.35 + 0.65 * progress),
            );
        } else if e.kind.is_charger() || e.kind == EnemyKind::BlackGuard {
            let len = 220.0;
            let rail = (1.0 - progress) * 18.0 + 4.0;
            let col = VERMILION.with_alpha(0.35 + 0.65 * progress);
            gizmos.line_2d(e.pos + right * rail, e.pos + f * len + right * rail, col);
            gizmos.line_2d(e.pos - right * rail, e.pos + f * len - right * rail, col);
            gizmos.line_2d(e.pos, e.pos + f * (len * progress), VERMILION);
        } else if e.kind.is_boss() {
            let max_r = e.radius + 36.0;
            gizmos.circle_2d(e.pos, max_r, VERMILION.with_alpha(0.35));
            gizmos.circle_2d(e.pos, e.radius + (max_r - e.radius) * progress, VERMILION);
            gizmos.line_2d(e.pos, e.pos + f * 220.0, THUNDER_GOLD.with_alpha(0.75));
        } else {
            let max_r = e.radius + 18.0;
            gizmos.circle_2d(e.pos, max_r, VERMILION.with_alpha(0.30));
            gizmos.circle_2d(e.pos, e.radius + (max_r - e.radius) * progress, VERMILION);
        }
    }

    // 小怪头顶简洁血条与护甲条（Boss 已使用顶部居中大血条，保持画面干净）
    if !e.kind.is_boss() {
        let bar_w = 38.0;
        let hp_y = e.pos.y + e.radius + 14.0;
        let hp_ratio = (e.hp / e.max_hp).clamp(0.0, 1.0);
        gizmos.line_2d(
            Vec2::new(e.pos.x - bar_w * 0.5, hp_y),
            Vec2::new(e.pos.x + bar_w * 0.5, hp_y),
            INK_LIGHT,
        );
        gizmos.line_2d(
            Vec2::new(e.pos.x - bar_w * 0.5, hp_y),
            Vec2::new(e.pos.x - bar_w * 0.5 + bar_w * hp_ratio, hp_y),
            VERMILION,
        );
        if let Some(armor) = &e.armor {
            if armor.is_active() {
                let ar_y = hp_y + 4.5;
                let ar_ratio = (armor.current / armor.max).clamp(0.0, 1.0);
                gizmos.line_2d(
                    Vec2::new(e.pos.x - bar_w * 0.5, ar_y),
                    Vec2::new(e.pos.x - bar_w * 0.5 + bar_w * ar_ratio, ar_y),
                    THUNDER_GOLD,
                );
            }
        }
    }
}

fn draw_hub_courtyard(
    gizmos: &mut Gizmos,
    sb: &CombatSandbox,
    has_run_save: bool,
    clock: f32,
) {
    // 演武坪边框（右侧练功区）
    gizmos.rect_2d(
        Isometry2d::from_translation(Vec2::new(330.0, 15.0)),
        Vec2::new(260.0, 290.0),
        INK_LIGHT,
    );
    gizmos.circle_2d(Vec2::new(330.0, 20.0), 75.0, INK_LIGHT);

    for st in sb.hub_stations(has_run_save) {
        match st.id {
            HubStationId::WeaponRack => {
                // 兵器架：双立柱 + 横梁 + 四柄简笔法器
                gizmos.rect_2d(
                    Isometry2d::from_translation(st.pos),
                    Vec2::new(76.0, 42.0),
                    INK_DEEP,
                );
                for dx in [-24.0_f32, -8.0, 8.0, 24.0] {
                    gizmos.line_2d(
                        st.pos + Vec2::new(dx, -14.0),
                        st.pos + Vec2::new(dx, 14.0),
                        VERMILION.with_alpha(0.85),
                    );
                }
            }
            HubStationId::ArcanaAltar => {
                // 命格坛：双同心八边形 + 五星阵列
                draw_polygon(gizmos, st.pos, 32.0, 8, clock * 0.2, JADE_MAGICK);
                draw_polygon(gizmos, st.pos, 20.0, 5, -clock * 0.3, THUNDER_GOLD);
                gizmos.circle_2d(st.pos, 6.0, VERMILION);
            }
            HubStationId::Npc(npc_id) => {
                // NPC 简洁线稿人形 + 未读对话跳动 `!`
                gizmos.circle_2d(st.pos + Vec2::new(0.0, 8.0), 8.0, INK_DEEP);
                draw_diamond(gizmos, st.pos + Vec2::new(0.0, -7.0), 12.0, 11.0, INK_MID);
                if sb.npc_has_unread_dialogue(npc_id) {
                    let bob = (clock * 5.0).sin() * 3.5;
                    let base = st.pos + Vec2::new(0.0, 24.0 + bob);
                    gizmos.line_2d(base + Vec2::new(0.0, 4.0), base + Vec2::new(0.0, 15.0), VERMILION);
                    gizmos.circle_2d(base, 2.0, VERMILION);
                }
            }
            HubStationId::GateUnderworld => {
                // 下探·九幽之门（朱砂拱门 + 下指双楔）
                let pulse = (clock * 3.0).sin() * 2.5;
                gizmos.rect_2d(
                    Isometry2d::from_translation(st.pos),
                    Vec2::new(112.0, 32.0),
                    VERMILION,
                );
                gizmos.rect_2d(
                    Isometry2d::from_translation(st.pos),
                    Vec2::new(100.0 + pulse, 22.0),
                    VERMILION.with_alpha(0.55),
                );
                gizmos.line_2d(st.pos + Vec2::new(-12.0, 4.0), st.pos + Vec2::new(0.0, -6.0), VERMILION);
                gizmos.line_2d(st.pos + Vec2::new(12.0, 4.0), st.pos + Vec2::new(0.0, -6.0), VERMILION);
            }
            HubStationId::GateHeaven => {
                // 上行·登天门（泥金拱门 + 上指双楔）
                let pulse = (clock * 3.0).sin() * 2.5;
                gizmos.rect_2d(
                    Isometry2d::from_translation(st.pos),
                    Vec2::new(112.0, 32.0),
                    THUNDER_GOLD,
                );
                gizmos.rect_2d(
                    Isometry2d::from_translation(st.pos),
                    Vec2::new(100.0 + pulse, 22.0),
                    THUNDER_GOLD.with_alpha(0.55),
                );
                gizmos.line_2d(st.pos + Vec2::new(-12.0, -4.0), st.pos + Vec2::new(0.0, 6.0), THUNDER_GOLD);
                gizmos.line_2d(st.pos + Vec2::new(12.0, -4.0), st.pos + Vec2::new(0.0, 6.0), THUNDER_GOLD);
            }
            HubStationId::ResumeRun => {
                let r = 18.0 + (clock * 4.0).sin() * 2.5;
                draw_diamond(gizmos, st.pos, 12.0, 16.0, SOUL_CYAN);
                gizmos.circle_2d(st.pos, r, SOUL_CYAN.with_alpha(0.55));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_sandbox_gizmos(
    mut gizmos: Gizmos,
    time: Res<Time>,
    sandbox: Res<SandboxRes>,
    save_paths: Res<SavePaths>,
    view: Res<ViewState>,
    slashes: Query<&SlashArc>,
    bolts: Query<&LightningBoltVfx>,
    rings: Query<&ShockwaveRing>,
    ghosts: Query<(&DashAfterimage, &Transform)>,
) {
    let sb = &sandbox.0;
    let clock = time.elapsed_secs();
    let has_run_save = save_paths.pending_run_save.is_some();

    // 1. 场地极简双线外框 + 极淡建筑方格线（让速度、位移、撞墙边界一目了然）
    gizmos.rect_2d(
        Isometry2d::IDENTITY,
        Vec2::new(ARENA_HALF_W * 2.0, ARENA_HALF_H * 2.0),
        INK_DEEP,
    );
    gizmos.rect_2d(
        Isometry2d::IDENTITY,
        Vec2::new(ARENA_HALF_W * 2.0 - 10.0, ARENA_HALF_H * 2.0 - 10.0),
        INK_LIGHT,
    );
    for gx in (-4..=4).map(|i| i as f32 * 104.0) {
        gizmos.line_2d(Vec2::new(gx, -ARENA_HALF_H), Vec2::new(gx, ARENA_HALF_H), INK_GRID);
    }
    for gy in (-2..=2).map(|i| i as f32 * 95.0) {
        gizmos.line_2d(Vec2::new(-ARENA_HALF_W, gy), Vec2::new(ARENA_HALF_W, gy), INK_GRID);
    }

    // 2. 可走动忘川茶肆庭院 OR 战斗/商店/奇遇场地物件
    if sb.state_stack.flow == RunFlow::Hub {
        draw_hub_courtyard(&mut gizmos, sb, has_run_save, clock);
    } else {
        // 障碍石柱（双矩形框 + 内部交叉斜线）
        for obs in &sb.current_room.obstacles {
            let size = obs.half_size * 2.0;
            gizmos.rect_2d(Isometry2d::from_translation(obs.center), size, INK_DEEP);
            gizmos.rect_2d(
                Isometry2d::from_translation(obs.center),
                size - Vec2::splat(6.0),
                STONE_GRAY,
            );
            let tl = obs.center + Vec2::new(-obs.half_size.x + 4.0, obs.half_size.y - 4.0);
            let br = obs.center + Vec2::new(obs.half_size.x - 4.0, -obs.half_size.y + 4.0);
            let tr = obs.center + Vec2::new(obs.half_size.x - 4.0, obs.half_size.y - 4.0);
            let bl = obs.center + Vec2::new(-obs.half_size.x + 4.0, -obs.half_size.y + 4.0);
            gizmos.line_2d(tl, br, INK_LIGHT);
            gizmos.line_2d(tr, bl, INK_LIGHT);
        }

        // 多波次增援召唤预警圈（收缩双环 + 十字准星）
        for sp in &sb.pending_spawns {
            let prog = (1.0 - sp.timer / sp.max_timer.max(0.05)).clamp(0.0, 1.0);
            let outer_r = 34.0 * (1.0 - prog * 0.45);
            let col = VERMILION.with_alpha(0.35 + 0.65 * prog);
            gizmos.circle_2d(sp.pos, outer_r, col);
            draw_polygon(&mut gizmos, sp.pos, outer_r * 0.68, 4, clock * 3.0, col);
            gizmos.line_2d(sp.pos + Vec2::new(-10.0, 0.0), sp.pos + Vec2::new(10.0, 0.0), col);
            gizmos.line_2d(sp.pos + Vec2::new(0.0, -10.0), sp.pos + Vec2::new(0.0, 10.0), col);
        }

        // Boss 延迟地面预警爆区（外框 + 由内向外蓄满圆环）
        for hz in &sb.hazard_zones {
            let prog = (1.0 - hz.timer / hz.max_timer.max(0.05)).clamp(0.0, 1.0);
            gizmos.circle_2d(hz.pos, hz.radius, VERMILION.with_alpha(0.75));
            gizmos.circle_2d(
                hz.pos,
                hz.radius * prog,
                VERMILION.with_alpha(0.35 + 0.65 * prog),
            );
            draw_polygon(&mut gizmos, hz.pos, hz.radius * 0.35, 4, clock * 2.5, VERMILION);
        }

        // 清房实体掉落物（走近按 E 拾取）
        if let Some(pickup) = &sb.pending_pickup {
            let col = door_color(pickup.reward);
            let pulse = 24.0 + (clock * 4.5).sin() * 4.0;
            gizmos.circle_2d(pickup.pos, pulse, col.with_alpha(0.55));
            gizmos.circle_2d(pickup.pos, 18.0, col);
            draw_reward_emblem(&mut gizmos, pickup.pos, pickup.reward, col);
        }

        // 商店实体货台
        if sb.state_stack.flow == RunFlow::RoomShop {
            let pedestals = sb.shop_pedestal_positions();
            for (idx, offer) in sb.shop_offers.iter().enumerate() {
                let pos = pedestals[idx.min(3)];
                let col = if offer.sold { INK_LIGHT } else { THUNDER_GOLD };
                gizmos.rect_2d(Isometry2d::from_translation(pos), Vec2::new(56.0, 36.0), INK_MID);
                if !offer.sold {
                    draw_diamond(&mut gizmos, pos, 11.0, 11.0, col);
                    gizmos.circle_2d(pos, 16.0 + (clock * 3.0).sin() * 2.0, col.with_alpha(0.45));
                }
            }
        }

        // 奇遇房茶棚线稿
        if sb.state_stack.flow == RunFlow::RoomNpc {
            let pos = Vec2::new(0.0, 40.0);
            gizmos.rect_2d(Isometry2d::from_translation(pos), Vec2::new(92.0, 52.0), PURPLE_POM);
            gizmos.circle_2d(pos + Vec2::new(0.0, 6.0), 9.0, INK_DEEP);
            draw_diamond(&mut gizmos, pos + Vec2::new(0.0, -9.0), 13.0, 10.0, PURPLE_POM);
        }

        // 北墙出口房门（几何图标 + 清晰拱框）
        if sb.doors_unlocked {
            for d in &sb.doors {
                let col = door_color(d.reward);
                gizmos.rect_2d(
                    Isometry2d::from_translation(d.pos),
                    Vec2::new(82.0, 28.0),
                    col,
                );
                gizmos.rect_2d(
                    Isometry2d::from_translation(d.pos),
                    Vec2::new(72.0, 20.0),
                    col.with_alpha(0.45),
                );
                draw_reward_emblem(&mut gizmos, d.pos + Vec2::new(0.0, -24.0), d.reward, col);
            }
        }
    }

    // 突出当前可交互目标外环
    if !sb.state_stack.is_combat_paused() && sb.state_stack.flow != RunFlow::Settlement {
        if let Some(target) = sb.nearest_interactable(has_run_save) {
            let p = target.pos();
            let r = 34.0 + (clock * 6.0).sin() * 3.5;
            gizmos.circle_2d(p, r, VERMILION.with_alpha(0.85));
        }
    }

    // 3. 滞留墨迹 / 火墙 / 奇门法阵（含 Ω 法阵引爆读条环）
    for puddle in &sb.ink_puddles {
        let a = (puddle.remaining / 4.0).clamp(0.12, 0.45);
        gizmos.circle_2d(puddle.pos, puddle.radius, INK_DEEP.with_alpha(a));
        gizmos.circle_2d(puddle.pos, puddle.radius * 0.55, INK_DEEP.with_alpha(a * 0.65));
    }
    for fp in &sb.fire_patches {
        let a = (fp.remaining / 2.2).clamp(0.18, 0.85);
        gizmos.circle_2d(fp.pos, fp.radius, KARMA_FIRE.with_alpha(a));
        draw_polygon(&mut gizmos, fp.pos, fp.radius * 0.6, 3, clock * 3.0, THUNDER_GOLD.with_alpha(a));
    }
    for z in &sb.cast_zones {
        let ratio = (z.remaining / z.max_duration.max(0.1)).clamp(0.0, 1.0);
        let col = if z.is_fire {
            KARMA_FIRE
        } else if z.is_thunder {
            THUNDER_GOLD
        } else if z.is_wood {
            WOOD_THORN
        } else {
            JADE_MAGICK
        };
        gizmos.circle_2d(z.pos, z.radius, col.with_alpha(0.35 + 0.65 * ratio));
        draw_polygon(&mut gizmos, z.pos, z.radius * 0.86, 8, clock * 0.4, col.with_alpha(0.45));
        if z.is_omega {
            // Ω 法阵：内部由内向外蓄满直至引爆
            let prog = 1.0 - ratio;
            gizmos.circle_2d(z.pos, z.radius * prog, VERMILION.with_alpha(0.85));
            draw_polygon(&mut gizmos, z.pos, z.radius * 0.94, 8, -clock * 1.1, VERMILION.with_alpha(0.7));
        }
    }

    // 4. 敌方弹幕 & 玩家剑气波
    for proj in &sb.projectiles {
        gizmos.circle_2d(proj.pos, proj.radius, VERMILION);
        draw_diamond(&mut gizmos, proj.pos, proj.radius * 0.6, proj.radius * 0.6, PAPER_FLASH);
    }
    for pproj in &sb.player_projectiles {
        let dir = pproj.vel.normalize_or_zero();
        let ang = dir.to_angle();
        draw_arc(&mut gizmos, pproj.pos - dir * 8.0, pproj.radius, ang - 1.05, ang + 1.05, 8, INK_DEEP);
        draw_arc(
            &mut gizmos,
            pproj.pos - dir * 4.0,
            pproj.radius * 0.82,
            ang - 0.95,
            ang + 0.95,
            8,
            VERMILION,
        );
    }

    // 5. 冲刺 / 冲刺斩残影
    for (g, tx) in &ghosts {
        let alpha = (g.life / g.max_life).clamp(0.0, 1.0) * 0.50;
        let col = if g.is_strike { VERMILION } else { INK_MID };
        draw_diamond(&mut gizmos, tx.translation.truncate(), 14.0, 14.0, col.with_alpha(alpha));
    }

    // 6. 敌人线稿（含演武坪练功木桩）
    for e in &sb.enemies {
        draw_enemy_line_art(&mut gizmos, e, clock);
    }

    // 7. 主角纯线条剪影 + 法器线稿 + 多段冲刺脚底充能点 + Ω 蓄力环
    let p = &sb.player;
    let body_col = if p.flash_timer > 0.0 {
        VERMILION
    } else if p.is_invulnerable() {
        JADE_MAGICK
    } else {
        INK_DEEP
    };
    gizmos.ellipse_2d(
        Vec2::new(p.pos.x, p.pos.y - p.radius * 0.68),
        Vec2::new(p.radius * 0.85, p.radius * 0.30),
        INK_LIGHT,
    );
    gizmos.circle_2d(p.pos, p.radius, body_col);
    draw_diamond(&mut gizmos, p.pos, p.radius * 0.72, p.radius * 0.72, body_col);
    // 朝向小三角尖
    let f = p.facing.normalize_or_zero();
    let right = Vec2::new(-f.y, f.x);
    gizmos.line_2d(p.pos + f * (p.radius + 7.0), p.pos + f * p.radius + right * 5.0, VERMILION);
    gizmos.line_2d(p.pos + f * (p.radius + 7.0), p.pos + f * p.radius - right * 5.0, VERMILION);
    draw_weapon_lines(&mut gizmos, p.pos, f, sb.weapon_aspect);

    // 脚底多段冲刺充能点（实时余光可读）
    let spacing = 11.0;
    let start_x = p.pos.x - ((p.max_dash_charges as f32 - 1.0) * spacing * 0.5);
    for i in 0..p.max_dash_charges {
        let pip_pos = Vec2::new(start_x + i as f32 * spacing, p.pos.y - p.radius - 9.0);
        if i < p.dash_charges {
            draw_diamond(&mut gizmos, pip_pos, 3.8, 3.8, VERMILION);
            gizmos.circle_2d(pip_pos, 1.8, VERMILION);
        } else {
            draw_diamond(&mut gizmos, pip_pos, 3.5, 3.5, INK_LIGHT);
        }
    }

    if p.is_invulnerable() {
        gizmos.circle_2d(p.pos, p.radius + 5.0, JADE_MAGICK.with_alpha(0.65));
    }
    if p.charge_time > 0.06 {
        let ratio = (p.charge_time / CombatSandbox::CHARGE_THRESHOLD).clamp(0.0, 1.0);
        let ring_color = if ratio >= 1.0 {
            VERMILION
        } else if p.charging_cast {
            THUNDER_GOLD
        } else {
            JADE_MAGICK
        };
        gizmos.circle_2d(p.pos, p.radius + 8.0 + (1.0 - ratio) * 26.0, ring_color);
        if p.charging_cast {
            // 预览 Ω 法阵落点半径
            let preview_pos = p.pos + f * 46.0;
            gizmos.circle_2d(preview_pos, 144.0, ring_color.with_alpha(0.32));
        }
    }
    if view.show_hitbox {
        gizmos.circle_2d(p.pos, p.radius, Color::srgb(0.1, 0.7, 0.2));
    }

    // 8. 斩击弧线 / 闪电链 / 冲击波
    for s in &slashes {
        let ratio = (s.life / s.max_life).clamp(0.0, 1.0);
        let col = s.color.with_alpha(ratio);
        let base = s.dir.to_angle();
        let spread = if s.wide { 1.55 } else { 0.85 };
        draw_arc(&mut gizmos, s.pos, s.radius, base - spread, base + spread, 12, col);
        draw_arc(
            &mut gizmos,
            s.pos,
            s.radius * 0.84,
            base - spread * 0.85,
            base + spread * 0.85,
            10,
            col.with_alpha(ratio * 0.55),
        );
    }
    for b in &bolts {
        let ratio = (b.life / b.max_life).clamp(0.0, 1.0);
        let mid = (b.from + b.to) * 0.5 + Vec2::new(10.0, -8.0);
        let col = THUNDER_GOLD.with_alpha(ratio);
        gizmos.line_2d(b.from, mid, col);
        gizmos.line_2d(mid, b.to, col);
    }
    for r in &rings {
        let progress = 1.0 - (r.life / r.max_life).clamp(0.0, 1.0);
        let rad = r.max_radius * (0.25 + 0.75 * progress);
        gizmos.circle_2d(r.pos, rad, r.color.with_alpha(1.0 - progress));
    }
}
