//! Route B（上行 · 登天门）真实美术接入层。
//!
//! 设计要点：
//! - **编译期嵌入**：所有 PNG / JPEG 通过 `include_bytes!` 编进二进制，运行时用 `image` crate
//!   解码为 Bevy `Image` 资产，不读取任何外部文件路径（与 `game_core::data_loader` 同一套
//!   路径无关策略，Android APK 内不存在 cwd / 资产目录差异）。
//! - **生态区底图**：按 `director.biome` 切换 4 张 B 线战斗底图，z 放在水墨暗角层（z = 80）之下，
//!   让宣纸暗角、纸纹继续叠加在底图上。
//! - **角色精灵池**：每帧把「B 线四杂兵 + 四 Boss + 主角」同步到对象池；角色 z 放在暗角层之上，
//!   保证高密度弹幕下绝对可读。支持朝向翻转、受击闪白、硬直压暗。
//! - Route A 的敌人暂无美术，仍由 `combat_sandbox::render_sandbox_gizmos` 的占位圆绘制。

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;

use crate::plugins::combat_sandbox::SandboxRes;
use game_core::combat::arena::{CombatSandbox, EnemyAiState, EnemyKind};
use game_core::room::layout::BiomeId;

/// 杂兵精灵高度 = 碰撞半径 × 该系数
pub const MINION_SPRITE_SCALE: f32 = 4.4;
/// Boss 精灵高度系数
pub const BOSS_SPRITE_SCALE: f32 = 5.0;
/// 主角精灵高度系数
pub const HERO_SPRITE_SCALE: f32 = 4.8;
/// 精灵脚底相对逻辑中心的向下偏移（碰撞半径 × 该系数）
pub const FOOT_OFFSET_SCALE: f32 = 0.9;
/// 角色精灵 z：位于水墨暗角层（z = 80）之上
pub const CHARACTER_SPRITE_Z: f32 = 90.0;
/// 场景底图 z：位于水墨暗角层之下
pub const BACKDROP_SPRITE_Z: f32 = -20.0;
/// 底图逻辑宽度（与暗角层同尺寸，覆盖 1280×720 窗口）
pub const BACKDROP_WIDTH: u32 = 1400;
/// 底图逻辑高度
pub const BACKDROP_HEIGHT: u32 = 820;

/// 4 张 B 线生态区底图（顺序固定，供 FromWorld 与测试共用）
pub const ROUTE_B_BACKDROP_BIOMES: [BiomeId; 4] = [
    BiomeId::PaperVillage,
    BiomeId::ShuRoad,
    BiomeId::RuinedYaochi,
    BiomeId::SouthGate,
];

/// 已接入真实美术的角色立绘种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpriteArt {
    PaperEffigy,
    MistCraneMinion,
    FallenSoldier,
    HeavenGuard,
    PaperBrideBoss,
    MistCraneBoss,
    FallenImmortalBoss,
    HeavenMarshalBoss,
    Hero,
}

impl SpriteArt {
    /// 全部立绘（B 线四杂兵 + 四 Boss + 主角）
    pub const ALL: [SpriteArt; 9] = [
        SpriteArt::PaperEffigy,
        SpriteArt::MistCraneMinion,
        SpriteArt::FallenSoldier,
        SpriteArt::HeavenGuard,
        SpriteArt::PaperBrideBoss,
        SpriteArt::MistCraneBoss,
        SpriteArt::FallenImmortalBoss,
        SpriteArt::HeavenMarshalBoss,
        SpriteArt::Hero,
    ];

