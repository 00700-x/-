use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use game_core::state::RunFlow;

use crate::plugins::combat_sandbox::{PendingInputs, SandboxRes};

/// 移动端触控虚拟摇杆与技能按键状态
/// 安卓 / iOS 默认启用；桌面端可按 F4 切换预览与调试
#[derive(Resource)]
pub struct TouchControlsState {
    pub enabled: bool,
    pub move_vec: Vec2,
    pub attack_held: bool,
    pub special_held: bool,
    pub dash_held: bool,
    joystick_touch_id: Option<u64>,
    joystick_origin: Vec2,
    joystick_knob: Vec2,
}

impl Default for TouchControlsState {
    fn default() -> Self {
        #[cfg(target_arch = "wasm32")]
        let default_enabled = web_sys::window()
            .map(|w| w.navigator().max_touch_points() > 0)
            .unwrap_or(false);
        #[cfg(not(target_arch = "wasm32"))]
        let default_enabled = cfg!(any(target_os = "android", target_os = "ios"));

        Self {
            enabled: default_enabled,
            move_vec: Vec2::ZERO,
            attack_held: false,
            special_held: false,
            dash_held: false,
            joystick_touch_id: None,
            joystick_origin: Vec2::ZERO,
            joystick_knob: Vec2::ZERO,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchAction {
    Attack,
    Special,
    Cast,
    Dash,
    Hex,
    OpenBuild,
    OpenHexTree,
}

#[derive(Component)]
struct TouchUiRoot;

#[derive(Component)]
struct TouchActionButton(TouchAction);

#[derive(Component)]
struct TouchJoystickKnob;

pub struct TouchControlsPlugin;

impl Plugin for TouchControlsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TouchControlsState>()
            .add_systems(Startup, setup_touch_ui)
            .add_systems(
                Update,
                (
                    toggle_touch_ui_key,
                    sync_touch_ui_visibility,
                    handle_touch_joystick,
                    handle_touch_buttons,
                    update_joystick_knob_visual,
                ),
            );
    }
}

fn setup_touch_ui(mut commands: Commands) {
    let ink = Color::srgba(0.14, 0.13, 0.12, 0.85);
    let paper = Color::srgba(0.95, 0.93, 0.88, 0.62);
    let vermilion = Color::srgba(0.76, 0.20, 0.16, 0.72);
    let gold = Color::srgba(0.84, 0.64, 0.24, 0.72);

    commands
        .spawn((
            TouchUiRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|root| {
            // 左下角：虚拟摇杆底座（留出刘海/圆角安全边距）
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(64.0),
                    bottom: Val::Px(44.0),
                    width: Val::Px(132.0),
                    height: Val::Px(132.0),
                    border: UiRect::all(Val::Px(2.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(paper),
                BorderColor(ink),
                BorderRadius::all(Val::Percent(50.0)),
            ))
            .with_children(|base| {
                base.spawn((
                    TouchJoystickKnob,
                    Node {
                        width: Val::Px(52.0),
                        height: Val::Px(52.0),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(ink),
                    BorderColor(paper),
                    BorderRadius::all(Val::Percent(50.0)),
                ));
            });

            // 右上角：移动端快捷按钮（构筑总览 / 天机星盘）
            root.spawn(Node {
                position_type: PositionType::Absolute,
                top: Val::Px(14.0),
                right: Val::Px(28.0),
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|bar| {
                for &(action, label, bg) in &[
                    (TouchAction::OpenBuild, "BUILD", paper),
                    (TouchAction::OpenHexTree, "STAR", gold),
                ] {
                    bar.spawn((
                        TouchActionButton(action),
                        Button,
                        Node {
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                            border: UiRect::all(Val::Px(1.5)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(bg),
                        BorderColor(ink),
                        BorderRadius::all(Val::Px(6.0)),
                    ))
                    .with_children(|btn| {
                        btn.spawn((
                            Text::new(label),
                            TextFont {
                                font_size: 14.0,
                                ..default()
                            },
                            TextColor(ink),
                        ));
                    });
                }
            });

            // 右下角：技能触控按键集群（留出右侧圆角安全边距）
            let buttons: &[(TouchAction, &str, f32, f32, f32, Color)] = &[
                (TouchAction::Attack, "ATK", 48.0, 40.0, 84.0, vermilion),
                (TouchAction::Special, "SPL", 146.0, 44.0, 68.0, paper),
                (TouchAction::Dash, "DSH", 50.0, 138.0, 68.0, paper),
                (TouchAction::Cast, "CST", 144.0, 126.0, 62.0, paper),
                (TouchAction::Hex, "HEX", 220.0, 98.0, 62.0, gold),
            ];

            for &(action, label, right, bottom, size, bg) in buttons {
                root.spawn((
                    TouchActionButton(action),
                    Button,
                    Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(right),
                        bottom: Val::Px(bottom),
                        width: Val::Px(size),
                        height: Val::Px(size),
                        border: UiRect::all(Val::Px(1.8)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(bg),
                    BorderColor(ink),
                    BorderRadius::all(Val::Percent(50.0)),
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Text::new(label),
                        TextFont {
                            font_size: 16.0,
                            ..default()
                        },
                        TextColor(ink),
                    ));
                });
            }
        });
}

fn toggle_touch_ui_key(keys: Res<ButtonInput<KeyCode>>, mut state: ResMut<TouchControlsState>) {
    if keys.just_pressed(KeyCode::F4) {
        state.enabled = !state.enabled;
        if !state.enabled {
            state.move_vec = Vec2::ZERO;
            state.attack_held = false;
            state.special_held = false;
            state.dash_held = false;
            state.joystick_touch_id = None;
            state.joystick_knob = Vec2::ZERO;
        }
    }
}

fn sync_touch_ui_visibility(
    state: Res<TouchControlsState>,
    sandbox: Res<SandboxRes>,
    mut root_q: Query<&mut Visibility, With<TouchUiRoot>>,
) {
    let show = state.enabled
        && !matches!(sandbox.0.state_stack.flow, RunFlow::Hub | RunFlow::Settlement)
        && !sandbox.0.state_stack.is_combat_paused();
    let vis = if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut root_q {
        *v = vis;
    }
}

fn handle_touch_joystick(
    touches: Res<Touches>,
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_scale: Res<UiScale>,
    sandbox: Res<SandboxRes>,
    mut state: ResMut<TouchControlsState>,
) {
    if !state.enabled
        || matches!(sandbox.0.state_stack.flow, RunFlow::Hub | RunFlow::Settlement)
        || sandbox.0.state_stack.is_combat_paused()
    {
        state.move_vec = Vec2::ZERO;
        state.joystick_knob = Vec2::ZERO;
        state.joystick_touch_id = None;
        return;
    }

    let Ok(window) = windows.get_single() else {
        return;
    };
    let scale = ui_scale.0.max(0.4);
    let half_w = window.width() * 0.5;
    let max_radius = 64.0_f32 * scale;
    let deadzone = 6.0_f32 * scale;

    if state.joystick_touch_id.is_none() {
        for touch in touches.iter_just_pressed() {
            if touch.position().x < half_w {
                state.joystick_touch_id = Some(touch.id());
                state.joystick_origin = touch.position();
                break;
            }
        }
    }

    if let Some(id) = state.joystick_touch_id {
        if let Some(touch) = touches.get_pressed(id) {
            let delta = touch.position() - state.joystick_origin;
            // 屏幕坐标 Y 向下，游戏世界 Y 向上
            let mut dir = Vec2::new(delta.x, -delta.y);
            let len = dir.length();
            if len > deadzone {
                dir = dir / len.max(max_radius);
                state.move_vec = dir.clamp_length_max(1.0);
                state.joystick_knob = delta.clamp_length_max(max_radius * 0.72) / scale;
            } else {
                state.move_vec = Vec2::ZERO;
                state.joystick_knob = delta / scale;
            }
        } else {
            state.joystick_touch_id = None;
            state.move_vec = Vec2::ZERO;
            state.joystick_knob = Vec2::ZERO;
        }
    }
}

fn handle_touch_buttons(
    mut state: ResMut<TouchControlsState>,
    mut pending: ResMut<PendingInputs>,
    mut sandbox: ResMut<SandboxRes>,
    mut debug_ui: ResMut<crate::plugins::debug_panel::DebugUiState>,
    mut query: Query<(&Interaction, &TouchActionButton), Changed<Interaction>>,
) {
    if !state.enabled {
        return;
    }
    for (interaction, btn) in &mut query {
        let pressed = *interaction == Interaction::Pressed;
        match btn.0 {
            TouchAction::Attack => {
                if pressed && !state.attack_held {
                    pending.attack_pressed = true;
                }
                state.attack_held = pressed;
            }
            TouchAction::Special => {
                if pressed && !state.special_held {
                    pending.special_pressed = true;
                }
                state.special_held = pressed;
            }
            TouchAction::Cast => {
                if pressed {
                    pending.cast_pressed = true;
                }
            }
            TouchAction::Dash => {
                if pressed && !state.dash_held {
                    pending.dash_pressed = true;
                }
                state.dash_held = pressed;
            }
            TouchAction::Hex => {
                if pressed {
                    pending.hex_pressed = true;
                }
            }
            TouchAction::OpenBuild => {
                if pressed {
                    debug_ui.build_open = !debug_ui.build_open;
                }
            }
            TouchAction::OpenHexTree => {
                if pressed {
                    if sandbox.0.hex_tree_open {
                        sandbox.0.close_hex_tree();
                    } else if !matches!(
                        sandbox.0.state_stack.flow,
                        RunFlow::Hub | RunFlow::Settlement | RunFlow::MainMenu
                    ) {
                        sandbox.0.open_hex_tree();
                    }
                }
            }
        }
    }
}

fn update_joystick_knob_visual(
    state: Res<TouchControlsState>,
    mut knob_q: Query<&mut Node, With<TouchJoystickKnob>>,
) {
    for mut node in &mut knob_q {
        node.left = Val::Px(state.joystick_knob.x);
        node.top = Val::Px(state.joystick_knob.y);
    }
}
