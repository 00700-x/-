use crate::boons::graph::{BoonDef, BoonPrereq, BoonSlot, BoonTier};

/// 《幽冥停摆》阶段 2 首发双神明阵营：
/// 1) 雷部天尊（金 / 雷）：高频连锁、破甲、感电、金系共鸣
/// 2) 司灶神君 / 祝融（火）：业火叠层、引爆、火墙、炼丹炉降防
/// + 2 个跨系双重神敕（Duo）+ 1 个传说神敕（Legendary）
pub fn default_boon_catalog() -> Vec<BoonDef> {
    vec![
        // ===== 雷部天尊（thunder / metal）=====
        BoonDef {
            id: "thunder_attack".into(),
            name: "招式敕 · 惊蛰".into(),
            god: "thunder".into(),
            slot: BoonSlot::Attack,
            tier: BoonTier::Core,
            element: "metal".into(),
            summary: "普攻命中触发连锁天雷，弹射周围最多 3 名敌人".into(),
            prereq: None,
        },
        BoonDef {
            id: "thunder_special".into(),
            name: "绝技敕 · 劈山".into(),
            god: "thunder".into(),
            slot: BoonSlot::Special,
            tier: BoonTier::Core,
            element: "metal".into(),
            summary: "特技附带落雷，对护甲条额外造成 50% 伤害".into(),
            prereq: None,
        },
        BoonDef {
            id: "thunder_cast".into(),
            name: "阵眼敕 · 雷池".into(),
            god: "thunder".into(),
            slot: BoonSlot::Cast,
            tier: BoonTier::Core,
            element: "metal".into(),
            summary: "奇门阵内敌人持续受到雷击并附加「感电」".into(),
            prereq: None,
        },
        BoonDef {
            id: "thunder_sprint".into(),
            name: "身法敕 · 奔雷".into(),
            god: "thunder".into(),
            slot: BoonSlot::Sprint,
            tier: BoonTier::Core,
            element: "metal".into(),
            summary: "踏罡疾行经过敌人时劈下闪电并施加感电".into(),
            prereq: None,
        },
        BoonDef {
            id: "thunder_regen".into(),
            name: "吐纳敕 · 引雷诀".into(),
            god: "thunder".into(),
            slot: BoonSlot::MagickRegen,
            tier: BoonTier::Core,
            element: "metal".into(),
            summary: "处于感电状态的敌人阵亡或破甲时，回复大量真炁".into(),
            prereq: None,
        },
        BoonDef {
            id: "thunder_crack_armor".into(),
            name: "奇术 · 裂甲玄雷".into(),
            god: "thunder".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "metal".into(),
            summary: "对有护甲敌人造成 +35% 伤害".into(),
            prereq: Some(BoonPrereq::HasAnyInGod("thunder".into())),
        },
        BoonDef {
            id: "thunder_arc_amp".into(),
            name: "奇术 · 震霄雷纹".into(),
            god: "thunder".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "metal".into(),
            summary: "所有派生天雷与溅射伤害 +45%".into(),
            prereq: Some(BoonPrereq::HasAnyInGod("thunder".into())),
        },
        BoonDef {
            id: "thunder_infusion".into(),
            name: "金系共鸣 · 锐金破邪".into(),
            god: "thunder".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Infusion,
            element: "metal".into(),
            summary: "【金≥3】所有单次低于 30 点的伤害强制提升至 30 点".into(),
            prereq: Some(BoonPrereq::HasElementCount {
                element: "metal".into(),
                min: 3,
            }),
        },
        // ===== 司灶神君 / 祝融（stove / fire）=====
        BoonDef {
            id: "stove_attack".into(),
            name: "招式敕 · 焚心".into(),
            god: "stove".into(),
            slot: BoonSlot::Attack,
            tier: BoonTier::Core,
            element: "fire".into(),
            summary: "普攻施加可叠加的「业火」灼烧".into(),
            prereq: None,
        },
        BoonDef {
            id: "stove_special".into(),
            name: "绝技敕 · 烈焰".into(),
            god: "stove".into(),
            slot: BoonSlot::Special,
            tier: BoonTier::Core,
            element: "fire".into(),
            summary: "特技命中直接引爆目标身上所有业火，造成范围爆炸".into(),
            prereq: None,
        },
        BoonDef {
            id: "stove_cast".into(),
            name: "阵眼敕 · 炼丹炉".into(),
            god: "stove".into(),
            slot: BoonSlot::Cast,
            tier: BoonTier::Core,
            element: "fire".into(),
            summary: "奇门阵化为火圈，持续灼烧并降低圈内敌人防御".into(),
            prereq: None,
        },
        BoonDef {
            id: "stove_sprint".into(),
            name: "身法敕 · 火龙行".into(),
            god: "stove".into(),
            slot: BoonSlot::Sprint,
            tier: BoonTier::Core,
            element: "fire".into(),
            summary: "踏罡奔跑时在身后留下一道持续燃烧的火墙".into(),
            prereq: None,
        },
        BoonDef {
            id: "stove_regen".into(),
            name: "吐纳敕 · 薪火相传".into(),
            god: "stove".into(),
            slot: BoonSlot::MagickRegen,
            tier: BoonTier::Core,
            element: "fire".into(),
            summary: "场上有敌人处于业火状态时，持续快速回复真炁".into(),
            prereq: None,
        },
        BoonDef {
            id: "stove_ember_cap".into(),
            name: "奇术 · 灶火绵延".into(),
            god: "stove".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "fire".into(),
            summary: "业火持续伤害与爆发伤害提升 +35%".into(),
            prereq: Some(BoonPrereq::HasAnyInGod("stove".into())),
        },
        BoonDef {
            id: "stove_omega_blast".into(),
            name: "奇术 · 破境焚天".into(),
            god: "stove".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "fire".into(),
            summary: "Ω 蓄力技（朱砂敕印）伤害 +45% 并引爆业火".into(),
            prereq: Some(BoonPrereq::HasAnyInGod("stove".into())),
        },
        // ===== 跨系双重神敕（Duo）=====
        BoonDef {
            id: "duo_thunder_fire_hall".into(),
            name: "双重 · 雷火炼殿".into(),
            god: "duo".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Duo,
            element: "fire".into(),
            summary: "敌人处于火属性奇门阵内时，每 0.5 秒自动劈下一道小天雷".into(),
            prereq: Some(BoonPrereq::All(vec![
                BoonPrereq::Any(vec![
                    BoonPrereq::HasBoon("thunder_attack".into()),
                    BoonPrereq::HasBoon("thunder_special".into()),
                ]),
                BoonPrereq::HasBoon("stove_cast".into()),
            ])),
        },
        BoonDef {
            id: "duo_scorched_thunder".into(),
            name: "双重 · 焦土惊雷".into(),
            god: "duo".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Duo,
            element: "metal".into(),
            summary: "踏罡步穿过带业火的敌人时直接引爆灼烧并附带范围麻痹".into(),
            prereq: Some(BoonPrereq::All(vec![
                BoonPrereq::HasBoon("thunder_sprint".into()),
                BoonPrereq::Any(vec![
                    BoonPrereq::HasBoon("stove_attack".into()),
                    BoonPrereq::HasBoon("stove_special".into()),
                ]),
            ])),
        },
        // ===== 传说神敕（Legendary）=====
        BoonDef {
            id: "legendary_nine_heavens".into(),
            name: "传说 · 九霄神雷诀".into(),
            god: "thunder".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Legendary,
            element: "metal".into(),
            summary: "天雷弹射次数翻倍，且每次破甲触发全屏范围天雷震荡".into(),
            prereq: Some(BoonPrereq::All(vec![
                BoonPrereq::Any(vec![
                    BoonPrereq::HasBoon("thunder_attack".into()),
                    BoonPrereq::HasBoon("thunder_special".into()),
                    BoonPrereq::HasBoon("thunder_cast".into()),
                    BoonPrereq::HasBoon("thunder_sprint".into()),
                    BoonPrereq::HasBoon("thunder_regen".into()),
                ]),
                BoonPrereq::HasBoon("thunder_crack_armor".into()),
                BoonPrereq::HasBoon("thunder_arc_amp".into()),
            ])),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boons::graph::{BoonLoadout, BoonRarity};
    use std::collections::HashSet;

    #[test]
    fn catalog_ids_are_unique_and_prereqs_valid() {
        let catalog = default_boon_catalog();
        let ids: HashSet<&str> = catalog.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids.len(), catalog.len(), "Boon IDs must be unique");

        fn check_prereq(p: &BoonPrereq, ids: &HashSet<&str>) {
            match p {
                BoonPrereq::HasBoon(id) => assert!(ids.contains(id.as_str()), "Missing boon {id}"),
                BoonPrereq::All(list) | BoonPrereq::Any(list) => {
                    for sub in list {
                        check_prereq(sub, ids);
                    }
                }
                _ => {}
            }
        }

        for b in &catalog {
            if let Some(p) = &b.prereq {
                check_prereq(p, &ids);
            }
        }
    }

    #[test]
    fn duo_and_legendary_unlock_by_prereq_dag() {
        let catalog = default_boon_catalog();
        let mut loadout = BoonLoadout::new(4);
        let by_id = |id: &str| catalog.iter().find(|b| b.id == id).unwrap();

        // 雷火炼殿
        assert!(!loadout.meets_prereq(by_id("duo_thunder_fire_hall").prereq.as_ref().unwrap()));
        loadout.equip(by_id("thunder_attack"), BoonRarity::Common);
        assert!(!loadout.meets_prereq(by_id("duo_thunder_fire_hall").prereq.as_ref().unwrap()));
        loadout.equip(by_id("stove_cast"), BoonRarity::Common);
        assert!(loadout.meets_prereq(by_id("duo_thunder_fire_hall").prereq.as_ref().unwrap()));

        // 焦土惊雷
        assert!(!loadout.meets_prereq(by_id("duo_scorched_thunder").prereq.as_ref().unwrap()));
        loadout.equip(by_id("thunder_sprint"), BoonRarity::Common);
        loadout.equip(by_id("stove_attack"), BoonRarity::Common);
        assert!(loadout.meets_prereq(by_id("duo_scorched_thunder").prereq.as_ref().unwrap()));

        // 九霄神雷诀
        assert!(!loadout.meets_prereq(by_id("legendary_nine_heavens").prereq.as_ref().unwrap()));
        loadout.equip(by_id("thunder_crack_armor"), BoonRarity::Rare);
        assert!(!loadout.meets_prereq(by_id("legendary_nine_heavens").prereq.as_ref().unwrap()));
        loadout.equip(by_id("thunder_arc_amp"), BoonRarity::Rare);
        assert!(loadout.meets_prereq(by_id("legendary_nine_heavens").prereq.as_ref().unwrap()));
    }

    #[test]
    fn core_slot_replacement_upgrades_rarity() {
        let catalog = default_boon_catalog();
        let mut loadout = BoonLoadout::new(4);
        let by_id = |id: &str| catalog.iter().find(|b| b.id == id).unwrap();

        loadout.equip(by_id("thunder_attack"), BoonRarity::Common);
        let replaced = loadout.equip(by_id("stove_attack"), BoonRarity::Common);
        assert!(replaced.is_some());
        assert_eq!(loadout.core_in_slot(BoonSlot::Attack).unwrap().id, "stove_attack");
        assert_eq!(loadout.core_in_slot(BoonSlot::Attack).unwrap().rarity, BoonRarity::Rare);
    }
}