    /// 资产相对路径（仅用于报错与测试断言，运行时不按路径读取）
    pub fn asset_name(self) -> &'static str {
        match self {
            SpriteArt::PaperEffigy => "textures/route_b/paper_effigy.png",
            SpriteArt::MistCraneMinion => "textures/route_b/mist_crane_minion.png",
            SpriteArt::FallenSoldier => "textures/route_b/fallen_soldier.png",
            SpriteArt::HeavenGuard => "textures/route_b/heaven_guard.png",
            SpriteArt::PaperBrideBoss => "textures/route_b/paper_bride_boss.png",
            SpriteArt::MistCraneBoss => "textures/route_b/mist_crane_boss.png",
            SpriteArt::FallenImmortalBoss => "textures/route_b/fallen_immortal_boss.png",
            SpriteArt::HeavenMarshalBoss => "textures/route_b/heaven_marshal_boss.png",
            SpriteArt::Hero => "textures/hero/ink_wanderer.png",
        }
    }

    /// 编译期嵌入的原始图片字节
    pub fn embedded_bytes(self) -> &'static [u8] {
        match self {
            SpriteArt::PaperEffigy => {
                include_bytes!("../../../../assets/textures/route_b/paper_effigy.png")
            }
            SpriteArt::MistCraneMinion => {
                include_bytes!("../../../../assets/textures/route_b/mist_crane_minion.png")
            }
            SpriteArt::FallenSoldier => {
                include_bytes!("../../../../assets/textures/route_b/fallen_soldier.png")
            }
            SpriteArt::HeavenGuard => {
                include_bytes!("../../../../assets/textures/route_b/heaven_guard.png")
            }
            SpriteArt::PaperBrideBoss => {
                include_bytes!("../../../../assets/textures/route_b/paper_bride_boss.png")
            }
            SpriteArt::MistCraneBoss => {
                include_bytes!("../../../../assets/textures/route_b/mist_crane_boss.png")
            }
            SpriteArt::FallenImmortalBoss => {
                include_bytes!("../../../../assets/textures/route_b/fallen_immortal_boss.png")
            }
            SpriteArt::HeavenMarshalBoss => {
                include_bytes!("../../../../assets/textures/route_b/heaven_marshal_boss.png")
            }
            SpriteArt::Hero => include_bytes!("../../../../assets/textures/hero/ink_wanderer.png"),
        }
    }

    /// 规范画布边长（像素，正方形）
    pub fn canvas_size(self) -> u32 {
        match self {
            SpriteArt::PaperEffigy
            | SpriteArt::MistCraneMinion
            | SpriteArt::FallenSoldier
            | SpriteArt::HeavenGuard => 320,
            SpriteArt::PaperBrideBoss
            | SpriteArt::MistCraneBoss
            | SpriteArt::FallenImmortalBoss
            | SpriteArt::HeavenMarshalBoss => 512,
            SpriteArt::Hero => 384,
        }
    }

    /// 原画默认朝向是否为左（决定 `flip_x` 是否取反）
    pub fn faces_left(self) -> bool {
        matches!(self, SpriteArt::MistCraneMinion)
    }

    /// 把逻辑 `facing` 映射为水平翻转：让角色始终看向移动 / 攻击方向
    pub fn flip_x_for(self, facing: Vec2) -> bool {
        if self.faces_left() {
            facing.x > 0.02
        } else {
            facing.x < -0.02
        }
    }

    /// 敌人种类 → 立绘；Route A 敌人暂无美术返回 `None`
    pub fn from_enemy_kind(kind: EnemyKind) -> Option<Self> {
        match kind {
            EnemyKind::PaperEffigy => Some(SpriteArt::PaperEffigy),
            EnemyKind::MistCraneMinion => Some(SpriteArt::MistCraneMinion),
            EnemyKind::FallenSoldier => Some(SpriteArt::FallenSoldier),
            EnemyKind::HeavenGuard => Some(SpriteArt::HeavenGuard),
            EnemyKind::PaperBrideBoss => Some(SpriteArt::PaperBrideBoss),
            EnemyKind::MistCraneBoss => Some(SpriteArt::MistCraneBoss),
            EnemyKind::FallenImmortalBoss => Some(SpriteArt::FallenImmortalBoss),
            EnemyKind::HeavenMarshalBoss => Some(SpriteArt::HeavenMarshalBoss),
            _ => None,
        }
    }
}

