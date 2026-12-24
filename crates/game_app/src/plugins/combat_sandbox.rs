use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use game_core::action::ActionKind;
use game_core::combat::arena::{
    CombatEvent, CombatSandbox, Enemy, EnemyAiState, EnemyKind, FrameInput, HitElement,
    ARENA_HALF_H, ARENA_HALF_W,
};
use game_core::room::layout::{DoorReward, RouteId};
use game_core::state::RunFlow;
use rand::Rng;

use crate::plugins::audio::{PendingSfx, SfxKind};
use crate::plugins::route_b_art::{enemy_sprite_height, sprite_foot_offset, SpriteArt};
use crate::plugins::touch_controls::TouchControlsState;
use crate::vfx_rng::VfxRng;

// 《幽冥停摆》鬼市灯街配色
const INK_DEEP: Color = Color::srgb(0.11, 0.11, 0.12);
const INK_MID: Color = Color::srgb(0.28, 0.27, 0.26);
const INK_LIGHT: Color = Color::srgba(0.22, 0.22, 0.24, 0.35);
const VERMILION: Color = Color::srgb(0.76, 0.20, 0.16);
const THUNDER_GOLD: Color = Color::srgb(0.92, 0.72, 0.20);
const KARMA_FIRE: Color = Color::srgb(0.92, 0.38, 0.12);
const JADE_MAGICK: Color = Color::srgb(0.22, 0.49, 0.46);
const WOOD_THORN: Color = Color::srgb(0.32, 0.62, 0.28);
const PAPER_FLASH: Color = Color::srgb(0.98, 0.97, 0.94);
const SOUL_CYAN: Color = Color::srgb(0.28, 0.74, 0.78);
const STONE_GRAY: Color = Color::srgb(0.40, 0.41, 0.39);

#[derive(Resource)]
pub struct SandboxRes(pub CombatSandbox);

impl Default for SandboxRes {
    fn default() -> Self {
        Self(CombatSandbox::new(0x2026_1220))
    }
}

#[derive(Resource, Default)]
pub struct PendingInputs {
    pub attack_pressed: bool,
    pub special_pressed: bool,
    pub cast_pressed: bool,
    pub dash_pressed: bool,
    pub hex_pressed: bool,
}

#[derive(Resource)]
pub struct ViewState {
    shake_intensity: f32,
    pub show_hitbox: bool,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            shake_intensity: 0.0,
            show_hitbox: false,
        }
    }
}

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
}

#[derive(Component)]
struct HudCombatRoot;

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

pub struct CombatSandboxPlugin;

impl Plugin for CombatSandboxPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(60.0))
            .init_resource::<SandboxRes>()
            .init_resource::<PendingInputs>()
            .init_resource::<ViewState>()
            .add_systems(Startup, setup_hud)
            .add_systems(
                Update,
                (
                    sync_responsive_ui_scale,
                    capture_input,
                    update_vfx,
                    update_camera_shake,
                    update_hud,
                ),
            )
            .add_systems(FixedUpdate, step_sandbox)
            .add_systems(PostUpdate, render_sandbox_gizmos);
    }
}

#[derive(Component)]
struct HudVitalsText;

