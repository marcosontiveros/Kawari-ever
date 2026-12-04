//! The hunting log (MonsterNote): kill counts per entry, saved as JSON in the `hunting_log` table.
//!
//! From a retail capture (Marauder, rank 1):
//! - Each entry is a MonsterNote row: (hunting log + 1) * 10000 + rank * 10 + 1..10, so 30001 to 30010
//!   for the Marauder's first rank. It has up to 4 targets (MonsterNoteTarget → BNpcName) and how many
//!   kills each needs.
//! - Killing a target sends ActorControlSelf 542 (entry, target index, kills, 0), right after the
//!   enemy is defeated and before its EXP.
//! - When the entry is complete, ActorControlSelf 543 (entry, kills needed, 0, 0), then the entry's
//!   EXP reward (MonsterNote's Reward), as EXP from no actor.
//! - Then `HuntingLogCategory` (opcode 898) with the kill counts of the whole rank. Completed entries
//!   keep their counts. Its flags have 5 bits per entry: bit 5 * entry + target for each target that
//!   is done, and bit 5 * entry + 4 once the entry is (0x220 after the second entry, 0x231 after the
//!   first one too).
//! - At login retail sends one `HuntingLogCategory` per hunting log (0 to 11), with context 0xFFFFFFFF.

use std::collections::BTreeMap;

use serde_derive::{Deserialize, Serialize};

/// Entries per rank.
pub const ENTRIES_PER_RANK: u32 = 10;
/// Ranks per hunting log.
pub const RANKS: u8 = 5;

/// A MonsterNote row, as read from the game data.
#[derive(Debug, Clone, Copy, Default)]
pub struct HuntingLogEntry {
    pub reward_exp: u32,
    /// (BNpcName id, kills needed), (0, 0) when unused.
    pub targets: [(u32, u8); 4],
}

/// The progress of one hunting log (one classjob, like Marauder).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HuntingLogProgress {
    /// The current rank, counting from 0.
    #[serde(default)]
    pub rank: u8,
    /// Kills of each target, by entry id. Completed entries keep theirs, like retail.
    #[serde(default)]
    pub kills: BTreeMap<u32, [u8; 4]>,
    /// Completed entries.
    #[serde(default)]
    pub completed: Vec<u32>,
}

/// Everything saved in the database, by hunting log (category).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HuntingLogData {
    #[serde(default)]
    pub logs: BTreeMap<u32, HuntingLogProgress>,
}

impl HuntingLogData {
    pub fn from_json(json: &str) -> Self {
        serde_json::from_str(json).unwrap_or_else(|err| {
            tracing::warn!("Failed to read the hunting log ({err}), starting over");
            Self::default()
        })
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }
}

/// What happened to an entry after a kill, to tell the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HuntingLogUpdate {
    /// ActorControlSelf 542.
    Kill {
        entry: u32,
        target_index: u32,
        kills: u32,
    },
    /// ActorControlSelf 543, then the reward.
    EntryComplete {
        entry: u32,
        needed: u32,
        reward_exp: u32,
    },
    /// Every entry of the rank is complete, and the next rank starts.
    /// TODO: retail surely sends something for this, it isn't captured yet.
    RankComplete { rank: u8 },
}

/// The quests that unlock a class hunting log: its "Way of the ..." quest, in the version for the class
/// you started with and the one for a class you pick up later. Kills don't count before one of them
/// is complete. Categories are `ClassJob.MonsterNote + 1`, the jobs share their class's log.
/// Grand Company logs (and any other category) aren't limited here.
pub fn unlock_quests(category: u32) -> &'static [u32] {
    match category {
        1 => &[253, 285], // Gladiator
        2 => &[533, 532], // Pugilist
        3 => &[311, 310], // Marauder
        4 => &[23, 132],  // Lancer
        5 => &[21, 131],  // Archer
        6 => &[22, 133],  // Conjurer
        7 => &[345, 344], // Thaumaturge
        8 => &[453, 452], // Arcanist
        12 => &[102],     // Rogue ("My First Daggers", not verified)
        _ => &[],
    }
}

