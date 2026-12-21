use crate::boons::graph::{BoonDef, BoonPrereq, BoonSlot, BoonTier};

/// 旧版硬编码基线：仅供 `data_export` 重新生成 RON 与单元测试使用。
/// 生产运行时以 `assets/data/boons.ron` 为唯一数据源，修改内容请改 RON 文件。
/// 《幽冥停摆》六大神明总池：
/// - 雷部天尊（metal / 金雷）
/// - 司灶神君（fire / 火）
/// - 四海龙君（water / 水）
/// - 山鬼 / 句芒（wood / 木）
/// - 后土娘娘（earth / 土）
/// - 太阴星君（yin / 阴月）
/// + 跨系双重神敕（Duo）、传说神敕（Legendary）与五行圆满共鸣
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
        // ===== 四海龙君（dragon / water）=====
        BoonDef {
            id: "dragon_attack".into(),
            name: "招式敕 · 覆海".into(),
            god: "dragon".into(),
            slot: BoonSlot::Attack,
            tier: BoonTier::Core,
            element: "water".into(),
            summary: "普攻附加重击退与「湿润」减速，伤害 +25%".into(),
            prereq: None,
        },
        BoonDef {
            id: "dragon_wall_slam".into(),
            name: "奇术 · 怒涛撞壁".into(),
            god: "dragon".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "water".into(),
            summary: "击退力量提升 +45%，对处于减速的敌人额外 +22% 独立乘区".into(),
            prereq: Some(BoonPrereq::HasAnyInGod("dragon".into())),
        },
        // ===== 山鬼 / 句芒（wood）=====
        BoonDef {
            id: "wood_cast".into(),
            name: "阵眼敕 · 荆棘缠魂".into(),
            god: "wood".into(),
            slot: BoonSlot::Cast,
            tier: BoonTier::Core,
            element: "wood".into(),
            summary: "奇门阵附带寄生吸取真炁，并强化束缚减速".into(),
            prereq: None,
        },
        BoonDef {
            id: "wood_bloom".into(),
            name: "奇术 · 花毒寄生".into(),
            god: "wood".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "wood".into(),
            summary: "奇门阵与派生伤害 +30%".into(),
            prereq: Some(BoonPrereq::HasAnyInGod("wood".into())),
        },
        // ===== 太阴星君（moon / yin）=====
        BoonDef {
            id: "moon_crit".into(),
            name: "奇术 · 寒月凝眸".into(),
            god: "moon".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "yin".into(),
            summary: "获得 25% 暴击率（暴击伤害 1.7×）".into(),
            prereq: None,
        },
        BoonDef {
            id: "moon_swift_omega".into(),
            name: "吐纳敕 · 朔望流光".into(),
            god: "moon".into(),
            slot: BoonSlot::MagickRegen,
            tier: BoonTier::Core,
            element: "yin".into(),
            summary: "Ω 蓄力速度加快 35%，并提升真炁回复".into(),
            prereq: None,
        },
        // ===== 后土娘娘（earth / 土）=====
        BoonDef {
            id: "earth_special".into(),
            name: "绝技敕 · 撼岳".into(),
            god: "earth".into(),
            slot: BoonSlot::Special,
            tier: BoonTier::Core,
            element: "earth".into(),
            summary: "特技伤害 +40%，对护甲条造成重锤裂石打击".into(),
            prereq: None,
        },
        BoonDef {
            id: "earth_fortress".into(),
            name: "奇术 · 厚土金身".into(),
            god: "earth".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "earth".into(),
            summary: "常驻获得 20% 减伤（与人间香火叠加）".into(),
            prereq: None,
        },
        BoonDef {
            id: "earth_tremor".into(),
            name: "奇术 · 地脉震荡".into(),
            god: "earth".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Support,
            element: "earth".into(),
            summary: "所有 Ω 技与镇山大印伤害 +35%（土系重击）".into(),
            prereq: Some(BoonPrereq::HasAnyInGod("earth".into())),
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
        BoonDef {
            id: "duo_earth_water_mud".into(),
            name: "双重 · 覆水成泥".into(),
            god: "duo".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Duo,
            element: "earth".into(),
            summary: "后土×龙君：处于减速/湿润状态的敌人承受伤害额外 ×1.30".into(),
            prereq: Some(BoonPrereq::All(vec![
                BoonPrereq::Any(vec![
                    BoonPrereq::HasBoon("earth_special".into()),
                    BoonPrereq::HasBoon("earth_fortress".into()),
                ]),
                BoonPrereq::HasBoon("dragon_attack".into()),
            ])),
        },
        BoonDef {
            id: "duo_earth_fire_magma".into(),
            name: "双重 · 地火熔岩".into(),
            god: "duo".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Duo,
            element: "fire".into(),
            summary: "后土×司灶：特技与镇山大印对业火灼烧目标造成 +45% 伤害且额外 ×1.25".into(),
            prereq: Some(BoonPrereq::All(vec![
                BoonPrereq::Any(vec![
                    BoonPrereq::HasBoon("earth_special".into()),
                    BoonPrereq::HasBoon("earth_tremor".into()),
                ]),
                BoonPrereq::Any(vec![
                    BoonPrereq::HasBoon("stove_cast".into()),
                    BoonPrereq::HasBoon("stove_attack".into()),
                ]),
            ])),
        },
        // ===== 传说神敕（Legendary）& 五行圆满 =====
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
        BoonDef {
            id: "infusion_five_elements".into(),
            name: "共鸣 · 四象太阴圆满".into(),
            god: "duo".into(),
            slot: BoonSlot::Passive,
            tier: BoonTier::Infusion,
            element: "yin".into(),
            summary: "【金/火/水/木 各≥1】所有伤害获得 1.35× 独立乘区".into(),
            prereq: Some(BoonPrereq::All(vec![
                BoonPrereq::HasElementCount { element: "metal".into(), min: 1 },
                BoonPrereq::HasElementCount { element: "fire".into(), min: 1 },
                BoonPrereq::HasElementCount { element: "water".into(), min: 1 },
                BoonPrereq::HasElementCount { element: "wood".into(), min: 1 },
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

        assert!(!loadout.meets_prereq(by_id("duo_thunder_fire_hall").prereq.as_ref().unwrap()));
        loadout.equip(by_id("thunder_special"), BoonRarity::Common);
        loadout.equip(by_id("stove_cast"), BoonRarity::Common);
        assert!(loadout.meets_prereq(by_id("duo_thunder_fire_hall").prereq.as_ref().unwrap()));

        // Use non-overlapping slots so all 4 elements remain active simultaneously
        loadout.equip(by_id("stove_sprint"), BoonRarity::Common);
        loadout.equip(by_id("dragon_attack"), BoonRarity::Common);
        assert!(!loadout.meets_prereq(by_id("infusion_five_elements").prereq.as_ref().unwrap()));
        loadout.equip(by_id("wood_cast"), BoonRarity::Common);
        assert!(loadout.meets_prereq(by_id("infusion_five_elements").prereq.as_ref().unwrap()));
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
