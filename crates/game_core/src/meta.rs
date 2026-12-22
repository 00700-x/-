use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArcanaCard {
    pub id: String,
    pub name: String,
    pub cost: u32,
    pub desc: String,
}

/// 命格符盘（对标 Arcana + Grasp 容量上限）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArcanaBoard {
    pub capacity: u32,
    pub equipped: HashSet<String>,
}

impl Default for ArcanaBoard {
    fn default() -> Self {
        let mut equipped = HashSet::new();
        equipped.insert("arcana_vitality".into());
        equipped.insert("arcana_dice".into());
        Self {
            capacity: 10,
            equipped,
        }
    }
}

impl ArcanaBoard {
    pub fn used_capacity(&self, catalog: &[ArcanaCard]) -> u32 {
        catalog
            .iter()
            .filter(|c| self.equipped.contains(&c.id))
            .map(|c| c.cost)
            .sum()
    }

    pub fn toggle(&mut self, card_id: &str, catalog: &[ArcanaCard]) -> bool {
        if self.equipped.contains(card_id) {
            self.equipped.remove(card_id);
            return true;
        }
        let Some(card) = catalog.iter().find(|c| c.id == card_id) else {
            return false;
        };
        if self.used_capacity(catalog) + card.cost <= self.capacity {
            self.equipped.insert(card_id.into());
            true
        } else {
            false
        }
    }

    pub fn is_equipped(&self, card_id: &str) -> bool {
        self.equipped.contains(card_id)
    }
}

/// 旧版硬编码基线：仅供 `data_export` 与单元测试使用。
/// 生产运行时以 `assets/data/arcana.ron` 为唯一数据源。
pub fn default_arcana_catalog() -> Vec<ArcanaCard> {
    vec![
        ArcanaCard {
            id: "arcana_vitality".into(),
            name: "长生符".into(),
            cost: 2,
            desc: "初始气血上限 +35".into(),
        },
        ArcanaCard {
            id: "arcana_qi".into(),
            name: "吐纳符".into(),
            cost: 3,
            desc: "真炁自然回复速度 +6 点/秒".into(),
        },
        ArcanaCard {
            id: "arcana_dice".into(),
            name: "天机骰".into(),
            cost: 2,
            desc: "每局重随次数 +2".into(),
        },
        ArcanaCard {
            id: "arcana_swift".into(),
            name: "神行符".into(),
            cost: 2,
            desc: "移动与踏罡疾行速度 +18%".into(),
        },
        ArcanaCard {
            id: "arcana_seal".into(),
            name: "镇狱符".into(),
            cost: 4,
            desc: "Ω 蓄力技与镇山大印伤害 +25%".into(),
        },
        ArcanaCard {
            id: "arcana_wealth".into(),
            name: "招财符".into(),
            cost: 3,
            desc: "开局携带香火钱 +45".into(),
        },
    ]
}

/// 局外永久配置与「人间香火（渐进减伤模式）」/「天劫契」/「跨局功德」
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MetaSettings {
    /// 人间香火（慈悲渡）：开启后每次战死永久 +2% 减伤（上限 80%）
    pub incense_mode_enabled: bool,
    pub incense_stacks: u32,
    /// 天劫契：敌人护甲与血量强化 (+30%)，换取结算功德收益 +50%
    pub oath_hard_armor: bool,
    /// 跨局沉淀的功德香火（用于茶肆永久扩充命格符盘神识上限）
    #[serde(default)]
    pub merit: u32,
}

impl MetaSettings {
    pub const ARCANA_EXPAND_COST: u32 = 120;
    pub const ARCANA_MAX_CAPACITY: u32 = 16;

    pub fn damage_reduction(&self) -> f32 {
        if !self.incense_mode_enabled {
            return 0.0;
        }
        (self.incense_stacks as f32 * 0.02).min(0.80)
    }

    pub fn merit_multiplier(&self) -> f32 {
        if self.oath_hard_armor {
            1.5
        } else {
            1.0
        }
    }

    pub fn record_death(&mut self) {
        if self.incense_mode_enabled {
            self.incense_stacks = (self.incense_stacks + 1).min(40);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arcana_board_enforces_capacity_limit() {
        let catalog = default_arcana_catalog();
        let mut board = ArcanaBoard {
            capacity: 5,
            equipped: HashSet::new(),
        };
        assert!(board.toggle("arcana_seal", &catalog)); // cost 4
        assert!(!board.toggle("arcana_vitality", &catalog)); // 4 + 2 > 5
        assert_eq!(board.used_capacity(&catalog), 4);
        assert!(board.toggle("arcana_seal", &catalog)); // unequip
        assert!(board.toggle("arcana_vitality", &catalog)); // 0 + 2 <= 5
    }

    #[test]
    fn incense_mode_stacks_reduction_up_to_cap() {
        let mut meta = MetaSettings {
            incense_mode_enabled: true,
            incense_stacks: 0,
            oath_hard_armor: false,
            merit: 0,
        };
        meta.record_death();
        assert!((meta.damage_reduction() - 0.02).abs() < 0.001);
        for _ in 0..60 {
            meta.record_death();
        }
        assert!((meta.damage_reduction() - 0.80).abs() < 0.001);
    }
}
