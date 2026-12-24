use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum RouteId {
    #[default]
    Underworld,
    HeavenGate,
}

impl RouteId {
    pub fn display_name(self) -> &'static str {
        match self {
            RouteId::Underworld => "下行 · 闯九幽（Route A）",
            RouteId::HeavenGate => "上行 · 登天门（Route B）",
        }
    }

    pub fn starting_biome(self) -> BiomeId {
        match self {
            RouteId::Underworld => BiomeId::GhostMarket,
            RouteId::HeavenGate => BiomeId::PaperVillage,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum BiomeId {
    // Route A: 下行 · 闯九幽
    #[default]
    GhostMarket,
    BloodRiver,
    WrongfulCity,
    SenluoPalace,
    // Route B: 上行 · 登天门
    PaperVillage,
    ShuRoad,
    RuinedYaochi,
    SouthGate,
}

impl BiomeId {
    pub fn display_name(self) -> &'static str {
        match self {
            BiomeId::GhostMarket => "鬼市灯街",
            BiomeId::BloodRiver => "奈何血河",
            BiomeId::WrongfulCity => "枉死城 · 刀山火海",
            BiomeId::SenluoPalace => "森罗大殿",
            BiomeId::PaperVillage => "纸扎荒村",
            BiomeId::ShuRoad => "雾锁蜀道",
            BiomeId::RuinedYaochi => "破败瑶池",
            BiomeId::SouthGate => "南天门",
        }
    }

    pub fn boss_label(self) -> &'static str {
        match self {
            BiomeId::GhostMarket => "黑白无常",
            BiomeId::BloodRiver => "河伯化身",
            BiomeId::WrongfulCity => "钟馗试炼",
            BiomeId::SenluoPalace => "阎罗天子",
            BiomeId::PaperVillage => "纸嫁衣邪魅",
            BiomeId::ShuRoad => "云雾仙鹤",
            BiomeId::RuinedYaochi => "堕仙剑灵",
            BiomeId::SouthGate => "天门镇守巨灵",
        }
    }

    pub fn route(self) -> RouteId {
        match self {
            BiomeId::GhostMarket
            | BiomeId::BloodRiver
            | BiomeId::WrongfulCity
            | BiomeId::SenluoPalace => RouteId::Underworld,
            BiomeId::PaperVillage
            | BiomeId::ShuRoad
            | BiomeId::RuinedYaochi
            | BiomeId::SouthGate => RouteId::HeavenGate,
        }
    }

    pub fn next(self) -> Option<BiomeId> {
        match self {
            BiomeId::GhostMarket => Some(BiomeId::BloodRiver),
            BiomeId::BloodRiver => Some(BiomeId::WrongfulCity),
            BiomeId::WrongfulCity => Some(BiomeId::SenluoPalace),
            BiomeId::SenluoPalace => None,
            BiomeId::PaperVillage => Some(BiomeId::ShuRoad),
            BiomeId::ShuRoad => Some(BiomeId::RuinedYaochi),
            BiomeId::RuinedYaochi => Some(BiomeId::SouthGate),
            BiomeId::SouthGate => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoomKind {
    Combat,
    Elite,
    Shop,
    Npc,
    Boss,
}

impl RoomKind {
    pub fn label(self) -> &'static str {
        match self {
            RoomKind::Combat => "激战",
            RoomKind::Elite => "精英",
            RoomKind::Shop => "货摊",
            RoomKind::Npc => "奇遇",
            RoomKind::Boss => "守关",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DoorReward {
    BoonThunder,
    BoonStove,
    /// Route B 专属神敕门（上行线构筑深度）
    BoonDragon,
    BoonWood,
    BoonEarth,
    BoonMoon,
    /// 定魂心魄（对标哈迪斯「半人马之心」：最大气血 +25 并回血 25）
    CentaurHeart,
    /// 灵石淬炼（对标哈迪斯「力量石榴」：三选一升级已拥有神敕 Lv+1）
    PomOfPower,
    /// 欧冶神锤（对标哈迪斯「代达罗斯之锤」：武器招式质变改造三选一）
    DaedalusHammer,
    IncenseCoin,
    HealTea,
    Shop,
    Npc,
    Boss,
    NextBiome,
    /// 无奖励占位：生态区首房（`enter_biome` 之后直接进入的战斗房）没有门预告，也就没有奖励；
    /// 奖励只从 `generate_doors` 生成的门预告里来，避免「隐式白送某一系神敕」。
    NoReward,
}

impl DoorReward {
    pub fn label(self) -> &'static str {
        match self {
            DoorReward::BoonThunder => "雷部神敕",
            DoorReward::BoonStove => "司灶神敕",
            DoorReward::BoonDragon => "四海龙君神敕",
            DoorReward::BoonWood => "山鬼句芒神敕",
            DoorReward::BoonEarth => "后土娘娘神敕",
            DoorReward::BoonMoon => "太阴星君神敕",
            DoorReward::CentaurHeart => "定魂心魄 (+25气血上限)",
            DoorReward::PomOfPower => "灵石淬炼 (神敕升级)",
            DoorReward::DaedalusHammer => "欧冶神锤 (法器质变)",
            DoorReward::IncenseCoin => "香火钱袋",
            DoorReward::HealTea => "还魂热茶",
            DoorReward::Shop => "货郎摊位",
            DoorReward::Npc => "茶棚奇遇",
            DoorReward::Boss => "守关首领",
            DoorReward::NextBiome => "前往下一幽冥域",
            DoorReward::NoReward => "无奖励",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            DoorReward::BoonThunder => "雷敕",
            DoorReward::BoonStove => "火敕",
            DoorReward::BoonDragon => "龙敕",
            DoorReward::BoonWood => "木敕",
            DoorReward::BoonEarth => "土敕",
            DoorReward::BoonMoon => "月敕",
            DoorReward::CentaurHeart => "心魄",
            DoorReward::PomOfPower => "淬炼",
            DoorReward::DaedalusHammer => "神锤",
            DoorReward::IncenseCoin => "香火",
            DoorReward::HealTea => "药茶",
            DoorReward::Shop => "货摊",
            DoorReward::Npc => "奇遇",
            DoorReward::Boss => "首领",
            DoorReward::NextBiome => "下域",
            DoorReward::NoReward => "空",
        }
    }

    pub fn room_kind(self) -> RoomKind {
        match self {
            DoorReward::Shop => RoomKind::Shop,
            DoorReward::Npc => RoomKind::Npc,
            DoorReward::Boss => RoomKind::Boss,
            _ => RoomKind::Combat,
        }
    }
}

/// 手工房间里的石柱/牌坊底座障碍物（纯 2D 地面 AABB）
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ObstacleRect {
    pub center: Vec2,
    pub half_size: Vec2,
}

/// 出口房门
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExitDoor {
    pub index: usize,
    pub pos: Vec2,
    pub reward: DoorReward,
    pub next_kind: RoomKind,
}

/// 手工精调竞技场房间模板（杜绝纯随机拼接地形）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomTemplate {
    pub id: String,
    pub name: String,
    pub kind: RoomKind,
    pub player_spawn: Vec2,
    pub enemy_spawns: Vec<Vec2>,
    pub obstacles: Vec<ObstacleRect>,
    pub lanterns: Vec<Vec2>,
}

/// 以下 `*_templates()` 为旧版硬编码基线：仅供 `data_export` 与单元测试使用。
/// 生产运行时以 `assets/data/rooms.ron` 为唯一数据源，改房间请编辑 RON。

/// 鬼市灯街（Biome 1）手工竞技场房间池（共 8 张）
pub fn ghost_market_templates() -> Vec<RoomTemplate> {
    vec![
        RoomTemplate {
            id: "gm_01_archway".into(),
            name: "灯街牌坊口".into(),
            kind: RoomKind::Combat,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![
                Vec2::new(-280.0, 90.0),
                Vec2::new(280.0, 90.0),
                Vec2::new(-180.0, 175.0),
                Vec2::new(180.0, 175.0),
                Vec2::new(0.0, 130.0),
            ],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-200.0, -40.0),
                    half_size: Vec2::new(34.0, 34.0),
                },
                ObstacleRect {
                    center: Vec2::new(200.0, -40.0),
                    half_size: Vec2::new(34.0, 34.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-440.0, 230.0),
                Vec2::new(440.0, 230.0),
                Vec2::new(-440.0, -230.0),
                Vec2::new(440.0, -230.0),
            ],
        },
        RoomTemplate {
            id: "gm_02_crossroad".into(),
            name: "青石十字巷".into(),
            kind: RoomKind::Combat,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![
                Vec2::new(-320.0, 120.0),
                Vec2::new(320.0, 120.0),
                Vec2::new(-320.0, -80.0),
                Vec2::new(320.0, -80.0),
                Vec2::new(0.0, 170.0),
            ],
            obstacles: vec![ObstacleRect {
                center: Vec2::new(0.0, 20.0),
                half_size: Vec2::new(56.0, 36.0),
            }],
            lanterns: vec![
                Vec2::new(-460.0, 235.0),
                Vec2::new(0.0, 235.0),
                Vec2::new(460.0, 235.0),
                Vec2::new(-460.0, -235.0),
                Vec2::new(460.0, -235.0),
            ],
        },
        RoomTemplate {
            id: "gm_03_lantern_corridor".into(),
            name: "纸灯长廊".into(),
            kind: RoomKind::Combat,
            player_spawn: Vec2::new(0.0, -215.0),
            enemy_spawns: vec![
                Vec2::new(-350.0, 40.0),
                Vec2::new(350.0, 40.0),
                Vec2::new(-160.0, 160.0),
                Vec2::new(160.0, 160.0),
                Vec2::new(0.0, 60.0),
            ],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-240.0, 90.0),
                    half_size: Vec2::new(28.0, 56.0),
                },
                ObstacleRect {
                    center: Vec2::new(240.0, 90.0),
                    half_size: Vec2::new(28.0, 56.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-240.0, 170.0),
                Vec2::new(240.0, 170.0),
                Vec2::new(-240.0, 10.0),
                Vec2::new(240.0, 10.0),
            ],
        },
        RoomTemplate {
            id: "gm_04_four_pillars".into(),
            name: "四柱问路亭".into(),
            kind: RoomKind::Combat,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![
                Vec2::new(-370.0, 150.0),
                Vec2::new(370.0, 150.0),
                Vec2::new(0.0, 170.0),
                Vec2::new(-370.0, -50.0),
                Vec2::new(370.0, -50.0),
            ],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-185.0, 95.0),
                    half_size: Vec2::new(30.0, 30.0),
                },
                ObstacleRect {
                    center: Vec2::new(185.0, 95.0),
                    half_size: Vec2::new(30.0, 30.0),
                },
                ObstacleRect {
                    center: Vec2::new(-185.0, -85.0),
                    half_size: Vec2::new(30.0, 30.0),
                },
                ObstacleRect {
                    center: Vec2::new(185.0, -85.0),
                    half_size: Vec2::new(30.0, 30.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-440.0, 220.0),
                Vec2::new(440.0, 220.0),
                Vec2::new(-440.0, -220.0),
                Vec2::new(440.0, -220.0),
            ],
        },
        RoomTemplate {
            id: "gm_05_elite_square".into(),
            name: "夜叉巡街坪（精英）".into(),
            kind: RoomKind::Elite,
            player_spawn: Vec2::new(0.0, -215.0),
            enemy_spawns: vec![
                Vec2::new(-220.0, 130.0),
                Vec2::new(220.0, 130.0),
                Vec2::new(0.0, 165.0),
            ],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-310.0, 0.0),
                    half_size: Vec2::new(32.0, 62.0),
                },
                ObstacleRect {
                    center: Vec2::new(310.0, 0.0),
                    half_size: Vec2::new(32.0, 62.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-310.0, 110.0),
                Vec2::new(310.0, 110.0),
                Vec2::new(-310.0, -110.0),
                Vec2::new(310.0, -110.0),
            ],
        },
        RoomTemplate {
            id: "gm_06_shop".into(),
            name: "鬼市货郎摊".into(),
            kind: RoomKind::Shop,
            player_spawn: Vec2::new(0.0, -180.0),
            enemy_spawns: vec![],
            obstacles: vec![ObstacleRect {
                center: Vec2::new(0.0, 90.0),
                half_size: Vec2::new(90.0, 28.0),
            }],
            lanterns: vec![
                Vec2::new(-160.0, 120.0),
                Vec2::new(160.0, 120.0),
                Vec2::new(-380.0, 220.0),
                Vec2::new(380.0, 220.0),
            ],
        },
        RoomTemplate {
            id: "gm_07_npc".into(),
            name: "忘川茶棚 · 奇遇".into(),
            kind: RoomKind::Npc,
            player_spawn: Vec2::new(0.0, -180.0),
            enemy_spawns: vec![],
            obstacles: vec![ObstacleRect {
                center: Vec2::new(0.0, 75.0),
                half_size: Vec2::new(50.0, 32.0),
            }],
            lanterns: vec![
                Vec2::new(-120.0, 110.0),
                Vec2::new(120.0, 110.0),
            ],
        },
        RoomTemplate {
            id: "gm_08_boss_wuchang".into(),
            name: "鬼门关口 · 黑白无常".into(),
            kind: RoomKind::Boss,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![Vec2::new(-180.0, 130.0), Vec2::new(180.0, 130.0)],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-285.0, -20.0),
                    half_size: Vec2::new(32.0, 32.0),
                },
                ObstacleRect {
                    center: Vec2::new(285.0, -20.0),
                    half_size: Vec2::new(32.0, 32.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-460.0, 240.0),
                Vec2::new(-220.0, 240.0),
                Vec2::new(220.0, 240.0),
                Vec2::new(460.0, 240.0),
                Vec2::new(-460.0, -240.0),
                Vec2::new(460.0, -240.0),
            ],
        },
    ]
}

