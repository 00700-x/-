use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use game_core::state::RunFlow;

use crate::plugins::combat_sandbox::{PendingInputs, SandboxRes};
use crate::save_store::SavePaths;

/// 移动端触控虚拟摇杆与技能按键状态
/// 安卓 / iOS / 触屏网页默认启用；桌面端可按 F4 切换预览与调试
#[derive(Resource)]
pub struct TouchControlsState {
    pub enabled: bool,
    pub move_vec: Vec2,
    pub attack_held: bool,
    pub special_held: bool,
    pub cast_held: bool,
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
            cast_held: false,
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
    Interact,
    OpenBuild,
    OpenHexTree,
    ToggleHubOverview,
}

#[derive(Component)]
struct TouchUiRoot;

#[derive(Component)]
struct TouchInteractBtnMarker;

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

fn setup_touch_ui(mut commands: Commands, ui_font: Res<crate::plugins::ui_theme::UiFontHandle>) {
    use crate::plugins::ui_theme::palette;
    let font = ui_font.0.clone();
    let ink = palette::BEVY_INK_DEEP;
    let paper = palette::BEVY_PAPER_SOFT;
    let light_text = palette::BEVY_PAPER_LIGHT;
    let vermilion = palette::BEVY_VERMILION_BTN;
    let gold = palette::BEVY_GOLD_BTN;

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
            // 左下角：双圈水墨虚拟摇杆底座
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(64.0),
                    bottom: Val::Px(42.0),
                    width: Val::Px(136.0),
                    height: Val::Px(136.0),
                    border: UiRect::all(Val::Px(2.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(paper),
                BorderColor(palette::BEVY_INK_BORDER),
                BorderRadius::all(Val::Percent(50.0)),
            ))
            .with_children(|base| {
                base.spawn((
                    TouchJoystickKnob,
                    Node {
                        width: Val::Px(54.0),
                        height: Val::Px(54.0),
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(ink),
                    BorderColor(light_text),
                    BorderRadius::all(Val::Percent(50.0)),
                ));
            });

            // 右上角：移动端快捷按钮（构筑总览 / 天机星盘 / 茶肆总览）
            root.spawn(Node {
                position_type: PositionType::Absolute,
                top: Val::Px(14.0),
                right: Val::Px(22.0),
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|bar| {
                for &(action, label, bg, fg) in &[
                    (TouchAction::ToggleHubOverview, "总览", palette::BEVY_PAPER_PANEL, ink),
                    (TouchAction::OpenBuild, "构筑", palette::BEVY_PAPER_PANEL, ink),
                    (TouchAction::OpenHexTree, "星盘", gold, light_text),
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
                        BorderColor(palette::BEVY_INK_BORDER),
                        BorderRadius::all(Val::Px(6.0)),
                    ))
                    .with_children(|btn| {
                        btn.spawn((
                            Text::new(label),
                            TextFont {
                                font: font.clone(),
                                font_size: 14.0,
                                ..default()
                            },
                            TextColor(fg),
                        ));
                    });
                }
            });

            // 哈迪斯上下文「互动」大印（靠近掉落物/房门/NPC/货台/茶肆设施时浮现）
            root.spawn((
                TouchInteractBtnMarker,
                TouchActionButton(TouchAction::Interact),
                Button,
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(56.0),
                    bottom: Val::Px(218.0),
                    padding: UiRect::axes(Val::Px(22.0), Val::Px(10.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(vermilion),
                BorderColor(ink),
                BorderRadius::all(Val::Px(22.0)),
                Visibility::Hidden,
            ))
            .with_children(|btn| {
                btn.spawn((
                    Text::new("互动"),
                    TextFont {
                        font: font.clone(),
                        font_size: 17.0,
                        ..default()
                    },
                    TextColor(light_text),
                ));
            });

            // 右下角：扇形技能印章集群（主攻朱砂大印 + 特技 + 冲刺 + 法阵(可长按Ω) + 镇山印）
            let buttons: &[(TouchAction, &str, f32, f32, f32, f32, Color, Color)] = &[
                (TouchAction::Attack, "斩", 48.0, 38.0, 86.0, 24.0, vermilion, light_text),
                (TouchAction::Special, "诀", 148.0, 42.0, 68.0, 19.0, palette::BEVY_PAPER_PANEL, ink),
                (TouchAction::Dash, "闪", 50.0, 138.0, 68.0, 19.0, palette::BEVY_PAPER_PANEL, ink),
                (TouchAction::Cast, "阵", 146.0, 126.0, 64.0, 18.0, palette::BEVY_PAPER_PANEL, ink),
                (TouchAction::Hex, "印", 224.0, 96.0, 64.0, 18.0, gold, light_text),
            ];

            for &(action, label, right, bottom, size, font_size, bg, fg) in buttons {
                root.spawn((
                    TouchActionButton(action),
                    Button,
                    Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(right),
                        bottom: Val::Px(bottom),
                        width: Val::Px(size),
                        height: Val::Px(size),
                        border: UiRect::all(Val::Px(2.0)),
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
                            font: font.clone(),
                            font_size,
                            ..default()
                        },
                        TextColor(fg),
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
            state.cast_held = false;
            state.dash_held = false;
            state.joystick_touch_id = None;
            state.joystick_knob = Vec2::ZERO;
        }
    }
}

fn sync_touch_ui_visibility(
    state: Res<TouchControlsState>,
    sandbox: Res<SandboxRes>,
    save_paths: Res<SavePaths>,
    mut root_q: Query<&mut Visibility, (With<TouchUiRoot>, Without<TouchInteractBtnMarker>)>,
    mut interact_q: Query<&mut Visibility, (With<TouchInteractBtnMarker>, Without<TouchUiRoot>)>,
) {
    let show = state.enabled
        && sandbox.0.state_stack.flow != RunFlow::Settlement
        && !sandbox.0.state_stack.is_combat_paused();
    let vis = if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut v in &mut root_q {
        *v = vis;
    }

    let has_interact = show
        && sandbox
            .0
            .nearest_interactable(save_paths.pending_run_save.is_some())
            .is_some();
    for mut v in &mut interact_q {
        *v = if has_interact {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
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
        || sandbox.0.state_stack.flow == RunFlow::Settlement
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
                if pressed && !state.cast_held {
                    pending.cast_pressed = true;
                }
                state.cast_held = pressed;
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
            TouchAction::Interact => {
                if pressed {
                    pending.interact_pressed = true;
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
            TouchAction::ToggleHubOverview => {
                if pressed && sandbox.0.state_stack.flow == RunFlow::Hub {
                    sandbox.0.toggle_hub_overview();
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
