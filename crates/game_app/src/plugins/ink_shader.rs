use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};
use bevy::sprite::{AlphaMode2d, Material2d, Material2dPlugin};

use crate::plugins::combat_sandbox::SandboxRes;
use game_core::room::layout::BiomeId;

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct InkPaperMaterial {
    #[uniform(0)]
    pub vignette_strength: f32,
    #[uniform(0)]
    pub grain_strength: f32,
    #[uniform(0)]
    pub tint_r: f32,
    #[uniform(0)]
    pub tint_g: f32,
    #[uniform(0)]
    pub tint_b: f32,
    #[uniform(0)]
    pub _pad0: f32,
    #[uniform(0)]
    pub _pad1: f32,
    #[uniform(0)]
    pub _pad2: f32,
}

impl Material2d for InkPaperMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/ink_paper.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Resource)]
struct InkPaperHandle(Handle<InkPaperMaterial>);

pub struct InkShaderPlugin;

impl Plugin for InkShaderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<InkPaperMaterial>::default())
            .add_systems(Startup, spawn_ink_overlay)
            .add_systems(Update, sync_ink_tint);
    }
}

fn spawn_ink_overlay(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<InkPaperMaterial>>,
) {
    let handle = materials.add(InkPaperMaterial {
        vignette_strength: 0.34,
        grain_strength: 0.14,
        tint_r: 0.11,
        tint_g: 0.11,
        tint_b: 0.12,
        _pad0: 0.0,
        _pad1: 0.0,
        _pad2: 0.0,
    });
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(2600.0, 1500.0))),
        MeshMaterial2d(handle.clone()),
        Transform::from_xyz(0.0, 0.0, 80.0),
    ));
    commands.insert_resource(InkPaperHandle(handle));
}

fn sync_ink_tint(
    sandbox: Res<SandboxRes>,
    handle: Res<InkPaperHandle>,
    mut materials: ResMut<Assets<InkPaperMaterial>>,
) {
    let Some(mat) = materials.get_mut(&handle.0) else {
        return;
    };
    let (r, g, b, vig) = match sandbox.0.director.biome {
        BiomeId::GhostMarket => (0.11, 0.11, 0.12, 0.30),
        BiomeId::BloodRiver => (0.07, 0.17, 0.18, 0.36),
        BiomeId::WrongfulCity => (0.20, 0.09, 0.07, 0.38),
        BiomeId::SenluoPalace => (0.10, 0.08, 0.12, 0.42),
        // Route B 上行·登天门：苍白 / 金红反差
        BiomeId::PaperVillage => (0.24, 0.20, 0.18, 0.32),
        BiomeId::ShuRoad => (0.20, 0.23, 0.24, 0.28),
        BiomeId::RuinedYaochi => (0.28, 0.22, 0.12, 0.30),
        BiomeId::SouthGate => (0.32, 0.16, 0.10, 0.34),
    };
    mat.tint_r = r;
    mat.tint_g = g;
    mat.tint_b = b;
    mat.vignette_strength = vig;
}