/// 奈何血河（Biome 2）手工竞技场房间池（共 6 张）
pub fn blood_river_templates() -> Vec<RoomTemplate> {
    vec![
        RoomTemplate {
            id: "br_01_bamboo_raft".into(),
            name: "血河竹筏渡".into(),
            kind: RoomKind::Combat,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![
                Vec2::new(-300.0, 120.0),
                Vec2::new(300.0, 120.0),
                Vec2::new(-120.0, 170.0),
                Vec2::new(120.0, 170.0),
            ],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-240.0, 10.0),
                    half_size: Vec2::new(42.0, 24.0),
                },
                ObstacleRect {
                    center: Vec2::new(240.0, 10.0),
                    half_size: Vec2::new(42.0, 24.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-420.0, 210.0),
                Vec2::new(420.0, 210.0),
                Vec2::new(-420.0, -210.0),
                Vec2::new(420.0, -210.0),
            ],
        },
        RoomTemplate {
            id: "br_02_broken_piers".into(),
            name: "断桥石墩".into(),
            kind: RoomKind::Combat,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![
                Vec2::new(-340.0, 80.0),
                Vec2::new(340.0, 80.0),
                Vec2::new(0.0, 185.0),
                Vec2::new(-170.0, 130.0),
                Vec2::new(170.0, 130.0),
            ],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(0.0, 10.0),
                    half_size: Vec2::new(34.0, 34.0),
                },
                ObstacleRect {
                    center: Vec2::new(-270.0, -90.0),
                    half_size: Vec2::new(30.0, 30.0),
                },
                ObstacleRect {
                    center: Vec2::new(270.0, -90.0),
                    half_size: Vec2::new(30.0, 30.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-300.0, 230.0),
                Vec2::new(300.0, 230.0),
                Vec2::new(0.0, -230.0),
            ],
        },
        RoomTemplate {
            id: "br_03_elite_shoal".into(),
            name: "血雾礁滩（精英）".into(),
            kind: RoomKind::Elite,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![
                Vec2::new(-240.0, 135.0),
                Vec2::new(240.0, 135.0),
                Vec2::new(0.0, 175.0),
            ],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-165.0, -10.0),
                    half_size: Vec2::new(36.0, 36.0),
                },
                ObstacleRect {
                    center: Vec2::new(165.0, -10.0),
                    half_size: Vec2::new(36.0, 36.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-430.0, 180.0),
                Vec2::new(430.0, 180.0),
                Vec2::new(-430.0, -180.0),
                Vec2::new(430.0, -180.0),
            ],
        },
        RoomTemplate {
            id: "br_04_ferry_shop".into(),
            name: "渡口货船".into(),
            kind: RoomKind::Shop,
            player_spawn: Vec2::new(0.0, -180.0),
            enemy_spawns: vec![],
            obstacles: vec![ObstacleRect {
                center: Vec2::new(0.0, 90.0),
                half_size: Vec2::new(84.0, 26.0),
            }],
            lanterns: vec![Vec2::new(-150.0, 120.0), Vec2::new(150.0, 120.0)],
        },
        RoomTemplate {
            id: "br_05_shrine_npc".into(),
            name: "河神庙 · 奇遇".into(),
            kind: RoomKind::Npc,
            player_spawn: Vec2::new(0.0, -180.0),
            enemy_spawns: vec![],
            obstacles: vec![ObstacleRect {
                center: Vec2::new(0.0, 80.0),
                half_size: Vec2::new(48.0, 30.0),
            }],
            lanterns: vec![Vec2::new(-130.0, 110.0), Vec2::new(130.0, 110.0)],
        },
        RoomTemplate {
            id: "br_06_boss_hebo".into(),
            name: "奈何水府 · 河伯化身".into(),
            kind: RoomKind::Boss,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![Vec2::new(0.0, 130.0)],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-285.0, 0.0),
                    half_size: Vec2::new(34.0, 34.0),
                },
                ObstacleRect {
                    center: Vec2::new(285.0, 0.0),
                    half_size: Vec2::new(34.0, 34.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-450.0, 235.0),
                Vec2::new(0.0, 235.0),
                Vec2::new(450.0, 235.0),
                Vec2::new(-450.0, -235.0),
                Vec2::new(450.0, -235.0),
            ],
        },
    ]
}

