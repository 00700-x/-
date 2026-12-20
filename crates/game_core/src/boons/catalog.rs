use crate::boons::graph::{BoonDef, BoonPrereq, BoonSlot, BoonTier};

/// 2 个原创水墨风赐福阵营（朱砂 / 青岚）+ 2 个双重祝福（Duo）+ 1 个传说（Legendary）
pub fn default_boon_catalog() -> Vec<BoonDef> {
    vec![
        // ===== 朱砂阵营（Cinnabar）：爆发、破甲、灼烧、暴击 =====
        BoonDef {
            id: "cinnabar_attack".into(),
            name: "朱砂·烈锋".into(),
            god: "cinnabar".into(),
            slot: BoonSlot::Attack,
            tier: BoonTier::Core,
            element: "fire".into(),
            summary: "普攻伤害 +40%（随稀有度提升）".into(),
            prereq: None,
        },
        BoonDef {
            id: "cinnabar_special".into(),
            name: "朱砂·裂岳".into(),
            god: "cinnabar".into(),
            slot: BoonSlot::Special,
            tier: BoonTier::Core,
            element: "fire".into(),
            summary: "特技伤害 +50%，破甲效率显著提升".into(),
            prereq: None,
        },
        BoonDef {
            id: "cinnabar_cast".into(),
            name: "朱砂·灼印".into(),
            god: "cinnabar".into(),
            slot: BoonSlot::Cast,
            tier: BoonTier::Core,
            element: "fire".into(),
            summary: "法阵内敌人受到额外灼墨伤害".into(),
            prereq: None,
        },
        BoonDef {
            id: "cinnabar_sprint".into(),
            name: "朱砂·踏火".into(),
            god: "cinnabar".into(),
            slot: BoonSlot::Sprint,
            tier: BoonTier::Core,
            element: "fire".into(),
            summary: "奔跑速度提升，闪避后下一次攻击增伤".into(),
            prereq: None,
        },
        BoonDef {
            id: "cinnabar_regen".into(),
            name: "朱砂·燃魂".into(),
            god: "cinnabar".into(),
            slot: BoonSlot::MagickRegen,
            tier: BoonTier::Core,
            element: "fire".into(),
            summary: "法力自然回复速度 +55%".into(),
            prereq: None,
        },
        BoonDef {
            id: "cinnabar_armor_shred".into(),
            name: "朱砂·碎甲笔意".into(),
            god: "cinnabar".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "fire".into(),
            summary: "对有护甲敌人造成 +35% 伤害".into(),
            prereq: Some(BoonPrereq::HasAnyInGod("cinnabar".into())),
        },
        BoonDef {
            id: "cinnabar_crit".into(),
            name: "朱砂·点睛".into(),
            god: "cinnabar".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "fire".into(),
            summary: "获得 22% 暴击率（暴击伤害 1.6×）".into(),
            prereq: Some(BoonPrereq::HasAnyInGod("cinnabar".into())),
        },
        BoonDef {
            id: "cinnabar_infusion".into(),
            name: "共鸣·炽墨沸腾".into(),
            god: "cinnabar".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Infusion,
            element: "fire".into(),
            summary: "【火系≥3】所有攻击额外获得 +20% 独立乘区".into(),
            prereq: Some(BoonPrereq::HasElementCount {
                element: "fire".into(),
                min: 3,
            }),
        },
        // ===== 青岚阵营（Azure）：疾风、连击、法阵控场、Ω技 =====
        BoonDef {
            id: "azure_attack".into(),
            name: "青岚·掠影".into(),
            god: "azure".into(),
            slot: BoonSlot::Attack,
            tier: BoonTier::Core,
            element: "wind".into(),
            summary: "普攻伤害 +28%，法阵内敌人承受额外伤害".into(),
            prereq: None,
        },
        BoonDef {
            id: "azure_special".into(),
            name: "青岚·回风".into(),
            god: "azure".into(),
            slot: BoonSlot::Special,
            tier: BoonTier::Core,
            element: "wind".into(),
            summary: "特技伤害 +35%，击退增强".into(),
            prereq: None,
        },
        BoonDef {
            id: "azure_cast".into(),
            name: "青岚·锁雾".into(),
            god: "azure".into(),
            slot: BoonSlot::Cast,
            tier: BoonTier::Core,
            element: "wind".into(),
            summary: "法阵范围与持续时间扩大".into(),
            prereq: None,
        },
        BoonDef {
            id: "azure_sprint".into(),
            name: "青岚·乘风".into(),
            god: "azure".into(),
            slot: BoonSlot::Sprint,
            tier: BoonTier::Core,
            element: "wind".into(),
            summary: "奔跑速度显著提升，并持续回复法力".into(),
            prereq: None,
        },
        BoonDef {
            id: "azure_regen".into(),
            name: "青岚·息流".into(),
            god: "azure".into(),
            slot: BoonSlot::MagickRegen,
            tier: BoonTier::Core,
            element: "wind".into(),
            summary: "法力回复速度 +75%".into(),
            prereq: None,
        },
        BoonDef {
            id: "azure_omega".into(),
            name: "青岚·蓄势凝锋".into(),
            god: "azure".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "wind".into(),
            summary: "Ω 蓄力技伤害 +45%".into(),
            prereq: Some(BoonPrereq::HasAnyInGod("azure".into())),
        },
        // ===== 跨系双重祝福（Duo） =====
        BoonDef {
            id: "duo_crimson_mist".into(),
            name: "双重·绛雾燎原".into(),
            god: "duo".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Duo,
            element: "fire".into(),
            summary: "对法阵内敌人造成 1.35× 终乘伤害".into(),
            prereq: Some(BoonPrereq::All(vec![
                BoonPrereq::HasAnyInGod("cinnabar".into()),
                BoonPrereq::HasAnyInGod("azure".into()),
            ])),
        },
        BoonDef {
            id: "duo_tempest_seal".into(),
            name: "双重·风火同炉".into(),
            god: "duo".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Duo,
            element: "wind".into(),
            summary: "所有基础伤害 +10 点固定值且 Ω 技消耗降低".into(),
            prereq: Some(BoonPrereq::All(vec![
                BoonPrereq::HasAnyInGod("cinnabar".into()),
                BoonPrereq::HasAnyInGod("azure".into()),
            ])),
        },
        // ===== 传说祝福（Legendary） =====
        BoonDef {
            id: "legendary_ink_sovereign".into(),
            name: "传说·墨染乾坤".into(),
            god: "cinnabar".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Legendary,
            element: "fire".into(),
            summary: "同时满足朱砂与青岚核心后解锁：全局独立乘区 1.30×".into(),
            prereq: Some(BoonPrereq::All(vec![
                BoonPrereq::HasBoon("cinnabar_attack".into()),
                BoonPrereq::HasBoon("cinnabar_armor_shred".into()),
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

        assert!(!loadout.meets_prereq(by_id("duo_crimson_mist").prereq.as_ref().unwrap()));
        loadout.equip(by_id("cinnabar_attack"), BoonRarity::Common);
        assert!(!loadout.meets_prereq(by_id("duo_crimson_mist").prereq.as_ref().unwrap()));

        loadout.equip(by_id("azure_cast"), BoonRarity::Common);
        assert!(loadout.meets_prereq(by_id("duo_crimson_mist").prereq.as_ref().unwrap()));

        assert!(!loadout.meets_prereq(by_id("legendary_ink_sovereign").prereq.as_ref().unwrap()));
        loadout.equip(by_id("cinnabar_armor_shred"), BoonRarity::Rare);
        assert!(loadout.meets_prereq(by_id("legendary_ink_sovereign").prereq.as_ref().unwrap()));
    }

    #[test]
    fn core_slot_replacement_upgrades_rarity() {
        let catalog = default_boon_catalog();
        let mut loadout = BoonLoadout::new(4);
        let by_id = |id: &str| catalog.iter().find(|b| b.id == id).unwrap();

        loadout.equip(by_id("cinnabar_attack"), BoonRarity::Common);
        let replaced = loadout.equip(by_id("azure_attack"), BoonRarity::Common);
        assert!(replaced.is_some());
        assert_eq!(loadout.core_in_slot(BoonSlot::Attack).unwrap().id, "azure_attack");
        assert_eq!(loadout.core_in_slot(BoonSlot::Attack).unwrap().rarity, BoonRarity::Rare);
    }
}