/// 敌人精灵显示高度（世界单位）；无美术的敌人返回 `None`
pub fn enemy_sprite_height(kind: EnemyKind, radius: f32) -> Option<f32> {
    SpriteArt::from_enemy_kind(kind)
        .map(|_| radius * if kind.is_boss() { BOSS_SPRITE_SCALE } else { MINION_SPRITE_SCALE })
}

/// 主角精灵显示高度（世界单位）
pub fn hero_sprite_height(radius: f32) -> f32 {
    radius * HERO_SPRITE_SCALE
}

/// 精灵脚底相对逻辑中心的向下偏移
pub fn sprite_foot_offset(radius: f32) -> f32 {
    radius * FOOT_OFFSET_SCALE
}

/// 生态区 → 底图（Route A 返回 `None`，保留宣纸底色 + 占位绘制）
pub fn backdrop_bytes(biome: BiomeId) -> Option<(&'static str, &'static [u8])> {
    match biome {
        BiomeId::PaperVillage => Some((
            "rooms/route_b/paper_village.jpg",
            include_bytes!("../../../../assets/rooms/route_b/paper_village.jpg"),
        )),
        BiomeId::ShuRoad => Some((
            "rooms/route_b/shu_road.jpg",
            include_bytes!("../../../../assets/rooms/route_b/shu_road.jpg"),
        )),
        BiomeId::RuinedYaochi => Some((
            "rooms/route_b/ruined_yaochi.jpg",
            include_bytes!("../../../../assets/rooms/route_b/ruined_yaochi.jpg"),
        )),
        BiomeId::SouthGate => Some((
            "rooms/route_b/south_gate.jpg",
            include_bytes!("../../../../assets/rooms/route_b/south_gate.jpg"),
        )),
        _ => None,
    }
}

/// 把嵌入的 PNG / JPEG 解码成 sRGB RGBA8 `Image`；解码失败立即 fail-fast
fn decode_embedded(name: &str, bytes: &[u8]) -> Image {
    let decoded = image::load_from_memory(bytes)
        .unwrap_or_else(|e| panic!("[FATAL] 解码美术素材 {} 失败: {e}", name));
    let rgba = decoded.to_rgba8();
    let (w, h) = rgba.dimensions();
    Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

/// 全局美术资源句柄表（启动时由 `FromWorld` 解码并注册进 `Assets<Image>`）
#[derive(Resource)]
pub struct RouteBArt {
    sprites: HashMap<SpriteArt, Handle<Image>>,
    backdrops: HashMap<BiomeId, Handle<Image>>,
}

impl RouteBArt {
    pub fn sprite(&self, art: SpriteArt) -> Option<&Handle<Image>> {
        self.sprites.get(&art)
    }

    pub fn backdrop(&self, biome: BiomeId) -> Option<&Handle<Image>> {
        self.backdrops.get(&biome)
    }
}

impl FromWorld for RouteBArt {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut sprites = HashMap::with_capacity(SpriteArt::ALL.len());
        for art in SpriteArt::ALL {
            let image = decode_embedded(art.asset_name(), art.embedded_bytes());
            let side = art.canvas_size();
            let decoded = image.texture_descriptor.size;
            assert!(
                decoded.width == side && decoded.height == side,
                "[FATAL] 美术素材 {} 实际尺寸 {}x{} 与规范画布 {side}x{side} 不符，请重跑 tools/art_pipeline",
                art.asset_name(),
                decoded.width,
                decoded.height
            );
            sprites.insert(art, images.add(image));
        }
        let mut backdrops = HashMap::with_capacity(ROUTE_B_BACKDROP_BIOMES.len());
        for biome in ROUTE_B_BACKDROP_BIOMES {
            let (name, bytes) = backdrop_bytes(biome).expect("Route B 生态区底图必须齐备");
            backdrops.insert(biome, images.add(decode_embedded(name, bytes)));
        }
        Self { sprites, backdrops }
    }
}