/// 枉死城 · 刀山火海（Biome 3）手工竞技场房间池（共 4 张）
pub fn wrongful_city_templates() -> Vec<RoomTemplate> {
    vec![
        RoomTemplate {
            id: "wc_01_blade_gate".into(),
            name: "刀山关口".into(),
            kind: RoomKind::Combat,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![
                Vec2::new(-320.0, 120.0),
                Vec2::new(320.0, 120.0),
                Vec2::new(-160.0, 175.0),
                Vec2::new(160.0, 175.0),
                Vec2::new(0.0, 130.0),
            ],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-210.0, 0.0),
                    half_size: Vec2::new(30.0, 48.0),
                },
                ObstacleRect {
                    center: Vec2::new(210.0, 0.0),
                    half_size: Vec2::new(30.0, 48.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-450.0, 220.0),
                Vec2::new(450.0, 220.0),
                Vec2::new(-450.0, -220.0),
                Vec2::new(450.0, -220.0),
            ],
        },
        RoomTemplate {
            id: "wc_02_fire_pit".into(),
            name: "业火校场（精英）".into(),
            kind: RoomKind::Elite,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![
                Vec2::new(-240.0, 140.0),
                Vec2::new(240.0, 140.0),
                Vec2::new(0.0, 175.0),
            ],
            obstacles: vec![ObstacleRect {
                center: Vec2::new(0.0, 0.0),
                half_size: Vec2::new(52.0, 32.0),
            }],
            lanterns: vec![
                Vec2::new(-380.0, 210.0),
                Vec2::new(380.0, 210.0),
                Vec2::new(-380.0, -210.0),
                Vec2::new(380.0, -210.0),
            ],
        },
        RoomTemplate {
            id: "wc_03_city_shop".into(),
            name: "城隍补给摊".into(),
            kind: RoomKind::Shop,
            player_spawn: Vec2::new(0.0, -180.0),
            enemy_spawns: vec![],
            obstacles: vec![ObstacleRect {
                center: Vec2::new(0.0, 90.0),
                half_size: Vec2::new(82.0, 26.0),
            }],
            lanterns: vec![Vec2::new(-150.0, 120.0), Vec2::new(150.0, 120.0)],
        },
        RoomTemplate {
            id: "wc_04_boss_zhongkui".into(),
            name: "枉死校场 · 钟馗试炼".into(),
            kind: RoomKind::Boss,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![Vec2::new(0.0, 140.0)],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-295.0, 0.0),
                    half_size: Vec2::new(30.0, 30.0),
                },
                ObstacleRect {
                    center: Vec2::new(295.0, 0.0),
                    half_size: Vec2::new(30.0, 30.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-450.0, 235.0),
                Vec2::new(0.0, 235.0),
                Vec2::new(450.0, 235.0),
            ],
        },
    ]
}

