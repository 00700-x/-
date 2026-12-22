use rand::seq::SliceRandom;
use rand::Rng;

use crate::boons::graph::{BoonDef, BoonLoadout, BoonRarity, BoonTier};
use crate::rng::SeededRngSet;

#[derive(Debug, Clone)]
pub struct DraftOption {
    pub boon: BoonDef,
    pub rarity: BoonRarity,
    pub replaces_existing: Option<String>,
}

/// 生成赐福三选一（支持过滤前置条件、限制阵营池上限、核心槽位替换升阶）
pub fn generate_draft(
    catalog: &[BoonDef],
    loadout: &BoonLoadout,
    rng: &mut SeededRngSet,
    count: usize,
) -> Vec<DraftOption> {
    let mut eligible: Vec<&BoonDef> = catalog
        .iter()
        .filter(|def| !loadout.has_boon(&def.id))
        .filter(|def| loadout.can_accept_god(&def.god))
        .filter(|def| match &def.prereq {
            None => true,
            Some(p) => loadout.meets_prereq(p),
        })
        .collect();

    eligible.shuffle(&mut rng.boon);

    eligible
        .into_iter()
        .take(count)
        .map(|def| {
            let mut rarity = roll_rarity(def.tier, rng);
            let replaces_existing = if def.slot.is_core() {
                loadout.core_in_slot(def.slot).map(|old| {
                    rarity = rarity.max(old.rarity.upgrade_capped_epic());
                    old.id.clone()
                })
            } else {
                None
            };
            DraftOption {
                boon: def.clone(),
                rarity,
                replaces_existing,
            }
        })
        .collect()
}

fn roll_rarity(tier: BoonTier, rng: &mut SeededRngSet) -> BoonRarity {
    if matches!(tier, BoonTier::Duo | BoonTier::Legendary | BoonTier::Infusion) {
        return BoonRarity::Heroic;
    }
    let roll: f32 = rng.boon.gen();
    if roll < 0.08 {
        BoonRarity::Epic
    } else if roll < 0.36 {
        BoonRarity::Rare
    } else {
        BoonRarity::Common
    }
}
