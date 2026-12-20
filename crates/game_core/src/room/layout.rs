use glam::Vec2;
use serde::{Deserialize, Serialize};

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
            RoomKind::Combat => "鬼市激战",
            RoomKind::Elite => "精英夜叉",
            RoomKind::Shop => "鬼市货摊",
            RoomKind::Npc => "奇遇茶棚",
            RoomKind::Boss => "无常查验",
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
}

impl DoorReward {
    pub fn label(self) -> &'static str {
        match self {
            DoorReward::BoonThunder => "雷部神敕",
            DoorReward::BoonStove => "司灶神敕",
            DoorReward::IncenseCoin => "香火钱袋",
            DoorReward::HealTea => "还魂热茶",
            DoorReward::Shop => "鬼市货摊",
            DoorReward::Npc => "茶棚奇遇",
            DoorReward::Boss => "黑白无常",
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