/// 森罗大殿（Biome 4）终局手工竞技场房间池（共 3 张）
pub fn senluo_palace_templates() -> Vec<RoomTemplate> {
    vec![
        RoomTemplate {
            id: "sl_01_hall_steps".into(),
            name: "森罗玉阶".into(),
            kind: RoomKind::Combat,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![
                Vec2::new(-320.0, 130.0),
                Vec2::new(320.0, 130.0),
                Vec2::new(-160.0, 175.0),
                Vec2::new(160.0, 175.0),
                Vec2::new(0.0, 130.0),
            ],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-220.0, -30.0),
                    half_size: Vec2::new(34.0, 34.0),
                },
                ObstacleRect {
                    center: Vec2::new(220.0, -30.0),
                    half_size: Vec2::new(34.0, 34.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-450.0, 230.0),
                Vec2::new(450.0, 230.0),
                Vec2::new(-450.0, -230.0),
                Vec2::new(450.0, -230.0),
            ],
        },
        RoomTemplate {
            id: "sl_02_pre_boss_shop".into(),
            name: "殿前香案（整备）".into(),
            kind: RoomKind::Shop,
            player_spawn: Vec2::new(0.0, -180.0),
            enemy_spawns: vec![],
            obstacles: vec![ObstacleRect {
                center: Vec2::new(0.0, 90.0),
                half_size: Vec2::new(84.0, 26.0),
            }],
            lanterns: vec![Vec2::new(-160.0, 120.0), Vec2::new(160.0, 120.0)],
        },
        RoomTemplate {
            id: "sl_03_boss_yanluo".into(),
            name: "森罗宝殿 · 阎罗天子".into(),
            kind: RoomKind::Boss,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![Vec2::new(0.0, 135.0)],
            obstacles: vec![
                ObstacleRect {
                    center: Vec2::new(-310.0, 0.0),
                    half_size: Vec2::new(34.0, 34.0),
                },
                ObstacleRect {
                    center: Vec2::new(310.0, 0.0),
                    half_size: Vec2::new(34.0, 34.0),
                },
            ],
            lanterns: vec![
                Vec2::new(-450.0, 235.0),
                Vec2::new(-220.0, 235.0),
                Vec2::new(220.0, 235.0),
                Vec2::new(450.0, 235.0),
                Vec2::new(-450.0, -235.0),
                Vec2::new(450.0, -235.0),
            ],
        },
    ]
}

