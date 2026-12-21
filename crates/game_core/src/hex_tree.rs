use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HexNode {
    pub id: String,
    pub name: String,
    pub cost: u32,
    pub desc: String,
    /// 需满足的任意前置星位（空表示根节点）
    pub requires_any: Vec<String>,
}

/// 观星台 · 天机卦象星盘（镇山大印分支升级）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HexTreeState {
    pub star_points: u32,
    pub unlocked: HashSet<String>,
}

impl Default for HexTreeState {
    fn default() -> Self {
        Self {
            star_points: 1,
            unlocked: HashSet::new(),
        }
    }
}

impl HexTreeState {
    pub fn is_unlocked(&self, id: &str) -> bool {
        self.unlocked.contains(id)
    }

    pub fn can_unlock(&self, node: &HexNode) -> bool {
        if self.is_unlocked(&node.id) || self.star_points < node.cost {
            return false;
        }
        node.requires_any.is_empty() || node.requires_any.iter().any(|req| self.is_unlocked(req))
    }

    pub fn unlock(&mut self, id: &str, catalog: &[HexNode]) -> bool {
        let Some(node) = catalog.iter().find(|n| n.id == id) else {
            return false;
        };
        if !self.can_unlock(node) {
            return false;
        }
        self.star_points -= node.cost;
        self.unlocked.insert(node.id.clone());
        true
    }

    pub fn charge_multiplier(&self) -> f32 {
        if self.is_unlocked("hex_charge_fast") {
            1.40
        } else {
            1.0
        }
    }

    pub fn seal_radius(&self) -> f32 {
        if self.is_unlocked("hex_radius_wide") {
            410.0
        } else {
            300.0
        }
    }

    pub fn seal_base_damage(&self) -> f32 {
        if self.is_unlocked("hex_power_heavy") {
            190.0
        } else {
            120.0
        }
    }

    pub fn seal_armor_mult(&self) -> f32 {
        if self.is_unlocked("hex_armor_shred") {
            1.65
        } else {
            1.0
        }
    }

    pub fn seal_heal_amount(&self) -> f32 {
        if self.is_unlocked("hex_heal_echo") {
            18.0
        } else {
            0.0
        }
    }
}

/// 旧版硬编码基线：仅供 `data_export` 与单元测试使用。
/// 生产运行时以 `assets/data/hex_tree.ron` 为唯一数据源。
pub fn default_hex_tree_catalog() -> Vec<HexNode> {
    vec![
        HexNode {
            id: "hex_charge_fast".into(),
            name: "星位 · 速引".into(),
            cost: 1,
            desc: "消耗真炁积攒「卦象」速度 +40%".into(),
            requires_any: vec![],
        },
        HexNode {
            id: "hex_radius_wide".into(),
            name: "星位 · 广镇".into(),
            cost: 1,
            desc: "镇山大印震荡范围由 300 扩至 410".into(),
            requires_any: vec!["hex_charge_fast".into()],
        },
        HexNode {
            id: "hex_power_heavy".into(),
            name: "星位 · 千钧".into(),
            cost: 1,
            desc: "镇山大印基础伤害由 120 提至 190".into(),
            requires_any: vec!["hex_charge_fast".into()],
        },
        HexNode {
            id: "hex_armor_shred".into(),
            name: "星位 · 裂岳印".into(),
            cost: 2,
            desc: "镇山大印对护甲目标伤害额外 ×1.65".into(),
            requires_any: vec!["hex_radius_wide".into(), "hex_power_heavy".into()],
        },
        HexNode {
            id: "hex_heal_echo".into(),
            name: "星位 · 还魂余韵".into(),
            cost: 1,
            desc: "释放镇山大印时恢复 18 点气血".into(),
            requires_any: vec!["hex_power_heavy".into()],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_tree_enforces_prerequisites_and_updates_stats() {
        let catalog = default_hex_tree_catalog();
        let mut tree = HexTreeState {
            star_points: 4,
            unlocked: HashSet::new(),
        };

        assert!(!tree.unlock("hex_power_heavy", &catalog));
        assert!(tree.unlock("hex_charge_fast", &catalog));
        assert!(tree.charge_multiplier() > 1.3);

        assert!(tree.unlock("hex_power_heavy", &catalog));
        assert!((tree.seal_base_damage() - 190.0).abs() < 0.01);

        assert!(tree.unlock("hex_armor_shred", &catalog));
        assert!((tree.seal_armor_mult() - 1.65).abs() < 0.01);
        assert_eq!(tree.star_points, 0);
    }
}
