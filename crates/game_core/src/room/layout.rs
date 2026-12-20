use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum BiomeId {
    #[default]
    GhostMarket,
    BloodRiver,
    WrongfulCity,
    SenluoPalace,
}

impl BiomeId {
    pub fn display_name(self) -> &'static str {
        match self {
            BiomeId::GhostMarket => "鬼市灯街",
            BiomeId::BloodRiver => "奈何血河",
            BiomeId::WrongfulCity => "枉死城 · 刀山火海",
            BiomeId::SenluoPalace => "森罗大殿",
        }
    }

    pub fn boss_label(self) -> &'static str {
        match self {
            BiomeId::GhostMarket => "黑白无常",
            BiomeId::BloodRiver => "河伯化身",
            BiomeId::WrongfulCity => "钟馗试炼",
            BiomeId::SenluoPalace => "阎罗天子",
        }
    }

    pub fn next(self) -> Option<BiomeId> {
        match self {
            BiomeId::GhostMarket => Some(BiomeId::BloodRiver),
            BiomeId::BloodRiver => Some(BiomeId::WrongfulCity),
            BiomeId::WrongfulCity => Some(BiomeId::SenluoPalace),
            BiomeId::SenluoPalace => None,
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
    IncenseCoin,
    HealTea,
    Shop,
    Npc,
    Boss,
    NextBiome,
}

impl DoorReward {
    pub fn label(self) -> &'static str {
        match self {
            DoorReward::BoonThunder => "雷部神敕",
            DoorReward::BoonStove => "司灶神敕",
            DoorReward::IncenseCoin => "香火钱袋",
            DoorReward::HealTea => "还魂热茶",
            DoorReward::Shop => "货郎摊位",
            DoorReward::Npc => "茶棚奇遇",
            DoorReward::Boss => "守关首领",
            DoorReward::NextBiome => "前往下一幽冥域",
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
#[derive(Debug, Clone, Copy)]
pub struct ObstacleRect {
    pub center: Vec2,
    pub half_size: Vec2,
}

/// 出口房门
#[derive(Debug, Clone)]
pub struct ExitDoor {
    pub index: usize,
    pub pos: Vec2,
    pub reward: DoorReward,
    pub next_kind: RoomKind,
}

/// 手工精调竞技场房间模板（杜绝纯随机拼接地形）
#[derive(Debug, Clone)]
pub struct RoomTemplate {
    pub id: String,
    pub name: String,
    pub kind: RoomKind,
    pub player_spawn: Vec2,
    pub enemy_spawns: Vec<Vec2>,
    pub obstacles: Vec<ObstacleRect>,
    pub lanterns: Vec<Vec2>,
}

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
