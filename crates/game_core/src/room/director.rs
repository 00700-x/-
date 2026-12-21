use glam::Vec2;
use rand::seq::SliceRandom;
use rand::Rng;

use crate::rng::SeededRngSet;
use crate::room::layout::{
    blood_river_templates, ghost_market_templates, paper_village_templates,
    ruined_yaochi_templates, senluo_palace_templates, shu_road_templates, south_gate_templates,
    wrongful_city_templates, BiomeId, DoorReward, ExitDoor, RoomKind, RoomTemplate,
};

/// 多生态区（Route A 下行·闯九幽 / Route B 上行·登天门）多门奖励预告与节奏调度器
pub struct RunDirector {
    pub biome: BiomeId,
    pub templates: Vec<RoomTemplate>,
    pub depth: u32,
    pub total_rooms: u32,
    pub last_template_id: String,
    pub last_reward: Option<DoorReward>,
    pub visited_shop: bool,
    pub visited_npc: bool,
    pub visited_elite: bool,
    pub current_reward: DoorReward,
}

impl RunDirector {
    pub const BIOME_1_ROOMS: u32 = 8;
    pub const BIOME_2_ROOMS: u32 = 6;
    pub const BIOME_3_ROOMS: u32 = 4;
    pub const BIOME_4_ROOMS: u32 = 3;
    pub const ROUTE_B_ROOMS: u32 = 3;

    pub fn new() -> Self {
        Self {
            biome: BiomeId::GhostMarket,
            templates: ghost_market_templates(),
            depth: 1,
            total_rooms: Self::BIOME_1_ROOMS,
            last_template_id: String::new(),
            last_reward: None,
            visited_shop: false,
            visited_npc: false,
            visited_elite: false,
            current_reward: DoorReward::BoonThunder,
        }
    }

    pub fn reset(&mut self) {
        self.enter_biome(BiomeId::GhostMarket);
    }

    pub fn enter_biome(&mut self, biome: BiomeId) {
        self.biome = biome;
        self.templates = match biome {
            BiomeId::GhostMarket => ghost_market_templates(),
            BiomeId::BloodRiver => blood_river_templates(),
            BiomeId::WrongfulCity => wrongful_city_templates(),
            BiomeId::SenluoPalace => senluo_palace_templates(),
            BiomeId::PaperVillage => paper_village_templates(),
            BiomeId::ShuRoad => shu_road_templates(),
            BiomeId::RuinedYaochi => ruined_yaochi_templates(),
            BiomeId::SouthGate => south_gate_templates(),
        };
        self.depth = 1;
        self.total_rooms = match biome {
            BiomeId::GhostMarket => Self::BIOME_1_ROOMS,
            BiomeId::BloodRiver => Self::BIOME_2_ROOMS,
            BiomeId::WrongfulCity => Self::BIOME_3_ROOMS,
            BiomeId::SenluoPalace => Self::BIOME_4_ROOMS,
            BiomeId::PaperVillage
            | BiomeId::ShuRoad
            | BiomeId::RuinedYaochi
            | BiomeId::SouthGate => Self::ROUTE_B_ROOMS,
        };
        self.last_template_id.clear();
        self.last_reward = None;
        self.visited_shop = false;
        self.visited_npc = false;
        self.visited_elite = false;
        self.current_reward = DoorReward::BoonThunder;
    }

    pub fn pick_template(&mut self, kind: RoomKind, rng: &mut SeededRngSet) -> RoomTemplate {
        let candidates: Vec<&RoomTemplate> = self
            .templates
            .iter()
            .filter(|t| t.kind == kind)
            .collect();

        let non_repeat: Vec<&RoomTemplate> = candidates
            .iter()
            .copied()
            .filter(|t| t.id != self.last_template_id)
            .collect();

        let pool = if !non_repeat.is_empty() {
            non_repeat
        } else {
            candidates
        };

        let chosen = pool
            .choose(&mut rng.room)
            .copied()
            .unwrap_or(&self.templates[0]);
        self.last_template_id = chosen.id.clone();
        chosen.clone()
    }

