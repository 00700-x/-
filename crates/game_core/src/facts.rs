use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// 事实账本：驱动「死亡即叙事」的条件优先级对话与局外解锁
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorldFacts {
    pub flags: HashSet<String>,
    pub counters: HashMap<String, i64>,
    pub seen_dialogues: HashSet<String>,
}

impl WorldFacts {
    pub fn set_flag(&mut self, flag: impl Into<String>) {
        self.flags.insert(flag.into());
    }

    pub fn has_flag(&self, flag: &str) -> bool {
        self.flags.contains(flag)
    }

    pub fn inc_counter(&mut self, key: impl Into<String>, delta: i64) -> i64 {
        let entry = self.counters.entry(key.into()).or_insert(0);
        *entry += delta;
        *entry
    }

    pub fn get_counter(&self, key: &str) -> i64 {
        self.counters.get(key).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_facts_tracks_flags_and_counters() {
        let mut facts = WorldFacts::default();
        facts.set_flag("killed_by_boss_1");
        assert!(facts.has_flag("killed_by_boss_1"));
        assert_eq!(facts.inc_counter("runs_count", 1), 1);
        assert_eq!(facts.inc_counter("runs_count", 2), 3);
        assert_eq!(facts.get_counter("runs_count"), 3);
    }
}