/// 场景底图精灵标记
#[derive(Component)]
struct BackdropSprite;

/// 角色精灵槽位标记
#[derive(Component)]
struct CharacterSprite;

/// 角色精灵对象池：`slots[i]` 对应第 i 个「有美术的敌人」或主角
#[derive(Resource, Default)]
struct CharacterSpritePool {
    slots: Vec<Entity>,
}

pub struct RouteBArtPlugin;

impl Plugin for RouteBArtPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RouteBArt>()
            .init_resource::<CharacterSpritePool>()
            .add_systems(Startup, spawn_backdrop_sprite)
            .add_systems(Update, (sync_backdrop_sprite, sync_character_sprites));
    }
}

/// 单个角色槽位本帧应有的样子
struct DesiredSprite {
    art: SpriteArt,
    pos: Vec2,
    radius: f32,
    height: f32,
    flip_x: bool,
    color: Color,
    z: f32,
}

fn enemy_sprite_tint(flashing: bool, ai_state: EnemyAiState) -> Color {
    if flashing {
        // sRGB > 1 会在线性空间放大数倍：纸面与色块被提亮成暖白、墨线仍保留，
        // 比直接整张过曝成纯白剪影更有受击反馈层次
        Color::srgb(1.75, 1.55, 1.35)
    } else if ai_state == EnemyAiState::Stagger {
        Color::srgb(0.52, 0.50, 0.52)
    } else {
        Color::WHITE
    }
}

fn player_sprite_tint(flashing: bool, invulnerable: bool) -> Color {
    if flashing {
        Color::srgb(2.2, 1.15, 1.0)
    } else if invulnerable {
        Color::srgb(1.45, 1.45, 1.5)
    } else {
        Color::WHITE
    }
}

fn depth_z(pos: Vec2) -> f32 {
    // 越靠下的角色越靠前，形成 2.5D 遮挡关系；整体仍在水墨暗角层之上
    CHARACTER_SPRITE_Z + (pos.y + 400.0).max(0.0) * 0.0004
}

/// 计算本帧应显示的全部角色精灵：有美术的敌人按列表顺序 + 主角垫底
fn desired_sprites(sandbox: &CombatSandbox, art_res: &RouteBArt) -> Vec<DesiredSprite> {
    let mut out = Vec::new();
    for e in &sandbox.enemies {
        let Some(art) = SpriteArt::from_enemy_kind(e.kind) else {
            continue;
        };
        if art_res.sprite(art).is_none() {
            continue;
        }
        let height = enemy_sprite_height(e.kind, e.radius).unwrap_or(e.radius * MINION_SPRITE_SCALE);
        out.push(DesiredSprite {
            art,
            pos: e.pos,
            radius: e.radius,
            height,
            flip_x: art.flip_x_for(e.facing),
            color: enemy_sprite_tint(e.flash_timer > 0.0, e.ai_state),
            z: depth_z(e.pos),
        });
    }

    let p = &sandbox.player;
    if art_res.sprite(SpriteArt::Hero).is_some() {
        out.push(DesiredSprite {
            art: SpriteArt::Hero,
            pos: p.pos,
            radius: p.radius,
            height: hero_sprite_height(p.radius),
            flip_x: SpriteArt::Hero.flip_x_for(p.facing),
            color: player_sprite_tint(p.flash_timer > 0.0, p.is_invulnerable()),
            z: depth_z(p.pos),
        });
    }
    out
}

fn spawn_backdrop_sprite(mut commands: Commands) {
    commands.spawn((
        BackdropSprite,
        Sprite {
            custom_size: Some(Vec2::new(BACKDROP_WIDTH as f32, BACKDROP_HEIGHT as f32)),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, BACKDROP_SPRITE_Z),
        Visibility::Hidden,
    ));
}

