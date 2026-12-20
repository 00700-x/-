use bevy::prelude::*;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// 表现层独立随机（火星、墨滴飞溅、音高微调、相机抖动等）
/// 严禁流入 game_core 的逻辑随机流
#[derive(Resource)]
pub struct VfxRng(pub ChaCha8Rng);

impl Default for VfxRng {
    fn default() -> Self {
        Self(ChaCha8Rng::from_entropy())
    }
}
