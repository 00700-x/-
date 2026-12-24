use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

use crate::facts::WorldFacts;
use crate::rng::SeededRngSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DialogueEntry {
    pub id: String,
    pub npc: String,
    pub priority: i32,
    pub once: bool,
    pub required_flags: Vec<String>,
    pub min_counters: Vec<(String, i64)>,
    pub lines: Vec<(String, String)>,
}

/// 根据事实账本从 NPC 对话池中选择优先级最高且条件满足的条目
/// 同优先级使用确定性 `dialogue_rng` 抽取
pub fn pick_next<'a>(
    npc: &str,
    facts: &WorldFacts,
    entries: &'a [DialogueEntry],
    rng: &mut SeededRngSet,
) -> Option<&'a DialogueEntry> {
    let eligible: Vec<&DialogueEntry> = entries
        .iter()
        .filter(|e| e.npc == npc)
        .filter(|e| !(e.once && facts.seen_dialogues.contains(&e.id)))
        .filter(|e| e.required_flags.iter().all(|f| facts.has_flag(f)))
        .filter(|e| {
            e.min_counters
                .iter()
                .all(|(k, min)| facts.get_counter(k) >= *min)
        })
        .collect();

    let best_prio = eligible.iter().map(|e| e.priority).max()?;
    let top: Vec<&DialogueEntry> = eligible
        .into_iter()
        .filter(|e| e.priority == best_prio)
        .collect();
    top.choose(&mut rng.dialogue).copied()
}

pub fn mark_seen(facts: &mut WorldFacts, entry: &DialogueEntry) {
    if entry.once {
        facts.seen_dialogues.insert(entry.id.clone());
    }
}

/// 判定该 NPC 是否有尚未读过的一次性高优剧情对话（用于茶肆人物头顶 `!` 叹号提示）
pub fn has_unread_priority(npc: &str, facts: &WorldFacts, entries: &[DialogueEntry]) -> bool {
    entries.iter().any(|e| {
        e.npc == npc
            && e.once
            && !facts.seen_dialogues.contains(&e.id)
            && e.required_flags.iter().all(|f| facts.has_flag(f))
            && e.min_counters
                .iter()
                .all(|(k, min)| facts.get_counter(k) >= *min)
    })
}

/// 忘川茶肆常驻 NPC 列表
pub const HUB_NPCS: &[(&str, &str)] = &[
    ("mengpo", "孟婆"),
    ("ouyezi", "欧冶子残魂"),
    ("wenpan", "文判官"),
    ("guanxing", "观星道人"),
];

fn entry(
    id: &str,
    npc: &str,
    priority: i32,
    once: bool,
    required_flags: &[&str],
    min_counters: &[(&str, i64)],
    lines: &[(&str, &str)],
) -> DialogueEntry {
    DialogueEntry {
        id: id.into(),
        npc: npc.into(),
        priority,
        once,
        required_flags: required_flags.iter().map(|s| (*s).into()).collect(),
        min_counters: min_counters.iter().map(|(k, v)| ((*k).into(), *v)).collect(),
        lines: lines
            .iter()
            .map(|(s, t)| ((*s).into(), (*t).into()))
            .collect(),
    }
}