/// Whether hunting log `category` is unlocked, given which quests are complete.
pub fn is_unlocked(category: u32, quest_completed: impl Fn(u32) -> bool) -> bool {
    let quests = unlock_quests(category);
    quests.is_empty() || quests.iter().any(|quest| quest_completed(*quest))
}

/// The first entry id of `rank` in hunting log `category`.
pub fn first_entry(category: u32, rank: u8) -> u32 {
    category * 10000 + rank as u32 * ENTRIES_PER_RANK + 1
}

/// The kill counts of the current rank, for `HuntingLogCategory`: entry * 4 + target.
pub fn rank_kill_counts(progress: &HuntingLogProgress, category: u32) -> [u8; 40] {
    let mut counts = [0u8; 40];
    let first = first_entry(category, progress.rank);
    for (index, chunk) in counts.chunks_mut(4).enumerate() {
        if let Some(kills) = progress.kills.get(&(first + index as u32)) {
            chunk.copy_from_slice(kills);
        }
    }
    counts
}

/// The flags of the current rank, for `HuntingLogCategory`.
pub fn rank_complete_flags(
    progress: &HuntingLogProgress,
    category: u32,
    get_entry: impl Fn(u32) -> Option<HuntingLogEntry>,
) -> u64 {
    let mut flags = 0u64;
    let first = first_entry(category, progress.rank);
    for index in 0..ENTRIES_PER_RANK {
        let id = first + index;
        let Some(entry) = get_entry(id) else {
            continue;
        };
        let kills = progress.kills.get(&id).copied().unwrap_or_default();
        for (target, (_, needed)) in entry.targets.iter().enumerate() {
            if *needed > 0 && kills[target] >= *needed {
                flags |= 1 << (5 * index + target as u32);
            }
        }
        if progress.completed.contains(&id) {
            flags |= 1 << (5 * index + 4);
        }
    }
    flags
}

