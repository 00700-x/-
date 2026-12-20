use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use game_core::action::ActionKind;
use game_core::combat::arena::{
    CombatEvent, CombatSandbox, EnemyAiState, EnemyKind, FrameInput, ARENA_HALF_H, ARENA_HALF_W,
    FIXED_DT,
};
use rand::Rng;

use crate::vfx_rng::VfxRng;

// 水墨配色
const INK_DEEP: Color = Color::srgb(0.11, 0.11, 0.12);
const INK_MID: Color = Color::srgb(0.28, 0.27, 0.26);
const INK_LIGHT: Color = Color::srgba(0.22, 0.22, 0.24, 0.35);
const VERMILION: Color = Color::srgb(0.76, 0.20, 0.16);
const GOLD_ARMOR: Color = Color::srgb(0.76, 0.60, 0.26);
const JADE_MAGICK: Color = Color::srgb(0.22, 0.49, 0.46);
const PAPER_FLASH: Color = Color::srgb(0.98, 0.97, 0.94);

#[derive(Resource)]
pub struct SandboxRes(pub CombatSandbox);

impl Default for SandboxRes {
    fn default() -> Self {
        Self(CombatSandbox::new(0x2026_1220))
    }
}

#[derive(Resource, Default)]
struct PendingInputs {
    attack_pressed: bool,
    special_pressed: bool,
    cast_pressed: bool,
    dash_pressed: bool,
    hex_pressed: bool,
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
struct DashAfterimage {
    life: f32,
    max_life: f32,
}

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
            .add_systems(Update, (capture_input, update_vfx, update_camera_shake, update_hud))
            .add_systems(FixedUpdate, step_sandbox)
            .add_systems(PostUpdate, render_sandbox_gizmos);
    }
}

fn setup_hud(mut commands: Commands) {
    // 顶部极简水墨状态栏
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(14.0),
            left: Val::Px(18.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|parent| {
            // HP 条
            parent
                .spawn((
                    Node {
                        width: Val::Px(240.0),
                        height: Val::Px(12.0),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.11, 0.11, 0.12, 0.12)),
                    BorderColor(INK_DEEP),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        HudHpFill,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(VERMILION),
                    ));
                });

            // Magick 条
            parent
                .spawn((
                    Node {
                        width: Val::Px(200.0),
                        height: Val::Px(8.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.11, 0.11, 0.12, 0.10)),
                    BorderColor(INK_MID),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        HudMagickFill,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(JADE_MAGICK),
                    ));
                });

            // Hex 充能条
            parent
                .spawn((
                    Node {
                        width: Val::Px(160.0),
                        height: Val::Px(6.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.11, 0.11, 0.12, 0.10)),
                    BorderColor(GOLD_ARMOR),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        HudHexFill,
                        Node {
                            width: Val::Percent(0.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(GOLD_ARMOR),
                    ));
                });

            parent.spawn((
                HudStatsText,
                Text::new("Wave 1 | Kills 0"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(INK_DEEP),
            ));
        });

    // 底部操作说明
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(12.0),
            left: Val::Px(18.0),
            ..default()
        },
        Text::new(
            "WASD Move | LMB/J Attack | RMB/K Special | Q/E Cast | Space/Shift Dash/Sprint | F Hex | F1 Debug | F2 Draft | R Reset | H Hitbox",
        ),
        TextFont {
            font_size: 12.5,
            ..default()
        },
        TextColor(INK_MID),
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
) {
    // 赐福三选一覆盖栈激活时冻结战斗模拟
    if sandbox.0.draft_pending {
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

    let mut aim_dir = Vec2::ZERO;
    if let (Ok(window), Ok((camera, cam_tx))) = (windows.get_single(), camera_q.get_single()) {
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
        attack_held: keys.pressed(KeyCode::KeyJ) || mouse.pressed(MouseButton::Left),
        special_pressed: pending.special_pressed,
        special_held: keys.pressed(KeyCode::KeyK) || mouse.pressed(MouseButton::Right),
        cast_pressed: pending.cast_pressed,
        dash_pressed: pending.dash_pressed,
        dash_held: keys.pressed(KeyCode::Space)
            || keys.pressed(KeyCode::ShiftLeft)
            || keys.pressed(KeyCode::ShiftRight),
        hex_pressed: pending.hex_pressed,
    };

    pending.attack_pressed = false;
    pending.special_pressed = false;
    pending.cast_pressed = false;
    pending.dash_pressed = false;
    pending.hex_pressed = false;

    let events = sandbox.0.tick(frame_input);

    // 闪避残影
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
        handle_combat_event(&mut commands, ev, &mut view, &mut vfx_rng);
    }
}