    /// 根据当前深度生成出口房门预告（保障商店/奇遇/精英至少出现一次，第 8 房直达黑白无常）
    pub fn generate_doors(&self, rng: &mut SeededRngSet) -> Vec<ExitDoor> {
        let next_depth = self.depth + 1;

        if next_depth >= self.total_rooms {
            return vec![ExitDoor {
                index: 0,
                pos: Vec2::new(0.0, 268.0),
                reward: DoorReward::Boss,
                next_kind: RoomKind::Boss,
            }];
        }

        // 第 7 房（Boss 前一房）保证能遇到商店
        if next_depth == self.total_rooms - 1 && !self.visited_shop {
            return vec![
                ExitDoor {
                    index: 0,
                    pos: Vec2::new(-160.0, 268.0),
                    reward: DoorReward::Shop,
                    next_kind: RoomKind::Shop,
                },
                ExitDoor {
                    index: 1,
                    pos: Vec2::new(160.0, 268.0),
                    reward: DoorReward::HealTea,
                    next_kind: RoomKind::Combat,
                },
            ];
        }

        // 第 4~5 房优先提供精英 / 奇遇房
        let mut pool = vec![
            DoorReward::BoonThunder,
            DoorReward::BoonStove,
            DoorReward::IncenseCoin,
            DoorReward::HealTea,
        ];

        // 避免连续出现同质奖励
        if let Some(last) = self.last_reward {
            pool.retain(|r| *r != last);
        }

        let mut picked: Vec<(DoorReward, RoomKind)> = Vec::new();

        let has_elite = self.templates.iter().any(|t| t.kind == RoomKind::Elite);
        let has_npc = self.templates.iter().any(|t| t.kind == RoomKind::Npc);
        let has_shop = self.templates.iter().any(|t| t.kind == RoomKind::Shop);

        if next_depth == 4 && has_elite && !self.visited_elite {
            picked.push((DoorReward::BoonThunder, RoomKind::Elite));
        } else if next_depth == 3 && has_npc && !self.visited_npc {
            picked.push((DoorReward::Npc, RoomKind::Npc));
        } else if next_depth >= 5 && has_shop && !self.visited_shop {
            picked.push((DoorReward::Shop, RoomKind::Shop));
        } else if next_depth == self.total_rooms - 1 && has_shop && !self.visited_shop {
            picked.push((DoorReward::Shop, RoomKind::Shop));
        }

        let door_count: usize = if rng.room.gen::<f32>() < 0.5 { 2 } else { 3 };
        pool.shuffle(&mut rng.room);
        for r in pool {
            if picked.len() >= door_count {
                break;
            }
            if !picked.iter().any(|(pr, _)| *pr == r) {
                picked.push((r, r.room_kind()));
            }
        }

        let xs: &[f32] = match picked.len() {
            1 => &[0.0],
            2 => &[-165.0, 165.0],
            _ => &[-260.0, 0.0, 260.0],
        };

        picked
            .into_iter()
            .enumerate()
            .map(|(i, (reward, next_kind))| ExitDoor {
                index: i,
                pos: Vec2::new(xs[i], 268.0),
                reward,
                next_kind,
            })
            .collect()
    }

    pub fn advance_to(&mut self, reward: DoorReward, kind: RoomKind, rng: &mut SeededRngSet) -> RoomTemplate {
        self.depth = (self.depth + 1).min(self.total_rooms);
        self.last_reward = Some(reward);
        self.current_reward = reward;
        match kind {
            RoomKind::Shop => self.visited_shop = true,
            RoomKind::Npc => self.visited_npc = true,
            RoomKind::Elite => self.visited_elite = true,
            _ => {}
        }
        self.pick_template(kind, rng)
    }
}

impl Default for RunDirector {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biome_1_schedule_reaches_boss_and_guarantees_shop() {
        let mut director = RunDirector::new();
        let mut rng = SeededRngSet::from_seed(2026);

        let mut saw_shop = false;
        let mut reached_boss = false;

        for _ in 0..RunDirector::BIOME_1_ROOMS {
            let doors = director.generate_doors(&mut rng);
            assert!(!doors.is_empty());
            let choice = doors
                .iter()
                .find(|d| d.next_kind == RoomKind::Shop)
                .unwrap_or(&doors[0]);
            if choice.next_kind == RoomKind::Shop {
                saw_shop = true;
            }
            if choice.next_kind == RoomKind::Boss {
                reached_boss = true;
                break;
            }
            director.advance_to(choice.reward, choice.next_kind, &mut rng);
        }

        assert!(saw_shop, "Biome 1 should guarantee a Shop room");
        assert!(reached_boss, "Biome 1 should culminate in 黑白无常 Boss room");
    }
}