/// Counts a kill of an enemy named `name_id`, and returns what the client needs to know.
/// `get_entry` reads a MonsterNote row.
pub fn record_kill(
    progress: &mut HuntingLogProgress,
    category: u32,
    name_id: u32,
    get_entry: impl Fn(u32) -> Option<HuntingLogEntry>,
) -> Vec<HuntingLogUpdate> {
    let mut updates = Vec::new();
    if progress.rank >= RANKS {
        return updates;
    }

    let first = first_entry(category, progress.rank);
    let rank_entries: Vec<(u32, HuntingLogEntry)> = (first..first + ENTRIES_PER_RANK)
        .filter_map(|id| Some((id, get_entry(id)?)))
        .collect();

    for (id, entry) in &rank_entries {
        if progress.completed.contains(id) {
            continue;
        }
        let Some(target_index) = entry
            .targets
            .iter()
            .position(|(target_name, needed)| *needed > 0 && *target_name == name_id)
        else {
            continue;
        };

        let kills = progress.kills.entry(*id).or_default();
        let needed = entry.targets[target_index].1;
        if kills[target_index] >= needed {
            continue;
        }
        kills[target_index] += 1;
        updates.push(HuntingLogUpdate::Kill {
            entry: *id,
            target_index: target_index as u32,
            kills: kills[target_index] as u32,
        });

        let done = entry
            .targets
            .iter()
            .zip(kills.iter())
            .all(|((_, needed), kills)| kills >= needed);
        if done {
            progress.completed.push(*id);
            updates.push(HuntingLogUpdate::EntryComplete {
                entry: *id,
                needed: entry
                    .targets
                    .iter()
                    .map(|(_, n)| *n as u32)
                    .max()
                    .unwrap_or(0),
                reward_exp: entry.reward_exp,
            });
        }
    }

    // The rank is over once all of its entries are
    if !rank_entries.is_empty()
        && rank_entries
            .iter()
            .all(|(id, _)| progress.completed.contains(id))
    {
        updates.push(HuntingLogUpdate::RankComplete {
            rank: progress.rank,
        });
        progress.rank += 1;
    }

    updates
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHARF_RAT: u32 = 417;
    const LITTLE_LADYBUG: u32 = 49;

    fn marauder_rank_1(id: u32) -> Option<HuntingLogEntry> {
        let target = match id {
            30001 => LITTLE_LADYBUG,
            30002 => WHARF_RAT,
            30003..=30010 => 1000 + id,
            _ => return None,
        };
        Some(HuntingLogEntry {
            reward_exp: if id == 30002 { 180 } else { 75 },
            targets: [(target, 3), (0, 0), (0, 0), (0, 0)],
        })
    }

    #[test]
    fn entry_ids_like_retail() {
        assert_eq!(first_entry(3, 0), 30001);
        assert_eq!(first_entry(3, 1), 30011);
    }

    #[test]
    fn wharf_rats_like_retail() {
        let mut progress = HuntingLogProgress::default();
        let kill = |progress: &mut HuntingLogProgress| {
            record_kill(progress, 3, WHARF_RAT, marauder_rank_1)
        };
        assert_eq!(
            kill(&mut progress),
            vec![HuntingLogUpdate::Kill {
                entry: 30002,
                target_index: 0,
                kills: 1
            }]
        );
        kill(&mut progress);
        assert_eq!(
            kill(&mut progress),
            vec![
                HuntingLogUpdate::Kill {
                    entry: 30002,
                    target_index: 0,
                    kills: 3
                },
                HuntingLogUpdate::EntryComplete {
                    entry: 30002,
                    needed: 3,
                    reward_exp: 180
                }
            ]
        );
        // Done, more rats don't count
        assert!(kill(&mut progress).is_empty());

        // Like retail's HuntingLogCategory: the second entry's counter is at 4, and stays at 3
        let counts = rank_kill_counts(&progress, 3);
        assert_eq!(counts[4], 3);
        assert_eq!(counts.iter().map(|x| *x as u32).sum::<u32>(), 3);
        assert_eq!(rank_complete_flags(&progress, 3, marauder_rank_1), 0x220);

        // Then the ladybugs, like retail
        for _ in 0..3 {
            record_kill(&mut progress, 3, LITTLE_LADYBUG, marauder_rank_1);
        }
        assert_eq!(rank_complete_flags(&progress, 3, marauder_rank_1), 0x231);

        // And it survives being saved
        let mut data = HuntingLogData::default();
        data.logs.insert(3, progress.clone());
        assert_eq!(HuntingLogData::from_json(&data.to_json()), data);
    }

    #[test]
    fn flags_like_retail() {
        // Entries 1 to 6 and 10 of the Marauder's first rank complete
        let mut progress = HuntingLogProgress::default();
        for id in [30001, 30002, 30003, 30004, 30005, 30006, 30010] {
            progress.kills.insert(id, [3, 0, 0, 0]);
            progress.completed.push(id);
        }
        assert_eq!(
            rank_complete_flags(&progress, 3, marauder_rank_1),
            0x0002_2000_2318_C631
        );
    }

    #[test]
    fn rank_completes() {
        let mut progress = HuntingLogProgress {
            completed: (30001..=30009).collect(),
            ..Default::default()
        };
        for _ in 0..2 {
            record_kill(&mut progress, 3, 1000 + 30010, marauder_rank_1);
        }
        let updates = record_kill(&mut progress, 3, 1000 + 30010, marauder_rank_1);
        assert_eq!(
            updates.last(),
            Some(&HuntingLogUpdate::RankComplete { rank: 0 })
        );
        assert_eq!(progress.rank, 1);
    }

    #[test]
    fn marauder_log_needs_way_of_the_marauder() {
        assert!(!is_unlocked(3, |_| false));
        assert!(is_unlocked(3, |quest| quest == 311));
        assert!(is_unlocked(3, |quest| quest == 310));
        assert!(!is_unlocked(3, |quest| quest == 313));
        // Grand Company logs aren't limited by a class quest
        assert!(is_unlocked(9, |_| false));
    }
}
