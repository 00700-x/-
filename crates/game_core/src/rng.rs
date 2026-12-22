use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// 逻辑层确定性随机数生成器集合（严禁与表现层 VFX 随机混用）
#[derive(Debug, Clone)]
pub struct SeededRngSet {
    pub master_seed: u64,
    pub room: ChaCha8Rng,
    pub boon: ChaCha8Rng,
    pub enemy: ChaCha8Rng,
    pub dialogue: ChaCha8Rng,
    pub crit: ChaCha8Rng,
}

impl SeededRngSet {
    pub fn from_seed(master_seed: u64) -> Self {
        Self {
            master_seed,
            room: ChaCha8Rng::seed_from_u64(master_seed ^ 0xA5A5_1001),
            boon: ChaCha8Rng::seed_from_u64(master_seed ^ 0xA5A5_2002),
            enemy: ChaCha8Rng::seed_from_u64(master_seed ^ 0xA5A5_3003),
            dialogue: ChaCha8Rng::seed_from_u64(master_seed ^ 0xA5A5_4004),
            crit: ChaCha8Rng::seed_from_u64(master_seed ^ 0xA5A5_5005),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::RngCore;

    #[test]
    fn same_seed_is_deterministic_and_isolated() {
        let mut a = SeededRngSet::from_seed(42);
        let mut b = SeededRngSet::from_seed(42);

        let _ = a.room.next_u64();
        let _ = a.crit.next_u64();
        assert_eq!(a.boon.next_u64(), b.boon.next_u64());
        assert_eq!(a.enemy.next_u64(), b.enemy.next_u64());
    }
}