fn setup_hud(mut commands: Commands, ui_font: Res<crate::plugins::ui_theme::UiFontHandle>) {
    use crate::plugins::ui_theme::palette;
    let font = ui_font.0.clone();

    commands
        .spawn((
            HudCombatRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(14.0),
                left: Val::Px(22.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(9.0)),
                border: UiRect::all(Val::Px(1.2)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            },
            BackgroundColor(palette::BEVY_PAPER_PANEL),
            BorderColor(palette::BEVY_INK_BORDER),
            BorderRadius::all(Val::Px(6.0)),
        ))
        .with_children(|parent| {
            // 第一行：场景与战绩简报（中文水墨字）
            parent.spawn((
                HudStatsText,
                Text::new("鬼市灯街 1/8 · 战斗"),
                TextFont {
                    font: font.clone(),
                    font_size: 13.5,
                    ..default()
                },
                TextColor(palette::BEVY_INK_DEEP),
            ));

            // 气血条（朱砂主条）
            parent
                .spawn((
                    Node {
                        width: Val::Px(248.0),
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

            // 真炁条（石青）与镇山印蓄能条（泥金）并排
            parent
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(8.0),
                    width: Val::Px(248.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Node {
                            width: Val::Px(146.0),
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

            // 数值读数行
            parent.spawn((
                HudVitalsText,
                Text::new("气血 100/100 · 真炁 100 · 印 0%"),
                TextFont {
                    font: font.clone(),
                    font_size: 11.5,
                    ..default()
                },
                TextColor(palette::BEVY_INK_MID),
            ));
        });

    commands.spawn((
        HudControlsHint,
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(12.0),
            left: Val::Px(22.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(palette::BEVY_PAPER_SOFT),
        BorderColor(palette::BEVY_INK_BORDER),
        BorderRadius::all(Val::Px(4.0)),
        Text::new(
            "WASD 移动 · J/左键 普攻 · K/右键 特技 · Q/E 奇门 · 空格 闪避 · F 镇山印 · Tab 构筑 · F3 星盘 · F4 触控",
        ),
        TextFont {
            font,
            font_size: 11.5,
            ..default()
        },
        TextColor(palette::BEVY_INK_MID),
    ));
}

fn capture_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut pending: ResMut<PendingInputs>,
    mut sandbox: ResMut<SandboxRes>,
    mut view: ResMut<ViewState>,
) {
    if keys.just_pressed(KeyCode::KeyJ) || mouse.just_pressed(MouseButton::Left) {
        pending.attack_pressed = true;
    }
    if keys.just_pressed(KeyCode::KeyK) || mouse.just_pressed(MouseButton::Right) {
        pending.special_pressed = true;
    }
    if keys.just_pressed(KeyCode::KeyQ) || keys.just_pressed(KeyCode::KeyE) {
        pending.cast_pressed = true;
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
    if keys.just_pressed(KeyCode::KeyR) {
        sandbox.0.reset();
    }
    if keys.just_pressed(KeyCode::KeyH) {
        view.show_hitbox = !view.show_hitbox;
    }
    // 快捷选门
    if sandbox.0.doors_unlocked && !sandbox.0.state_stack.is_combat_paused() {
        if keys.just_pressed(KeyCode::Digit1) {
            let _ = sandbox.0.enter_door(0);
        } else if keys.just_pressed(KeyCode::Digit2) {
            let _ = sandbox.0.enter_door(1);
        } else if keys.just_pressed(KeyCode::Digit3) {
            let _ = sandbox.0.enter_door(2);
        }
    }
}

fn step_sandbox(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    mut pending: ResMut<PendingInputs>,
    mut sandbox: ResMut<SandboxRes>,
    mut view: ResMut<ViewState>,
    mut vfx_rng: ResMut<VfxRng>,
    mut sfx: ResMut<PendingSfx>,
    touch: Res<TouchControlsState>,
) {
    if matches!(sandbox.0.state_stack.flow, RunFlow::Hub | RunFlow::Settlement)
        || sandbox.0.state_stack.is_combat_paused()
    {
        return;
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
        // 移动端触控自动索敌最近敌人，未刷怪时跟随移动方向
        if let Some(target) = sandbox
            .0
            .enemies
            .iter()
            .min_by(|a, b| {
                a.pos
                    .distance_squared(sandbox.0.player.pos)
                    .total_cmp(&b.pos.distance_squared(sandbox.0.player.pos))
            })
        {
            let d = target.pos - sandbox.0.player.pos;
            if d.length_squared() > 1.0 {
                aim_dir = d.normalize();
            }
        } else if move_dir.length_squared() > 0.01 {
            aim_dir = move_dir.normalize();
        }
    } else if let (Ok(window), Ok((camera, cam_tx))) = (windows.get_single(), camera_q.get_single()) {
        if let Some(cursor) = window.cursor_position() {
            if let Ok(world_pos) = camera.viewport_to_world_2d(cam_tx, cursor) {
                let d = world_pos - sandbox.0.player.pos;
                if d.length_squared() > 1.0 {
                    aim_dir = d.normalize();
                }
            }
        }
    }

    let frame_input = FrameInput {
        move_dir,
        aim_dir,
        attack_pressed: pending.attack_pressed,
        attack_held: keys.pressed(KeyCode::KeyJ)
            || mouse.pressed(MouseButton::Left)
            || touch.attack_held,
        special_pressed: pending.special_pressed,
        special_held: keys.pressed(KeyCode::KeyK)
            || mouse.pressed(MouseButton::Right)
            || touch.special_held,
        cast_pressed: pending.cast_pressed,
        dash_pressed: pending.dash_pressed,
        dash_held: keys.pressed(KeyCode::Space)
            || keys.pressed(KeyCode::ShiftLeft)
            || keys.pressed(KeyCode::ShiftRight)
            || touch.dash_held,
        hex_pressed: pending.hex_pressed,
    };

    pending.attack_pressed = false;
    pending.special_pressed = false;
    pending.cast_pressed = false;
    pending.dash_pressed = false;
    pending.hex_pressed = false;

    let events = sandbox.0.tick(frame_input);

    if let Some(act) = &sandbox.0.player.action {
        if act.kind == ActionKind::Dash && act.frame % 2 == 0 {
            commands.spawn((
                DashAfterimage {
                    life: 0.18,
                    max_life: 0.18,
                },
                Transform::from_translation(sandbox.0.player.pos.extend(1.0)),
            ));
        }
    }

    for ev in events {
        handle_combat_event(&mut commands, ev, &mut view, &mut vfx_rng, &mut sfx);
    }
}

fn handle_combat_event(
    commands: &mut Commands,
    ev: CombatEvent,
    view: &mut ViewState,
    vfx_rng: &mut VfxRng,
    sfx: &mut PendingSfx,
) {
    match ev {
        CombatEvent::ActionStarted { kind, pos, dir } => {
            if !matches!(kind, ActionKind::Dash | ActionKind::Cast | ActionKind::Hex) {
                sfx.0.push(SfxKind::Slash);
            }
            let (radius, color, life, wide) = match kind {
                ActionKind::Attack1 | ActionKind::Attack2 => (98.0, INK_DEEP, 0.16, false),
                ActionKind::Attack3 => (128.0, VERMILION, 0.24, true),
                ActionKind::Special => (165.0, JADE_MAGICK, 0.20, false),
                ActionKind::OmegaAttack => (165.0, VERMILION, 0.30, true),
                ActionKind::OmegaSpecial => (195.0, VERMILION, 0.34, true),
                ActionKind::Dash | ActionKind::Cast | ActionKind::Hex => return,
            };
            if matches!(kind, ActionKind::OmegaAttack | ActionKind::OmegaSpecial) {
                view.shake_intensity = view.shake_intensity.max(9.0);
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
            element_tag,
            ..
        } => {
            sfx.0.push(SfxKind::Hit);
            view.shake_intensity = view.shake_intensity.max(if heavy { 6.0 } else { 2.5 });
            let color = if armored {
                THUNDER_GOLD
            } else {
                match element_tag {
                    HitElement::Thunder => THUNDER_GOLD,
                    HitElement::Fire => KARMA_FIRE,
                    HitElement::CinnabarSeal => VERMILION,
                    HitElement::Ink => INK_DEEP,
                }
            };
            spawn_ink_burst(commands, pos, dir, if heavy { 9 } else { 4 }, color, vfx_rng);
            let jitter_x: f32 = vfx_rng.0.gen_range(-14.0..14.0);
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(jitter_x, 68.0),
                    life: 0.55,
                },
                Text2d::new(format!("{:.0}", damage)),
                TextFont {
                    font_size: if heavy { 22.0 } else { 15.0 },
                    ..default()
                },
                TextColor(color),
                Transform::from_translation((pos + Vec2::new(0.0, 26.0)).extend(20.0)),
            ));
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
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(0.0, 82.0),
                    life: 0.85,
                },
                Text2d::new("BREAK!"),
                TextFont {
                    font_size: 26.0,
                    ..default()
                },
                TextColor(THUNDER_GOLD),
                Transform::from_translation((pos + Vec2::new(0.0, 42.0)).extend(25.0)),
            ));
        }
        CombatEvent::BossAssist { pos, .. } => {
            view.shake_intensity = view.shake_intensity.max(9.0);
            commands.spawn(ShockwaveRing {
                pos,
                max_radius: 150.0,
                life: 0.36,
                max_life: 0.36,
                color: SOUL_CYAN,
            });
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(0.0, 42.0),
                    life: 0.95,
                },
                Text2d::new("ASSIST!"),
                TextFont {
                    font_size: 24.0,
                    ..default()
                },
                TextColor(SOUL_CYAN),
                Transform::from_translation((pos + Vec2::new(0.0, 48.0)).extend(28.0)),
            ));
        }
        CombatEvent::EnemyKilled { pos, .. } => {
            spawn_ink_burst(commands, pos, Vec2::ZERO, 14, INK_DEEP, vfx_rng);
        }
        CombatEvent::PlayerHit { pos, damage } => {
            view.shake_intensity = view.shake_intensity.max(8.5);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 10, VERMILION, vfx_rng);
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(0.0, 62.0),
                    life: 0.6,
                },
                Text2d::new(format!("-{:.0}", damage)),
                TextFont {
                    font_size: 20.0,
                    ..default()
                },
                TextColor(VERMILION),
                Transform::from_translation((pos + Vec2::new(0.0, 30.0)).extend(22.0)),
            ));
        }
        CombatEvent::CastPlaced {
            pos,
            is_fire,
            is_thunder,
            is_wood,
            ..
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
            spawn_ink_burst(commands, pos, Vec2::ZERO, 12, color, vfx_rng);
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
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(0.0, 38.0),
                    life: 1.0,
                },
                Text2d::new("MOUNTAIN SEAL!"),
                TextFont {
                    font_size: 30.0,
                    ..default()
                },
                TextColor(VERMILION),
                Transform::from_translation((pos + Vec2::new(0.0, 56.0)).extend(32.0)),
            ));
        }
        CombatEvent::RoomCleared { .. } => {
            sfx.0.push(SfxKind::RoomClear);
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(0.0, 18.0),
                    life: 1.4,
                },
                Text2d::new("DOORS OPEN [1/2/3]"),
                TextFont {
                    font_size: 24.0,
                    ..default()
                },
                TextColor(JADE_MAGICK),
                Transform::from_translation(Vec3::new(0.0, 150.0, 30.0)),
            ));
        }
        CombatEvent::RoomEntered { depth, total, .. } => {
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(0.0, 18.0),
                    life: 1.2,
                },
                Text2d::new(format!("Room {}/{}", depth, total)),
                TextFont {
                    font_size: 24.0,
                    ..default()
                },
                TextColor(INK_DEEP),
                Transform::from_translation(Vec3::new(0.0, 120.0, 30.0)),
            ));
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
        let size = vfx_rng.0.gen_range(3.0..7.5);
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