fn sync_backdrop_sprite(
    art_res: Res<RouteBArt>,
    sandbox: Res<SandboxRes>,
    mut backdrop_q: Query<(&mut Sprite, &mut Visibility), With<BackdropSprite>>,
) {
    let Ok((mut sprite, mut visibility)) = backdrop_q.get_single_mut() else {
        return;
    };
    match art_res.backdrop(sandbox.0.director.biome) {
        Some(handle) => {
            if sprite.image != *handle {
                sprite.image = handle.clone();
            }
            sprite.custom_size = Some(Vec2::new(BACKDROP_WIDTH as f32, BACKDROP_HEIGHT as f32));
            sprite.color = Color::WHITE;
            *visibility = Visibility::Inherited;
        }
        None => {
            *visibility = Visibility::Hidden;
        }
    }
}

fn sync_character_sprites(
    mut commands: Commands,
    art_res: Res<RouteBArt>,
    sandbox: Res<SandboxRes>,
    mut pool: ResMut<CharacterSpritePool>,
    mut slot_q: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<CharacterSprite>>,
) {
    let desired = desired_sprites(&sandbox.0, &art_res);

    // 1. 池子不够就新生成槽位（出生即带完整组件，不必等下一帧）
    while pool.slots.len() < desired.len() {
        let d = &desired[pool.slots.len()];
        let Some(handle) = art_res.sprite(d.art) else {
            break;
        };
        let entity = commands
            .spawn((
                CharacterSprite,
                Sprite {
                    image: handle.clone(),
                    custom_size: Some(Vec2::splat(d.height)),
                    anchor: Anchor::BottomCenter,
                    color: d.color,
                    flip_x: d.flip_x,
                    ..default()
                },
                Transform::from_xyz(d.pos.x, d.pos.y - sprite_foot_offset(d.radius), d.z),
            ))
            .id();
        pool.slots.push(entity);
    }

    // 2. 逐槽位同步；多余槽位隐藏
    for (i, &entity) in pool.slots.iter().enumerate() {
        let Ok((mut sprite, mut transform, mut visibility)) = slot_q.get_mut(entity) else {
            // 本帧刚生成的槽位还没进入查询，出生时已写好组件
            continue;
        };
        match desired.get(i) {
            Some(d) => {
                if let Some(handle) = art_res.sprite(d.art) {
                    if sprite.image != *handle {
                        sprite.image = handle.clone();
                    }
                }
                sprite.custom_size = Some(Vec2::splat(d.height));
                sprite.anchor = Anchor::BottomCenter;
                sprite.color = d.color;
                sprite.flip_x = d.flip_x;
                transform.translation =
                    Vec3::new(d.pos.x, d.pos.y - sprite_foot_offset(d.radius), d.z);
                *visibility = Visibility::Inherited;
            }
            None => {
                *visibility = Visibility::Hidden;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_sprites_decode_with_transparent_margins() {
        for art in SpriteArt::ALL {
            let img = decode_embedded(art.asset_name(), art.embedded_bytes());
            let side = art.canvas_size();
            assert_eq!(img.texture_descriptor.size.width, side, "{} 宽", art.asset_name());
            assert_eq!(img.texture_descriptor.size.height, side, "{} 高", art.asset_name());
            assert_eq!(
                img.texture_descriptor.format,
                TextureFormat::Rgba8UnormSrgb,
                "{} 像素格式",
                art.asset_name()
            );
            let pixels = img.data.len() / 4;
            assert_eq!(img.data.len(), (side * side * 4) as usize);
            let transparent = img.data.chunks_exact(4).filter(|px| px[3] == 0).count();
            let opaque = img.data.chunks_exact(4).filter(|px| px[3] > 200).count();
            assert!(
                transparent * 4 > pixels,
                "{} 透明留白不足（{transparent}/{pixels}）",
                art.asset_name()
            );
            assert!(
                opaque > pixels / 20,
                "{} 前景过少（{opaque}/{pixels}）",
                art.asset_name()
            );
        }
    }

    #[test]
    fn embedded_backdrops_decode_at_arena_resolution() {
        for biome in ROUTE_B_BACKDROP_BIOMES {
            let (name, bytes) = backdrop_bytes(biome).expect("Route B 生态区应有底图");
            let img = decode_embedded(name, bytes);
            assert_eq!(img.texture_descriptor.size.width, BACKDROP_WIDTH, "{name} 宽");
            assert_eq!(
                img.texture_descriptor.size.height,
                BACKDROP_HEIGHT,
                "{name} 高"
            );
            assert_eq!(img.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb);
        }
        for biome in [
            BiomeId::GhostMarket,
            BiomeId::BloodRiver,
            BiomeId::WrongfulCity,
            BiomeId::SenluoPalace,
        ] {
            assert!(backdrop_bytes(biome).is_none(), "{biome:?} 属 Route A，不应有 B 线底图");
        }
    }

    #[test]
    fn every_route_b_enemy_kind_maps_to_its_own_sprite() {
        let pairs = [
            (EnemyKind::PaperEffigy, SpriteArt::PaperEffigy),
            (EnemyKind::MistCraneMinion, SpriteArt::MistCraneMinion),
            (EnemyKind::FallenSoldier, SpriteArt::FallenSoldier),
            (EnemyKind::HeavenGuard, SpriteArt::HeavenGuard),
            (EnemyKind::PaperBrideBoss, SpriteArt::PaperBrideBoss),
            (EnemyKind::MistCraneBoss, SpriteArt::MistCraneBoss),
            (EnemyKind::FallenImmortalBoss, SpriteArt::FallenImmortalBoss),
            (EnemyKind::HeavenMarshalBoss, SpriteArt::HeavenMarshalBoss),
        ];
        for (kind, art) in pairs {
            assert_eq!(SpriteArt::from_enemy_kind(kind), Some(art));
            assert!(enemy_sprite_height(kind, 20.0).is_some());
        }
        for kind in [
            EnemyKind::PaperGrunt,
            EnemyKind::BronzeYaksha,
            EnemyKind::BlackGuard,
            EnemyKind::WhiteGuard,
            EnemyKind::RiverGod,
            EnemyKind::ZhongKuiBoss,
            EnemyKind::YanluoBoss,
        ] {
            assert_eq!(SpriteArt::from_enemy_kind(kind), None, "{kind:?} 仍走占位绘制");
            assert!(enemy_sprite_height(kind, 20.0).is_none());
        }
    }

    #[test]
    fn sprite_height_prefers_boss_scale_and_flip_follows_facing() {
        let minion = enemy_sprite_height(EnemyKind::HeavenGuard, 20.0).unwrap();
        let boss = enemy_sprite_height(EnemyKind::HeavenMarshalBoss, 20.0).unwrap();
        assert!((minion - 20.0 * MINION_SPRITE_SCALE).abs() < f32::EPSILON);
        assert!((boss - 20.0 * BOSS_SPRITE_SCALE).abs() < f32::EPSILON);

        // 右向原画：朝左才翻转
        assert!(!SpriteArt::Hero.flip_x_for(Vec2::X));
        assert!(SpriteArt::Hero.flip_x_for(-Vec2::X));
        // 左向原画（雾鹤雏）：朝右才翻转
        assert!(SpriteArt::MistCraneMinion.flip_x_for(Vec2::X));
        assert!(!SpriteArt::MistCraneMinion.flip_x_for(-Vec2::X));
    }

    #[test]
    fn tints_mark_flash_and_stagger() {
        assert_eq!(enemy_sprite_tint(false, EnemyAiState::Chase), Color::WHITE);
        assert_ne!(
            enemy_sprite_tint(true, EnemyAiState::Chase),
            Color::WHITE
        );
        assert_ne!(
            enemy_sprite_tint(false, EnemyAiState::Stagger),
            Color::WHITE
        );
        assert_eq!(player_sprite_tint(false, false), Color::WHITE);
        assert_ne!(player_sprite_tint(true, false), Color::WHITE);
        assert_ne!(player_sprite_tint(false, true), Color::WHITE);
    }
}