fn obs(x: f32, y: f32, hx: f32, hy: f32) -> ObstacleRect {
    ObstacleRect {
        center: Vec2::new(x, y),
        half_size: Vec2::new(hx, hy),
    }
}

fn sp(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn outer_lanterns() -> Vec<Vec2> {
    vec![
        Vec2::new(-440.0, 220.0),
        Vec2::new(440.0, 220.0),
        Vec2::new(-440.0, -220.0),
        Vec2::new(440.0, -220.0),
    ]
}

/// Route B 单个生态区的一套房间配置（6 张独立手工模板）
struct RouteBSet {
    prefix: &'static str,
    /// (名称, 障碍, 刷怪点) —— 两张普通战斗房
    combat: [(&'static str, Vec<ObstacleRect>, Vec<Vec2>); 2],
    /// (名称, 障碍, 刷怪点) —— 精英房
    elite: (&'static str, Vec<ObstacleRect>, Vec<Vec2>),
    shop_name: &'static str,
    npc_name: &'static str,
    boss_name: &'static str,
    boss_obstacles: Vec<ObstacleRect>,
}

impl RouteBSet {
    fn build(self) -> Vec<RoomTemplate> {
        let p = self.prefix;
        let mut rooms = Vec::with_capacity(6);

        for (i, (name, obstacles, spawns)) in self.combat.into_iter().enumerate() {
            rooms.push(RoomTemplate {
                id: format!("{p}_0{}_combat", i + 1),
                name: name.into(),
                kind: RoomKind::Combat,
                player_spawn: Vec2::new(0.0, -210.0),
                enemy_spawns: spawns,
                obstacles,
                lanterns: outer_lanterns(),
            });
        }

        rooms.push(RoomTemplate {
            id: format!("{p}_03_elite"),
            name: self.elite.0.into(),
            kind: RoomKind::Elite,
            player_spawn: Vec2::new(0.0, -215.0),
            enemy_spawns: self.elite.2,
            obstacles: self.elite.1,
            lanterns: vec![
                sp(-340.0, 150.0),
                sp(340.0, 150.0),
                sp(-340.0, -150.0),
                sp(340.0, -150.0),
            ],
        });

        rooms.push(RoomTemplate {
            id: format!("{p}_04_shop"),
            name: self.shop_name.into(),
            kind: RoomKind::Shop,
            player_spawn: Vec2::new(0.0, -180.0),
            enemy_spawns: vec![],
            obstacles: vec![obs(0.0, 90.0, 82.0, 26.0)],
            lanterns: vec![sp(-155.0, 120.0), sp(155.0, 120.0)],
        });

        rooms.push(RoomTemplate {
            id: format!("{p}_05_npc"),
            name: self.npc_name.into(),
            kind: RoomKind::Npc,
            player_spawn: Vec2::new(0.0, -180.0),
            enemy_spawns: vec![],
            obstacles: vec![obs(0.0, 78.0, 52.0, 30.0)],
            lanterns: vec![sp(-130.0, 112.0), sp(130.0, 112.0)],
        });

        rooms.push(RoomTemplate {
            id: format!("{p}_06_boss"),
            name: self.boss_name.into(),
            kind: RoomKind::Boss,
            player_spawn: Vec2::new(0.0, -210.0),
            enemy_spawns: vec![sp(0.0, 135.0)],
            obstacles: self.boss_obstacles,
            lanterns: vec![
                sp(-450.0, 235.0),
                sp(0.0, 235.0),
                sp(450.0, 235.0),
                sp(-450.0, -235.0),
                sp(450.0, -235.0),
            ],
        });

        rooms
    }
}

/// 纸扎荒村（Route B Biome 1）6 张手工模板
pub fn paper_village_templates() -> Vec<RoomTemplate> {
    RouteBSet {
        prefix: "pv",
        combat: [
            (
                "纸人村口",
                vec![obs(-220.0, 0.0, 32.0, 32.0), obs(220.0, 0.0, 32.0, 32.0)],
                vec![sp(-300.0, 125.0), sp(300.0, 125.0), sp(-140.0, 175.0), sp(140.0, 175.0), sp(0.0, 130.0)],
            ),
            (
                "冥纸院落",
                vec![obs(0.0, 30.0, 56.0, 32.0), obs(-300.0, -60.0, 26.0, 26.0), obs(300.0, -60.0, 26.0, 26.0)],
                vec![sp(-350.0, 100.0), sp(350.0, 100.0), sp(-180.0, 180.0), sp(180.0, 180.0), sp(0.0, 60.0)],
            ),
        ],
        elite: (
            "纸人出巡（精英）",
            vec![obs(-200.0, 40.0, 30.0, 46.0), obs(200.0, 40.0, 30.0, 46.0)],
            vec![sp(-240.0, 140.0), sp(240.0, 140.0), sp(0.0, 170.0)],
        ),
        shop_name: "祠堂香案",
        npc_name: "扎纸匠 · 奇遇",
        boss_name: "喜堂 · 纸嫁衣邪魅",
        boss_obstacles: vec![obs(-250.0, 0.0, 30.0, 34.0), obs(250.0, 0.0, 30.0, 34.0)],
    }
    .build()
}

/// 雾锁蜀道（Route B Biome 2）6 张手工模板
pub fn shu_road_templates() -> Vec<RoomTemplate> {
    RouteBSet {
        prefix: "sr",
        combat: [
            (
                "悬空栈道",
                vec![obs(-285.0, 10.0, 48.0, 24.0), obs(285.0, 10.0, 48.0, 24.0)],
                vec![sp(-320.0, 130.0), sp(320.0, 130.0), sp(-150.0, 180.0), sp(150.0, 180.0), sp(0.0, 120.0)],
            ),
            (
                "云雾石阶",
                vec![obs(-150.0, 60.0, 34.0, 28.0), obs(150.0, 60.0, 34.0, 28.0), obs(0.0, -60.0, 60.0, 22.0)],
                vec![sp(-360.0, 110.0), sp(360.0, 110.0), sp(-200.0, 175.0), sp(200.0, 175.0), sp(0.0, 55.0), sp(-80.0, 165.0)],
            ),
        ],
        elite: (
            "雾中伏击（精英）",
            vec![obs(0.0, 20.0, 46.0, 40.0), obs(-310.0, 90.0, 24.0, 24.0), obs(310.0, 90.0, 24.0, 24.0)],
            vec![sp(-260.0, 145.0), sp(260.0, 145.0), sp(0.0, 180.0)],
        ),
        shop_name: "山驿茶棚",
        npc_name: "雾中道人 · 奇遇",
        boss_name: "云顶平台 · 云雾仙鹤",
        boss_obstacles: vec![obs(-290.0, 20.0, 42.0, 22.0), obs(290.0, 20.0, 42.0, 22.0)],
    }
    .build()
}

/// 破败瑶池（Route B Biome 3）6 张手工模板
pub fn ruined_yaochi_templates() -> Vec<RoomTemplate> {
    RouteBSet {
        prefix: "ry",
        combat: [
            (
                "残破白玉栏",
                vec![obs(0.0, 0.0, 44.0, 28.0)],
                vec![sp(-310.0, 125.0), sp(310.0, 125.0), sp(-160.0, 175.0), sp(160.0, 175.0), sp(0.0, 140.0)],
            ),
            (
                "瑶池残荷",
                vec![obs(-220.0, 40.0, 30.0, 30.0), obs(220.0, 40.0, 30.0, 30.0), obs(0.0, -80.0, 50.0, 20.0)],
                vec![sp(-350.0, 100.0), sp(350.0, 100.0), sp(-180.0, 180.0), sp(180.0, 180.0), sp(0.0, 70.0), sp(80.0, 165.0)],
            ),
        ],
        elite: (
            "堕仙遗庭（精英）",
            vec![obs(-180.0, 0.0, 28.0, 52.0), obs(180.0, 0.0, 28.0, 52.0)],
            vec![sp(-250.0, 140.0), sp(250.0, 140.0), sp(0.0, 175.0)],
        ),
        shop_name: "仙酿摊位",
        npc_name: "瑶池残魂 · 奇遇",
        boss_name: "瑶池仙岛 · 堕仙剑灵",
        boss_obstacles: vec![obs(-300.0, 0.0, 34.0, 34.0), obs(300.0, 0.0, 34.0, 34.0), obs(0.0, 20.0, 38.0, 20.0)],
    }
    .build()
}

/// 南天门（Route B Biome 4 终局）6 张手工模板
pub fn south_gate_templates() -> Vec<RoomTemplate> {
    RouteBSet {
        prefix: "sg",
        combat: [
            (
                "登天玉阶",
                vec![obs(-300.0, -10.0, 38.0, 38.0), obs(300.0, -10.0, 38.0, 38.0)],
                vec![sp(-330.0, 130.0), sp(330.0, 130.0), sp(-170.0, 180.0), sp(170.0, 180.0), sp(0.0, 130.0)],
            ),
            (
                "天门校场",
                vec![obs(-160.0, 60.0, 36.0, 30.0), obs(160.0, 60.0, 36.0, 30.0), obs(0.0, -40.0, 70.0, 24.0)],
                vec![sp(-360.0, 110.0), sp(360.0, 110.0), sp(-210.0, 175.0), sp(210.0, 175.0), sp(0.0, 80.0), sp(-90.0, 170.0)],
            ),
        ],
        elite: (
            "天兵阵列（精英）",
            vec![obs(-240.0, 20.0, 32.0, 44.0), obs(0.0, 20.0, 32.0, 44.0), obs(240.0, 20.0, 32.0, 44.0)],
            vec![sp(-280.0, 145.0), sp(280.0, 145.0), sp(0.0, 180.0)],
        ),
        shop_name: "天门整备",
        npc_name: "天门守将 · 奇遇",
        boss_name: "南天门下 · 天门镇守巨灵",
        boss_obstacles: vec![obs(-320.0, 0.0, 36.0, 36.0), obs(320.0, 0.0, 36.0, 36.0)],
    }
    .build()
}