fn update_camera_shake(
    time: Res<Time>,
    mut view: ResMut<ViewState>,
    mut vfx_rng: ResMut<VfxRng>,
    mut cam_q: Query<&mut Transform, With<Camera2d>>,
) {
    let Ok(mut tx) = cam_q.get_single_mut() else {
        return;
    };
    if view.shake_intensity > 0.1 {
        let ox = vfx_rng.0.gen_range(-view.shake_intensity..view.shake_intensity);
        let oy = vfx_rng.0.gen_range(-view.shake_intensity..view.shake_intensity);
        tx.translation.x = ox;
        tx.translation.y = oy;
        view.shake_intensity = (view.shake_intensity - 42.0 * time.delta_secs()).max(0.0);
    } else {
        tx.translation.x = 0.0;
        tx.translation.y = 0.0;
    }
}

fn sync_responsive_ui_scale(
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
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

fn update_hud(
    sandbox: Res<SandboxRes>,
    touch: Option<Res<crate::plugins::touch_controls::TouchControlsState>>,
    mut clear_color: ResMut<ClearColor>,
    mut hud_root_q: Query<&mut Visibility, (With<HudCombatRoot>, Without<HudControlsHint>)>,
    mut hint_q: Query<&mut Visibility, (With<HudControlsHint>, Without<HudCombatRoot>)>,
    mut hp_q: Query<&mut Node, (With<HudHpFill>, Without<HudMagickFill>, Without<HudHexFill>)>,
    mut mp_q: Query<&mut Node, (With<HudMagickFill>, Without<HudHpFill>, Without<HudHexFill>)>,
    mut hex_q: Query<&mut Node, (With<HudHexFill>, Without<HudHpFill>, Without<HudMagickFill>)>,
    mut text_q: Query<&mut Text, (With<HudStatsText>, Without<HudVitalsText>)>,
    mut vitals_q: Query<&mut Text, (With<HudVitalsText>, Without<HudStatsText>)>,
) {
    let in_menu = matches!(
        sandbox.0.state_stack.flow,
        game_core::state::RunFlow::Hub | game_core::state::RunFlow::Settlement
    );
    let touch_on = touch.as_ref().is_some_and(|t| t.enabled);
    for mut vis in &mut hud_root_q {
        *vis = if in_menu {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    for mut vis in &mut hint_q {
        *vis = if in_menu || touch_on {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }

    clear_color.0 = match sandbox.0.director.biome {
        game_core::room::layout::BiomeId::GhostMarket => Color::srgb(0.95, 0.94, 0.91),
        game_core::room::layout::BiomeId::BloodRiver => Color::srgb(0.86, 0.91, 0.91),
        game_core::room::layout::BiomeId::WrongfulCity => Color::srgb(0.94, 0.89, 0.85),
        game_core::room::layout::BiomeId::SenluoPalace => Color::srgb(0.89, 0.87, 0.90),
        game_core::room::layout::BiomeId::PaperVillage => Color::srgb(0.97, 0.94, 0.93),
        game_core::room::layout::BiomeId::ShuRoad => Color::srgb(0.94, 0.95, 0.96),
        game_core::room::layout::BiomeId::RuinedYaochi => Color::srgb(0.96, 0.93, 0.84),
        game_core::room::layout::BiomeId::SouthGate => Color::srgb(0.96, 0.90, 0.84),
    };
    let p = &sandbox.0.player;
    if let Ok(mut node) = hp_q.get_single_mut() {
        node.width = Val::Percent((p.hp / p.max_hp * 100.0).clamp(0.0, 100.0));
    }
    if let Ok(mut node) = mp_q.get_single_mut() {
        node.width = Val::Percent((p.magick / p.max_magick * 100.0).clamp(0.0, 100.0));
    }
    let hex_pct = (p.hex_charge / p.hex_max_charge * 100.0).clamp(0.0, 100.0);
    if let Ok(mut node) = hex_q.get_single_mut() {
        node.width = Val::Percent(hex_pct);
    }
    if let Ok(mut text) = text_q.get_single_mut() {
        text.0 = format!(
            "{} {}/{} · {}  |  香火 {} · 敕 {} · 斩 {}",
            sandbox.0.director.biome.display_name(),
            sandbox.0.director.depth,
            sandbox.0.director.total_rooms,
            sandbox.0.current_room.kind.label(),
            sandbox.0.coins,
            sandbox.0.boons.owned.len(),
            sandbox.0.kills,
        );
    }
    if let Ok(mut vitals) = vitals_q.get_single_mut() {
        let seal_status = if p.hex_charge >= p.hex_max_charge {
            "镇山印已满 [F]".to_owned()
        } else {
            format!("印 {:.0}%", hex_pct)
        };
        vitals.0 = format!(
            "气血 {:.0}/{:.0} · 真炁 {:.0} · {}",
            p.hp.max(0.0),
            p.max_hp,
            p.magick.max(0.0),
            seal_status
        );
    }
}

fn door_color(reward: DoorReward) -> Color {
    match reward {
        DoorReward::BoonThunder => THUNDER_GOLD,
        DoorReward::BoonStove => KARMA_FIRE,
        DoorReward::BoonDragon => SOUL_CYAN,
        DoorReward::BoonWood => WOOD_THORN,
        DoorReward::BoonEarth => Color::srgb(0.52, 0.44, 0.30),
        DoorReward::BoonMoon => Color::srgb(0.72, 0.78, 0.92),
        DoorReward::IncenseCoin => Color::srgb(0.75, 0.56, 0.18),
        DoorReward::HealTea => JADE_MAGICK,
        DoorReward::Shop => SOUL_CYAN,
        DoorReward::Npc => Color::srgb(0.55, 0.42, 0.72),
        DoorReward::Boss => VERMILION,
        DoorReward::NextBiome => SOUL_CYAN,
        DoorReward::NoReward => INK_LIGHT,
    }
}

/// 尚无真实美术的敌人（Route A 全部 + 黑白无常 / 河伯 / 钟馗 / 阎罗）的 Gizmos 占位绘制
fn draw_enemy_placeholder(gizmos: &mut Gizmos, e: &Enemy) {
    gizmos.ellipse_2d(
        Vec2::new(e.pos.x, e.pos.y - e.radius * 0.65),
        Vec2::new(e.radius * 0.95, e.radius * 0.38),
        INK_LIGHT,
    );

    let body_color = if e.flash_timer > 0.0 {
        PAPER_FLASH
    } else if e.ai_state == EnemyAiState::Stagger {
        Color::srgb(0.45, 0.42, 0.38)
    } else {
        match e.kind {
            EnemyKind::PaperGrunt => INK_MID,
            EnemyKind::BronzeYaksha => INK_DEEP,
            EnemyKind::BlackGuard => Color::srgb(0.06, 0.06, 0.08),
            EnemyKind::WhiteGuard => PAPER_FLASH,
            EnemyKind::RiverGod => Color::srgb(0.14, 0.34, 0.38),
            EnemyKind::ZhongKuiBoss => Color::srgb(0.32, 0.14, 0.12),
            EnemyKind::YanluoBoss => Color::srgb(0.14, 0.08, 0.16),
            // 其余种类均已接入真实美术，不会再进入占位绘制
            _ => INK_MID,
        }
    };
    gizmos.circle_2d(e.pos, e.radius, body_color);
    gizmos.circle_2d(e.pos, e.radius - 4.0, body_color);
    if e.kind == EnemyKind::WhiteGuard {
        gizmos.circle_2d(e.pos, e.radius, INK_DEEP);
        gizmos.circle_2d(e.pos, e.radius * 0.45, SOUL_CYAN);
    } else if e.kind == EnemyKind::BlackGuard {
        gizmos.circle_2d(e.pos, e.radius * 0.45, VERMILION);
    } else if e.kind == EnemyKind::RiverGod {
        gizmos.circle_2d(e.pos, e.radius - 8.0, SOUL_CYAN);
        gizmos.circle_2d(e.pos, e.radius * 0.4, VERMILION);
    } else if e.kind == EnemyKind::ZhongKuiBoss {
        gizmos.circle_2d(e.pos, e.radius - 8.0, KARMA_FIRE);
        gizmos.circle_2d(e.pos, e.radius * 0.42, THUNDER_GOLD);
    } else if e.kind == EnemyKind::YanluoBoss {
        gizmos.circle_2d(e.pos, e.radius - 6.0, THUNDER_GOLD);
        gizmos.circle_2d(e.pos, e.radius - 12.0, VERMILION);
        gizmos.circle_2d(e.pos, e.radius * 0.35, PAPER_FLASH);
    }
}

fn render_sandbox_gizmos(
    mut gizmos: Gizmos,
    sandbox: Res<SandboxRes>,
    view: Res<ViewState>,
    slashes: Query<&SlashArc>,
    bolts: Query<&LightningBoltVfx>,
    rings: Query<&ShockwaveRing>,
    ghosts: Query<(&DashAfterimage, &Transform)>,
) {
    // 1. 鬼市灯街边界
    gizmos.rect_2d(
        Isometry2d::IDENTITY,
        Vec2::new(ARENA_HALF_W * 2.0, ARENA_HALF_H * 2.0),
        INK_MID,
    );
    gizmos.rect_2d(
        Isometry2d::IDENTITY,
        Vec2::new(ARENA_HALF_W * 2.0 - 12.0, ARENA_HALF_H * 2.0 - 12.0),
        INK_LIGHT,
    );

    // 2. 红白纸灯笼环境点缀（Route B 已有手绘底图灯笼，不再叠加占位圆）
    if sandbox.0.director.biome.route() == RouteId::Underworld {
        for (i, lpos) in sandbox.0.current_room.lanterns.iter().enumerate() {
            let col = if i % 2 == 0 { VERMILION } else { PAPER_FLASH };
            gizmos.circle_2d(*lpos, 16.0, col.with_alpha(0.18));
            gizmos.circle_2d(*lpos, 7.0, col.with_alpha(0.75));
        }
    }

    // 3. 手工石柱/摊位障碍物
    for obs in &sandbox.0.current_room.obstacles {
        let size = obs.half_size * 2.0;
        gizmos.rect_2d(Isometry2d::from_translation(obs.center), size, STONE_GRAY);
        gizmos.rect_2d(
            Isometry2d::from_translation(obs.center),
            size - Vec2::splat(8.0),
            INK_MID,
        );
    }

    // 4. 北墙多门奖励预告
    if sandbox.0.doors_unlocked {
        for d in &sandbox.0.doors {
            let col = door_color(d.reward);
            gizmos.rect_2d(Isometry2d::from_translation(d.pos), Vec2::new(76.0, 28.0), col);
            gizmos.circle_2d(d.pos + Vec2::new(0.0, -24.0), 10.0, col.with_alpha(0.85));
        }
    }

    // 5. 滞留墨迹 & 火墙 & 奇门阵
    for puddle in &sandbox.0.ink_puddles {
        let a = (puddle.remaining / 4.0).clamp(0.1, 0.45);
        gizmos.circle_2d(puddle.pos, puddle.radius, INK_DEEP.with_alpha(a));
        gizmos.circle_2d(puddle.pos, puddle.radius * 0.55, INK_DEEP.with_alpha(a * 0.7));
    }
    for fp in &sandbox.0.fire_patches {
        let a = (fp.remaining / 2.2).clamp(0.15, 0.85);
        gizmos.circle_2d(fp.pos, fp.radius, KARMA_FIRE.with_alpha(a));
        gizmos.circle_2d(fp.pos, fp.radius * 0.55, THUNDER_GOLD.with_alpha(a * 0.7));
    }
    for z in &sandbox.0.cast_zones {
        let alpha = (z.remaining / 3.4).clamp(0.2, 0.9);
        let col = if z.is_fire {
            KARMA_FIRE
        } else if z.is_thunder {
            THUNDER_GOLD
        } else if z.is_wood {
            WOOD_THORN
        } else {
            JADE_MAGICK
        };
        gizmos.circle_2d(z.pos, z.radius, col.with_alpha(alpha * 0.9));
        gizmos.circle_2d(z.pos, z.radius * 0.72, INK_DEEP.with_alpha(alpha * 0.35));
    }

    // 6. 白无常魂符弹幕
    for proj in &sandbox.0.projectiles {
        gizmos.circle_2d(proj.pos, proj.radius, SOUL_CYAN);
        gizmos.circle_2d(proj.pos, proj.radius * 0.5, PAPER_FLASH);
    }

    // 7. 缩地成寸残影
    for (g, tx) in &ghosts {
        let alpha = (g.life / g.max_life).clamp(0.0, 1.0) * 0.45;
        gizmos.circle_2d(tx.translation.truncate(), 16.0, VERMILION.with_alpha(alpha));
    }

    // 8. 敌人与黑白无常 Boss
    for e in &sandbox.0.enemies {
        // 已接入真实美术的 B 线敌人由精灵绘制本体（route_b_art），占位圆与投影只留给尚无美术的敌人
        if SpriteArt::from_enemy_kind(e.kind).is_none() {
            draw_enemy_placeholder(&mut gizmos, e);
        }

        if let Some(armor) = &e.armor {
            if armor.is_active() {
                gizmos.circle_2d(e.pos, e.radius + 5.0, THUNDER_GOLD);
                gizmos.circle_2d(e.pos, e.radius + 7.5, THUNDER_GOLD.with_alpha(0.55));
            }
        }
        if e.shock_timer > 0.0 {
            gizmos.circle_2d(e.pos, e.radius + 3.0, THUNDER_GOLD.with_alpha(0.85));
        }
        if e.karma_fire_stacks > 0 {
            gizmos.circle_2d(e.pos, e.radius + 9.0, KARMA_FIRE.with_alpha(0.75));
        }
        if e.ink_mark_timer > 0.0 {
            gizmos.circle_2d(e.pos, e.radius * 0.45, PAPER_FLASH.with_alpha(0.55));
        }

        if e.ai_state == EnemyAiState::Windup {
            match e.kind {
                EnemyKind::PaperGrunt => {
                    gizmos.circle_2d(e.pos, e.radius + 14.0, VERMILION.with_alpha(0.75));
                }
                EnemyKind::BronzeYaksha | EnemyKind::BlackGuard => {
                    gizmos.line_2d(e.pos, e.pos + e.facing * 200.0, VERMILION.with_alpha(0.85));
                }
                EnemyKind::WhiteGuard => {
                    gizmos.line_2d(e.pos, e.pos + e.facing * 260.0, SOUL_CYAN.with_alpha(0.85));
                }
                EnemyKind::RiverGod => {
                    gizmos.circle_2d(e.pos, e.radius + 26.0, SOUL_CYAN.with_alpha(0.85));
                    gizmos.line_2d(e.pos, e.pos + e.facing * 220.0, VERMILION.with_alpha(0.75));
                }
                EnemyKind::ZhongKuiBoss => {
                    gizmos.circle_2d(e.pos, e.radius + 28.0, KARMA_FIRE.with_alpha(0.90));
                    gizmos.line_2d(e.pos, e.pos + e.facing * 240.0, THUNDER_GOLD.with_alpha(0.85));
                }
                EnemyKind::YanluoBoss => {
                    gizmos.circle_2d(e.pos, e.radius + 34.0, VERMILION.with_alpha(0.95));
                    gizmos.circle_2d(e.pos, e.radius + 22.0, THUNDER_GOLD.with_alpha(0.85));
                }
                _ => {
                    gizmos.circle_2d(e.pos, e.radius + 30.0, THUNDER_GOLD.with_alpha(0.9));
                    gizmos.circle_2d(e.pos, e.radius + 18.0, VERMILION.with_alpha(0.85));
                }
            }
        }

        let bar_w = if e.kind.is_boss() { 64.0 } else { 38.0 };
        // 有立绘的敌人血条浮在精灵头顶之上，避免压住角色；占位圆敌人保持原位置
        let hp_y = match enemy_sprite_height(e.kind, e.radius) {
            Some(height) => e.pos.y - sprite_foot_offset(e.radius) + height + 6.0,
            None => e.pos.y + e.radius + 13.0,
        };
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
                let ar_y = hp_y + 5.0;
                let ar_ratio = (armor.current / armor.max).clamp(0.0, 1.0);
                gizmos.line_2d(
                    Vec2::new(e.pos.x - bar_w * 0.5, ar_y),
                    Vec2::new(e.pos.x - bar_w * 0.5 + bar_w * ar_ratio, ar_y),
                    THUNDER_GOLD,
                );
            }
        }
    }

    // 9. 主角：本体由「墨衣行者」精灵绘制（见 route_b_art），这里只保留朝向笔锋与蓄力环
    let p = &sandbox.0.player;
    gizmos.line_2d(
        p.pos + p.facing * (p.radius * 2.35),
        p.pos + p.facing * (p.radius * 3.05),
        VERMILION.with_alpha(0.7),
    );
    if p.charge_time > 0.08 {
        let ratio = (p.charge_time / CombatSandbox::CHARGE_THRESHOLD).clamp(0.0, 1.0);
        let ring_color = if ratio >= 1.0 { VERMILION } else { JADE_MAGICK };
        gizmos.circle_2d(p.pos, p.radius + 8.0 + (1.0 - ratio) * 26.0, ring_color);
    }
    if view.show_hitbox {
        gizmos.circle_2d(p.pos, p.radius, Color::srgb(0.1, 0.7, 0.2));
        if p.is_invulnerable() {
            gizmos.circle_2d(p.pos, p.radius + 4.0, VERMILION);
        }
    }

    // 10. 斩击弧光 / 闪电 / 冲击波
    for s in &slashes {
        let ratio = (s.life / s.max_life).clamp(0.0, 1.0);
        let col = s.color.with_alpha(ratio);
        let base = s.dir.to_angle();
        let spread = if s.wide { 1.6 } else { 0.85 };
        let steps = 10;
        let mut prev = s.pos + Vec2::from_angle(base - spread) * s.radius;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let a = base - spread + spread * 2.0 * t;
            let next = s.pos + Vec2::from_angle(a) * s.radius;
            gizmos.line_2d(prev, next, col);
            prev = next;
        }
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