fn handle_combat_event(
    commands: &mut Commands,
    ev: CombatEvent,
    view: &mut ViewState,
    vfx_rng: &mut VfxRng,
) {
    match ev {
        CombatEvent::ActionStarted { kind, pos, dir } => {
            let (radius, color, life, wide) = match kind {
                ActionKind::Attack1 | ActionKind::Attack2 => (98.0, INK_DEEP, 0.16, false),
                ActionKind::Attack3 => (128.0, VERMILION, 0.22, true),
                ActionKind::Special => (135.0, JADE_MAGICK, 0.22, true),
                ActionKind::OmegaAttack => (165.0, VERMILION, 0.30, true),
                ActionKind::OmegaSpecial => (195.0, JADE_MAGICK, 0.34, true),
                ActionKind::Dash | ActionKind::Cast => return,
            };
            if matches!(kind, ActionKind::OmegaAttack | ActionKind::OmegaSpecial) {
                view.shake_intensity = view.shake_intensity.max(9.0);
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
            crit,
            ..
        } => {
            view.shake_intensity = view.shake_intensity.max(if heavy { 6.5 } else { 2.8 });
            spawn_ink_burst(
                commands,
                pos,
                dir,
                if heavy { 10 } else { 5 },
                if armored { GOLD_ARMOR } else if crit { VERMILION } else { INK_DEEP },
                vfx_rng,
            );
            let jitter_x: f32 = vfx_rng.0.gen_range(-14.0..14.0);
            let label = if crit {
                format!("{:.0}!", damage)
            } else {
                format!("{:.0}", damage)
            };
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(jitter_x, 68.0),
                    life: 0.55,
                },
                Text2d::new(label),
                TextFont {
                    font_size: if crit { 25.0 } else if heavy { 22.0 } else { 16.0 },
                    ..default()
                },
                TextColor(if armored { GOLD_ARMOR } else if heavy || crit { VERMILION } else { INK_DEEP }),
                Transform::from_translation((pos + Vec2::new(0.0, 26.0)).extend(20.0)),
            ));
        }
        CombatEvent::ArmorBreak { pos, .. } => {
            view.shake_intensity = view.shake_intensity.max(12.0);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 20, GOLD_ARMOR, vfx_rng);
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(0.0, 82.0),
                    life: 0.85,
                },
                Text2d::new("破甲!"),
                TextFont {
                    font_size: 26.0,
                    ..default()
                },
                TextColor(GOLD_ARMOR),
                Transform::from_translation((pos + Vec2::new(0.0, 42.0)).extend(25.0)),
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
        CombatEvent::CastPlaced { pos, .. } => {
            spawn_ink_burst(commands, pos, Vec2::ZERO, 12, JADE_MAGICK, vfx_rng);
        }
        CombatEvent::HexCast { pos, .. } => {
            view.shake_intensity = view.shake_intensity.max(14.0);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 36, INK_DEEP, vfx_rng);
            spawn_ink_burst(commands, pos, Vec2::ZERO, 18, GOLD_ARMOR, vfx_rng);
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(0.0, 38.0),
                    life: 1.0,
                },
                Text2d::new("玄墨归寂!"),
                TextFont {
                    font_size: 32.0,
                    ..default()
                },
                TextColor(INK_DEEP),
                Transform::from_translation((pos + Vec2::new(0.0, 56.0)).extend(32.0)),
            ));
        }
        CombatEvent::WaveCleared { wave } => {
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(0.0, 22.0),
                    life: 1.1,
                },
                Text2d::new(format!("第 {} 波肃清", wave)),
                TextFont {
                    font_size: 24.0,
                    ..default()
                },
                TextColor(JADE_MAGICK),
                Transform::from_translation(Vec3::new(0.0, 140.0, 30.0)),
            ));
        }
        CombatEvent::WaveSpawned { wave } => {
            commands.spawn((
                FloatingText {
                    vel: Vec2::new(0.0, 22.0),
                    life: 1.2,
                },
                Text2d::new(format!("第 {} 波", wave)),
                TextFont {
                    font_size: 28.0,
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

fn update_hud(
    sandbox: Res<SandboxRes>,
    mut hp_q: Query<&mut Node, (With<HudHpFill>, Without<HudMagickFill>, Without<HudHexFill>)>,
    mut mp_q: Query<&mut Node, (With<HudMagickFill>, Without<HudHpFill>, Without<HudHexFill>)>,
    mut hex_q: Query<&mut Node, (With<HudHexFill>, Without<HudHpFill>, Without<HudMagickFill>)>,
    mut text_q: Query<&mut Text, With<HudStatsText>>,
) {
    let p = &sandbox.0.player;
    if let Ok(mut node) = hp_q.get_single_mut() {
        node.width = Val::Percent((p.hp / p.max_hp * 100.0).clamp(0.0, 100.0));
    }
    if let Ok(mut node) = mp_q.get_single_mut() {
        node.width = Val::Percent((p.magick / p.max_magick * 100.0).clamp(0.0, 100.0));
    }
    if let Ok(mut node) = hex_q.get_single_mut() {
        node.width = Val::Percent((p.hex_charge / p.hex_max_charge * 100.0).clamp(0.0, 100.0));
    }
    if let Ok(mut text) = text_q.get_single_mut() {
        let state_label = if sandbox.0.draft_pending {
            "Boon Draft"
        } else if p.sprinting {
            "Sprint"
        } else if p.charge_time > 0.08 {
            "Charging Omega"
        } else if let Some(act) = &p.action {
            match act.kind {
                ActionKind::Attack1 => "Attack 1",
                ActionKind::Attack2 => "Attack 2",
                ActionKind::Attack3 => "Attack 3",
                ActionKind::Special => "Special",
                ActionKind::Cast => "Cast",
                ActionKind::Dash => "Dash (i-frame)",
                ActionKind::OmegaAttack => "Omega Attack",
                ActionKind::OmegaSpecial => "Omega Special",
            }
        } else {
            "Idle"
        };
        let hex_ready = if p.hex_charge >= p.hex_max_charge {
            " | HEX READY [F]"
        } else {
            ""
        };
        text.0 = format!(
            "Wave {} | Kills {} | Boons {} | {}{}",
            sandbox.0.wave,
            sandbox.0.kills,
            sandbox.0.boons.owned.len(),
            state_label,
            hex_ready
        );
    }
}

fn render_sandbox_gizmos(
    mut gizmos: Gizmos,
    sandbox: Res<SandboxRes>,
    view: Res<ViewState>,
    slashes: Query<&SlashArc>,
    ghosts: Query<(&DashAfterimage, &Transform)>,
) {
    // 1. 竞技场淡墨宣纸框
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

    // 2. 法阵（Cast）
    for z in &sandbox.0.cast_zones {
        let alpha = (z.remaining / 3.2).clamp(0.15, 0.9);
        gizmos.circle_2d(z.pos, z.radius, JADE_MAGICK.with_alpha(alpha * 0.85));
        gizmos.circle_2d(z.pos, z.radius * 0.72, INK_DEEP.with_alpha(alpha * 0.35));
    }

    // 3. 闪避残影
    for (g, tx) in &ghosts {
        let alpha = (g.life / g.max_life).clamp(0.0, 1.0) * 0.45;
        gizmos.circle_2d(tx.translation.truncate(), 16.0, VERMILION.with_alpha(alpha));
    }

    // 4. 敌人（含脚底阴影、前摇预警、护甲外框与血/甲条）
    for e in &sandbox.0.enemies {
        // 阴影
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
                EnemyKind::MeleeGrunt => INK_MID,
                EnemyKind::ArmoredCharger => INK_DEEP,
            }
        };
        gizmos.circle_2d(e.pos, e.radius, body_color);
        gizmos.circle_2d(e.pos, e.radius - 4.0, body_color);

        // 护甲外框
        if let Some(armor) = &e.armor {
            if armor.is_active() {
                gizmos.circle_2d(e.pos, e.radius + 5.0, GOLD_ARMOR);
                gizmos.circle_2d(e.pos, e.radius + 7.5, GOLD_ARMOR.with_alpha(0.55));
            }
        }

        // 前摇预警
        if e.ai_state == EnemyAiState::Windup {
            match e.kind {
                EnemyKind::MeleeGrunt => {
                    gizmos.circle_2d(e.pos, e.radius + 14.0, VERMILION.with_alpha(0.75));
                }
                EnemyKind::ArmoredCharger => {
                    gizmos.line_2d(e.pos, e.pos + e.facing * 180.0, VERMILION.with_alpha(0.8));
                }
            }
        }

        // 简易血条 & 护甲条
        let bar_w = 38.0;
        let hp_y = e.pos.y + e.radius + 13.0;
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
                    GOLD_ARMOR,
                );
            }
        }
    }

    // 5. 玩家（玄墨执笔/剑客）
    let p = &sandbox.0.player;
    gizmos.ellipse_2d(
        Vec2::new(p.pos.x, p.pos.y - p.radius * 0.65),
        Vec2::new(p.radius * 0.95, p.radius * 0.38),
        INK_LIGHT,
    );
    let player_color = if p.flash_timer > 0.0 {
        VERMILION
    } else if p.is_invulnerable() {
        PAPER_FLASH
    } else {
        INK_DEEP
    };
    gizmos.circle_2d(p.pos, p.radius, player_color);
    gizmos.circle_2d(p.pos, p.radius - 4.0, player_color);
    // 朝向朱砂笔锋
    gizmos.line_2d(
        p.pos + p.facing * 8.0,
        p.pos + p.facing * (p.radius + 14.0),
        VERMILION,
    );
    // 蓄力圆环
    if p.charge_time > 0.08 {
        let ratio = (p.charge_time / CombatSandbox::CHARGE_THRESHOLD).clamp(0.0, 1.0);
        let ring_color = if ratio >= 1.0 { VERMILION } else { JADE_MAGICK };
        gizmos.circle_2d(p.pos, p.radius + 8.0 + (1.0 - ratio) * 26.0, ring_color);
    }
    // Hitbox 调试线框
    if view.show_hitbox {
        gizmos.circle_2d(p.pos, p.radius, Color::srgb(0.1, 0.7, 0.2));
        if p.is_invulnerable() {
            gizmos.circle_2d(p.pos, p.radius + 4.0, VERMILION);
        }
    }

    // 6. 水墨斩击弧光
    for s in &slashes {
        let ratio = (s.life / s.max_life).clamp(0.0, 1.0);
        let col = s.color.with_alpha(ratio);
        let base = s.dir.to_angle();
        let spread = if s.wide { 1.6 } else { 0.95 };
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

    // 防止 FIXED_DT 未使用告警
    let _ = FIXED_DT;
}