/// 旧版硬编码基线：仅供 `data_export` 与单元测试使用。
/// 生产运行时以 `assets/data/dialogues.ron` 为唯一数据源。
/// 《幽冥停摆》忘川茶肆 · 优先级对话库（覆盖死因吐槽、武器评价、神敕传闻与常规闲聊）
pub fn default_dialogues() -> Vec<DialogueEntry> {
    vec![
        // ===== 孟婆（茶肆老板娘 / 剧情核心）=====
        entry(
            "mp_killed_by_wuchang",
            "mengpo",
            100,
            true,
            &["killed_by_boss_wuchang"],
            &[],
            &[
                ("孟婆", "哟，老谢那根哭丧棒的印子还印在脑门上呢？来，这碗加了薄荷的，去去火。"),
                ("游方判官", "他们两个一远一近还玩合击，按律不算合规考官吧！"),
                ("孟婆", "规矩是死的，鬼门关是活的。下次先破一个的甲，别让另一个逮着空子放符。"),
            ],
        ),
        entry(
            "mp_cleared_biome1",
            "mengpo",
            95,
            true,
            &["cleared_biome_1"],
            &[],
            &[
                ("孟婆", "真叫你把鬼市灯街打穿了？老谢刚托梦跟我抱怨，说他帽子都让你墨迹染黑了。"),
                ("孟婆", "歇口气喝碗茶，再往下就是奈何血河了，岁星轮回仪到底卡在哪儿，咱们总得查明白。"),
            ],
        ),
        entry(
            "mp_duo_thunder_fire",
            "mengpo",
            65,
            true,
            &["has_duo_thunder_fire"],
            &[],
            &[
                ("孟婆", "听说你上回在鬼市里用天雷点着了司灶的丹炉？连天庭茶馆都传遍了。"),
                ("孟婆", "雷火炼殿虽好，别把我后院那口汤锅也劈漏了就行。"),
            ],
        ),
        entry(
            "mp_first_death",
            "mengpo",
            85,
            true,
            &[],
            &[("death_count", 1)],
            &[
                ("孟婆", "头一回从还魂汤池里爬出来？把头上的当归叶子摘摘，别滴得满屋都是。"),
                ("孟婆", "岁星轮回仪一停，不灭阴籍反倒成了护身符。多去闯几回，老身管够热茶。"),
            ],
        ),
        entry(
            "mp_idle_1",
            "mengpo",
            10,
            false,
            &[],
            &[],
            &[("孟婆", "还魂汤池今日添了桂花，摔回来记得先擦脚再坐板凳。")],
        ),
        entry(
            "mp_idle_2",
            "mengpo",
            10,
            false,
            &[],
            &[],
            &[("孟婆", "天门封着，诸神只好借香火符箓给你。记着人家一份情，回来好还。")],
        ),
        entry(
            "mp_idle_3",
            "mengpo",
            10,
            false,
            &[],
            &[],
            &[("孟婆", "鬼市那帮纸扎游卒，看着吓人，其实最怕你那手泼墨重劈。")],
        ),
        // ===== 欧冶子残魂（铁匠 / 法器与器灵）=====
        entry(
            "oyz_brush_runs3",
            "ouyezi",
            70,
            true,
            &["equipped_weapon:judge_brush"],
            &[("runs_count", 3)],
            &[
                ("欧冶子残魂", "你拿这支判官笔当烧火棍使呢？蓄力的时候沉住气，墨汁飞我炉子里了！"),
                ("游方判官", "前辈，这朱砂敕印拍出去太重，震得我手腕发麻。"),
                ("欧冶子残魂", "那是你没借着『缩地成寸』卸力！后摇该闪就闪，别死扛。"),
            ],
        ),
        entry(
            "oyz_cleared_b1",
            "ouyezi",
            80,
            true,
            &["cleared_biome_1"],
            &[],
            &[
                ("欧冶子残魂", "能敲开范无救那副铜枷，这笔锋算是开了刃了。"),
                ("欧冶子残魂", "等我把炉火再旺一旺，兴许能把钟馗的铜钱锁链也熔进这器灵里。"),
            ],
        ),
        entry(
            "oyz_idle_1",
            "ouyezi",
            10,
            false,
            &[],
            &[],
            &[("欧冶子残魂", "第三段泼墨重劈留下的墨迹，接特技『墨刃穿刺』能溅射一大片，别浪费。")],
        ),
        entry(
            "oyz_idle_2",
            "ouyezi",
            10,
            false,
            &[],
            &[],
            &[("欧冶子残魂", "铜甲夜叉有护甲时是霸体，硬砸不如先聚气拍一记朱砂敕印。")],
        ),
        entry(
            "oyz_idle_3",
            "ouyezi",
            10,
            false,
            &[],
            &[],
            &[("欧冶子残魂", "要是将来凑齐玄铁折扇和勾魂双锁，老夫倒想看看你能折腾出什么花样。")],
        ),
        // ===== 文判官（账房 / 统计与天劫契）=====
        entry(
            "wp_deaths_5",
            "wenpan",
            75,
            true,
            &["god_mode_off"],
            &[("death_count", 5)],
            &[
                ("文判官", "连着五回连鬼市牌坊都没出，要不要我悄悄给阳间托个梦，让他们多给你烧两捆香？"),
                ("文判官", "『人间香火』就在案头，开了每死一次多两成减伤，不丢人。"),
            ],
        ),
        entry(
            "wp_cleared_b1",
            "wenpan",
            85,
            true,
            &["cleared_biome_1"],
            &[],
            &[
                ("文判官", "功绩簿上已给你记了一笔：『鬼市灯街通行』。"),
                ("文判官", "若嫌不够刺激，可试试勾上几条『天劫契』，赏格翻倍。"),
            ],
        ),
        entry(
            "wp_duo_rumor",
            "wenpan",
            60,
            true,
            &["has_duo_thunder_fire"],
            &[],
            &[("文判官", "雷部天尊托我带话：上回你借他的雷点灶王爷的火——干得漂亮，下回再来！")],
        ),
        entry(
            "wp_idle_1",
            "wenpan",
            10,
            false,
            &[],
            &[],
            &[("文判官", "账本上写着呢：鬼市每间房门上的徽记都是预告，缺钱走香火袋，缺战力走神敕门。")],
        ),
        entry(
            "wp_idle_2",
            "wenpan",
            10,
            false,
            &[],
            &[],
            &[("文判官", "鬼市货摊的盲盒虽然靠手气，但能压栈三选一，算下来比单买划算。")],
        ),
        entry(
            "wp_idle_3",
            "wenpan",
            10,
            false,
            &[],
            &[],
            &[("文判官", "岁星轮回仪停一日，我这本流水账就厚三寸，你可抓紧点儿。")],
        ),
        // ===== 观星道人（命格符盘与卦象）=====
        entry(
            "gx_first_visit",
            "guanxing",
            90,
            true,
            &[],
            &[("runs_count", 1)],
            &[
                ("观星道人", "贫道夜观紫微，见你命格缺角却带阴籍不灭之相。"),
                ("观星道人", "这面『命格符盘』只有十点神识上限，切莫贪多，懂得取舍方能破境。"),
            ],
        ),
        entry(
            "gx_duo_thunder_fire",
            "guanxing",
            65,
            true,
            &["has_duo_thunder_fire"],
            &[],
            &[("观星道人", "金火交战本是大凶，你偏偏凑成『雷火炼殿』，真乃奇人也。")],
        ),
        entry(
            "gx_idle_1",
            "guanxing",
            10,
            false,
            &[],
            &[],
            &[("观星道人", "每耗一缕真炁，卦象便盈一分。满槽之际，一记『镇山大印』可定乾坤。")],
        ),
        entry(
            "gx_idle_2",
            "guanxing",
            10,
            false,
            &[],
            &[],
            &[("观星道人", "集齐三枚金系神敕可引动『锐金破邪』，小招也能拍出三十点实打实的力道。")],
        ),
        entry(
            "gx_idle_3",
            "guanxing",
            10,
            false,
            &[],
            &[],
            &[("观星道人", "出门前记得调整命格符盘，神识虽有限，配对了却胜过蛮力十倍。")],
        ),
        // ===== 新增：上行登天门、后土娘娘与天机卦象星盘剧情 =====
        entry(
            "mp_cleared_route_b",
            "mengpo",
            98,
            true,
            &["cleared_route_b"],
            &[],
            &[
                ("孟婆", "你连南天门都掀翻了？难怪今早忘川茶汤自己沸了三回。"),
                ("游方判官", "天门镇守巨灵那三连枪阵着实难缠，好在镇山大印撑住了。"),
                ("孟婆", "上穷碧落下黄泉，两头都通了，离岁星轮回仪重启也不远了。"),
            ],
        ),
        entry(
            "mp_earth_boon",
            "mengpo",
            68,
            true,
            &["has_earth_boon"],
            &[],
            &[
                ("孟婆", "后土娘娘很少借力给阴司的人，看来她老人家也嫌岁星停太久了。"),
                ("孟婆", "厚土金身配着人间香火，扛揍得很，别忘了还是得躲开二阶段弹幕。"),
            ],
        ),
        entry(
            "oz_earth_water_mud",
            "ouyezi",
            68,
            true,
            &["has_duo_earth_water"],
            &[],
            &[
                ("欧冶子残魂", "后土泥浆配四海浪涛？好家伙，这叫『覆水成泥』，连剑锋都要陷进去。"),
                ("欧冶子残魂", "兵刃之道重在势，能把敌人困在泥沼里慢慢敲，才是上乘手艺。"),
            ],
        ),
        entry(
            "wp_route_b_ledger",
            "wenpan",
            85,
            true,
            &["cleared_route_b"],
            &[],
            &[
                ("文判官", "阴司账本还没算清，你倒把南天门也捅了个窟窿，天庭今早递来三箱照会！"),
                ("文判官", "算了算了，记在『岁星停摆 · 紧急稽查』名下，阎罗爷也挑不出刺儿。"),
            ],
        ),
        entry(
            "gx_hex_tree_hint",
            "guanxing",
            75,
            true,
            &[],
            &[("runs_count", 2)],
            &[
                ("观星道人", "你既已出巡数回，可曾留意案头那张『观星台 · 天机卦象』星盘（按 F3 开启）？"),
                ("观星道人", "斩灭精英与首领便能凝出星位点，用来淬炼『镇山大印』的威力与范围。"),
            ],
        ),
        entry(
            "gx_duo_earth_fire",
            "guanxing",
            68,
            true,
            &["has_duo_earth_fire"],
            &[],
            &[
                ("观星道人", "地脉裂变，灶火成岩——『地火熔岩』之象！重击与大印劈在业火身上，威力陡增。"),
            ],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_dialogue_picks_wuchang_death_over_idle_and_respects_once() {
        let entries = default_dialogues();
        let mut rng = SeededRngSet::from_seed(77);
        let mut facts = WorldFacts::default();
        facts.set_flag("killed_by_boss_wuchang");
        facts.inc_counter("death_count", 1);

        let first = pick_next("mengpo", &facts, &entries, &mut rng).unwrap();
        assert_eq!(first.id, "mp_killed_by_wuchang");
        mark_seen(&mut facts, first);

        let second = pick_next("mengpo", &facts, &entries, &mut rng).unwrap();
        assert_eq!(second.id, "mp_first_death");
        mark_seen(&mut facts, second);

        let third = pick_next("mengpo", &facts, &entries, &mut rng).unwrap();
        assert_eq!(third.priority, 10);
    }

    #[test]
    fn wenpan_triggers_five_death_dialogue_only_when_incense_mode_off() {
        let entries = default_dialogues();
        let mut rng = SeededRngSet::from_seed(9);
        let mut facts = WorldFacts::default();
        facts.inc_counter("death_count", 5);
        facts.set_flag("god_mode_off");

        let d = pick_next("wenpan", &facts, &entries, &mut rng).unwrap();
        assert_eq!(d.id, "wp_deaths_5");
    }
}
