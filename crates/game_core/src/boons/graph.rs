use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BoonSlot {
    Attack,
    Special,
    Cast,
    Sprint,
    MagickRegen,
    Passive,
}

impl BoonSlot {
    pub fn is_core(self) -> bool {
        !matches!(self, BoonSlot::Passive)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BoonTier {
    Core,
    Support,
    Infusion,
    Duo,
    Legendary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BoonRarity {
    Common = 0,
    Rare = 1,
    Epic = 2,
    Heroic = 3,
}

impl BoonRarity {
    pub fn multiplier(self) -> f32 {
        match self {
            BoonRarity::Common => 1.0,
            BoonRarity::Rare => 1.25,
            BoonRarity::Epic => 1.55,
            BoonRarity::Heroic => 1.9,
        }
    }

    pub fn upgrade(self) -> Self {
        match self {
            BoonRarity::Common => BoonRarity::Rare,
            BoonRarity::Rare => BoonRarity::Epic,
            BoonRarity::Epic | BoonRarity::Heroic => BoonRarity::Heroic,
        }
    }

    /// 核心槽换神保底升阶：最高升至极品（Epic），防止反复换神刷出绝品通胀；
    /// 若原槽位已是绝品则保留绝品不降级。
    pub fn upgrade_capped_epic(self) -> Self {
        match self {
            BoonRarity::Common => BoonRarity::Rare,
            BoonRarity::Rare => BoonRarity::Epic,
            BoonRarity::Epic => BoonRarity::Epic,
            BoonRarity::Heroic => BoonRarity::Heroic,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BoonRarity::Common => "凡品",
            BoonRarity::Rare => "良品",
            BoonRarity::Epic => "极品",
            BoonRarity::Heroic => "绝品",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BoonPrereq {
    HasBoon(String),
    HasAnyInGod(String),
    HasElementCount { element: String, min: u32 },
    All(Vec<BoonPrereq>),
    Any(Vec<BoonPrereq>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoonDef {
    pub id: String,
    pub name: String,
    pub god: String,
    pub slot: BoonSlot,
    pub tier: BoonTier,
    pub element: String,
    pub summary: String,
    pub prereq: Option<BoonPrereq>,
}

fn default_boon_level() -> u8 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnedBoon {
    pub id: String,
    pub slot: BoonSlot,
    pub god: String,
    pub element: String,
    pub rarity: BoonRarity,
    /// 神敕等级（对标哈迪斯「力量石榴」Lv.1 → Lv.2 → Lv.3...）
    #[serde(default = "default_boon_level")]
    pub level: u8,
}

impl OwnedBoon {
    /// 综合稀有度与石榴等级的效力倍率（每升 1 级 +22%，收益递增清晰）
    pub fn power_multiplier(&self) -> f32 {
        let lvl = self.level.max(1);
        self.rarity.multiplier() * (1.0 + 0.22 * (lvl - 1) as f32)
    }
}

/// 玩家当前局内的赐福构筑
#[derive(Debug, Clone, Default)]
pub struct BoonLoadout {
    pub max_gods: usize,
    pub owned: Vec<OwnedBoon>,
}

impl BoonLoadout {
    pub fn new(max_gods: usize) -> Self {
        Self {
            max_gods,
            owned: Vec::new(),
        }
    }

    pub fn has_boon(&self, id: &str) -> bool {
        self.owned.iter().any(|b| b.id == id)
    }

    pub fn rarity_of(&self, id: &str) -> Option<BoonRarity> {
        self.owned.iter().find(|b| b.id == id).map(|b| b.rarity)
    }

    pub fn level_of(&self, id: &str) -> u8 {
        self.owned
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.level.max(1))
            .unwrap_or(0)
    }

    /// 综合稀有度与等级的综合效力倍率
    pub fn power_of(&self, id: &str) -> Option<f32> {
        self.owned
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.power_multiplier())
    }

    /// 灵石淬炼（力量石榴）：提升指定神敕 1 级，返回升级后等级
    pub fn upgrade_level(&mut self, id: &str) -> Option<u8> {
        let boon = self.owned.iter_mut().find(|b| b.id == id)?;
        boon.level = boon.level.max(1).saturating_add(1).min(9);
        Some(boon.level)
    }

    pub fn core_in_slot(&self, slot: BoonSlot) -> Option<&OwnedBoon> {
        if !slot.is_core() {
            return None;
        }
        self.owned.iter().find(|b| b.slot == slot)
    }

    /// 已签约的神明阵营集合。`"duo"` 是双重/共鸣神敕的占位 god，并不是独立神明，
    /// 不能计入 `max_gods` 名额（否则拿到任意 Duo 就会被锁死在 3 位神）。
    pub fn active_gods(&self) -> HashSet<&str> {
        self.owned
            .iter()
            .map(|b| b.god.as_str())
            .filter(|god| *god != "duo")
            .collect()
    }

    pub fn element_counts(&self) -> HashMap<&str, u32> {
        let mut map = HashMap::new();
        for b in &self.owned {
            *map.entry(b.element.as_str()).or_insert(0) += 1;
        }
        map
    }

    pub fn can_accept_god(&self, god: &str) -> bool {
        if god == "duo" {
            return true;
        }
        let gods = self.active_gods();
        gods.contains(god) || gods.len() < self.max_gods
    }

    pub fn meets_prereq(&self, prereq: &BoonPrereq) -> bool {
        match prereq {
            BoonPrereq::HasBoon(id) => self.has_boon(id),
            BoonPrereq::HasAnyInGod(god) => self.owned.iter().any(|b| b.god == *god),
            BoonPrereq::HasElementCount { element, min } => {
                self.element_counts().get(element.as_str()).copied().unwrap_or(0) >= *min
            }
            BoonPrereq::All(list) => list.iter().all(|p| self.meets_prereq(p)),
            BoonPrereq::Any(list) => list.iter().any(|p| self.meets_prereq(p)),
        }
    }

    /// 运行时复核前置：口径与三选一时一致——**被复核的神敕自身不计入**元素 / 神明 / 持有统计。
    ///
    /// 核心槽允许跨神明替换，替换后元素计数可能回落到前置阈值以下；被动神敕不会被移除，
    /// 因此 `Infusion` 类效果必须用本方法实时复核，而不是只看「是否拥有」。
    pub fn meets_prereq_excluding(&self, prereq: &BoonPrereq, exclude_id: &str) -> bool {
        match prereq {
            BoonPrereq::HasBoon(id) => id != exclude_id && self.has_boon(id),
            BoonPrereq::HasAnyInGod(god) => {
                self.owned.iter().any(|b| b.id != exclude_id && b.god == *god)
            }
            BoonPrereq::HasElementCount { element, min } => {
                let count = self
                    .owned
                    .iter()
                    .filter(|b| b.id != exclude_id && b.element == *element)
                    .count() as u32;
                count >= *min
            }
            BoonPrereq::All(list) => list
                .iter()
                .all(|p| self.meets_prereq_excluding(p, exclude_id)),
            BoonPrereq::Any(list) => list
                .iter()
                .any(|p| self.meets_prereq_excluding(p, exclude_id)),
        }
    }

    /// 装备赐福：若为核心槽位且已有赐福，则替换原槽位（支持升阶稀有度并继承石榴等级）
    pub fn equip(&mut self, def: &BoonDef, rarity: BoonRarity) -> Option<OwnedBoon> {
        let mut final_rarity = rarity;
        let mut inherited_level: u8 = 1;
        let replaced = if def.slot.is_core() {
            if let Some(idx) = self.owned.iter().position(|b| b.slot == def.slot) {
                let old = self.owned.remove(idx);
                // 替换核心槽位时保底升阶，最高止步极品（Epic），防止刷出绝品通胀；同时继承已淬炼等级
                final_rarity = final_rarity.max(old.rarity.upgrade_capped_epic());
                inherited_level = old.level.max(1);
                Some(old)
            } else {
                None
            }
        } else {
            // 同 ID 被动不重复堆叠，仅提升稀有度
            if let Some(existing) = self.owned.iter_mut().find(|b| b.id == def.id) {
                existing.rarity = existing.rarity.max(rarity);
                return None;
            }
            None
        };

        self.owned.push(OwnedBoon {
            id: def.id.clone(),
            slot: def.slot,
            god: def.god.clone(),
            element: def.element.clone(),
            rarity: final_rarity,
            level: inherited_level,
        });
        replaced
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(id: &str, god: &str, slot: BoonSlot, element: &str) -> BoonDef {
        BoonDef {
            id: id.into(),
            name: id.into(),
            god: god.into(),
            slot,
            tier: BoonTier::Core,
            element: element.into(),
            summary: String::new(),
            prereq: None,
        }
    }

    #[test]
    fn duo_boons_do_not_consume_god_slots() {
        let mut loadout = BoonLoadout::new(4);
        loadout.equip(&def("t_a", "thunder", BoonSlot::Attack, "metal"), BoonRarity::Common);
        loadout.equip(&def("t_s", "thunder", BoonSlot::Special, "metal"), BoonRarity::Common);
        loadout.equip(&def("d_p", "dragon", BoonSlot::Passive, "water"), BoonRarity::Common);
        loadout.equip(&def("e_p", "earth", BoonSlot::Passive, "earth"), BoonRarity::Common);
        assert!(loadout.can_accept_god("wood"));

        // 拿到一道双重神敕后，神明集合仍是 3 位，不应挤占第 4 个位置
        loadout.equip(&def("duo_x", "duo", BoonSlot::Passive, "fire"), BoonRarity::Heroic);
        assert_eq!(loadout.active_gods().len(), 3);
        assert!(!loadout.active_gods().contains("duo"));
        assert!(loadout.can_accept_god("wood"), "双重神敕不应占用 4 神名额");

        // 第 4 位神明签下后，第 5 位才应被拒绝；duo 始终可接受
        loadout.equip(&def("w_c", "wood", BoonSlot::Cast, "wood"), BoonRarity::Common);
        assert_eq!(loadout.active_gods().len(), 4);
        assert!(!loadout.can_accept_god("moon"));
        assert!(loadout.can_accept_god("duo"));
        assert!(loadout.can_accept_god("thunder"), "已签约的神明仍可继续加深");
    }

    #[test]
    fn meets_prereq_excluding_ignores_the_checked_boon_itself() {
        let mut loadout = BoonLoadout::new(4);
        loadout.equip(&def("thunder_attack", "thunder", BoonSlot::Attack, "metal"), BoonRarity::Common);
        loadout.equip(&def("thunder_special", "thunder", BoonSlot::Special, "metal"), BoonRarity::Common);
        loadout.equip(&def("thunder_infusion", "thunder", BoonSlot::Passive, "metal"), BoonRarity::Common);

        let metal3 = BoonPrereq::HasElementCount { element: "metal".into(), min: 3 };
        // 总共 3 点金属，但其中 1 点是神敕自身 → 折算后只有 2 点，不满足
        assert_eq!(loadout.element_counts().get("metal").copied(), Some(3));
        assert!(loadout.meets_prereq(&metal3), "旧口径把自身也算进去，会误判为满足");
        assert!(!loadout.meets_prereq_excluding(&metal3, "thunder_infusion"));

        loadout.equip(&def("thunder_cast", "thunder", BoonSlot::Cast, "metal"), BoonRarity::Common);
        assert!(loadout.meets_prereq_excluding(&metal3, "thunder_infusion"));
    }
}
