//! Enemy loot tables.
//!
//! The tables come from Sapphire (`data/lootTables/bnpc`) and live in `resources/loot_tables/`.
//! Each one is named after the enemy's English name (Wharf Rat → `bnpc_wharfRat`), so we look
//! them up by the enemy's `BNpcName`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

use kawari::config::get_config;
use serde_derive::Deserialize;

#[derive(Debug, Clone, Deserialize)]
struct Range {
    min: u32,
    max: u32,
}

#[derive(Debug, Clone, Deserialize)]
struct LootItem {
    /// 0 means "nothing".
    id: u32,
    weight: u32,
    #[serde(rename = "isHq", default)]
    is_hq: bool,
    quantity: Range,
}

#[derive(Debug, Clone, Deserialize)]
struct LootPool {
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default)]
    duplicates: bool,
    pick: Range,
    items: Vec<LootItem>,
}

#[derive(Debug, Clone, Deserialize)]
struct LootTable {
    #[serde(rename = "lootTable")]
    name: String,
    pools: Vec<LootPool>,
}

fn default_true() -> bool {
    true
}

/// An item that dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LootDrop {
    pub item_id: u32,
    pub quantity: u32,
    pub is_hq: bool,
}

/// Turns "bnpc_wharfRat" and "Wharf Rat" into the same key ("wharfrat").
fn normalize_name(name: &str) -> String {
    name.strip_prefix("bnpc_")
        .unwrap_or(name)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn load_tables_from(dir: &Path, tables: &mut HashMap<String, LootTable>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            load_tables_from(&path, tables);
        } else if path.extension().is_some_and(|ext| ext == "json") {
            let Ok(contents) = std::fs::read_to_string(&path) else {
                continue;
            };
            match serde_json::from_str::<LootTable>(&contents) {
                // Additional resource paths are loaded first, so they win
                Ok(table) => {
                    tables.entry(normalize_name(&table.name)).or_insert(table);
                }
                Err(err) => tracing::warn!("Failed to read loot table {path:?}: {err}"),
            }
        }
    }
}

fn tables() -> &'static HashMap<String, LootTable> {
    static TABLES: OnceLock<HashMap<String, LootTable>> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut tables = HashMap::new();
        for path in &get_config().filesystem.additional_resource_paths {
            load_tables_from(&Path::new(path).join("loot_tables"), &mut tables);
        }
        load_tables_from(Path::new("resources/loot_tables"), &mut tables);
        tracing::info!("Loaded {} loot tables", tables.len());
        tables
    })
}

/// Loads the loot tables now. Do it at startup: loading them in the middle of the first kill blocks that
/// player's connection for seconds.
pub fn preload_loot_tables() {
    tables();
}

/// Picks one item by weight, like Sapphire's `LootTableMgr::pickWeightedItem`.
fn pick_weighted(items: &[LootItem]) -> Option<usize> {
    let total: u32 = items.iter().map(|item| item.weight).sum();
    if total == 0 {
        return None;
    }
    let roll = fastrand::u32(1..=total);
    let mut cumulative = 0;
    items.iter().position(|item| {
        cumulative += item.weight;
        roll <= cumulative
    })
}

fn roll_table(table: &LootTable) -> Vec<LootDrop> {
    let mut drops = Vec::new();
    for pool in table.pools.iter().filter(|pool| pool.enabled) {
        let picks = fastrand::u32(pool.pick.min..=pool.pick.max.max(pool.pick.min));
        let mut available = pool.items.clone();
        for _ in 0..picks {
            let Some(index) = pick_weighted(&available) else {
                break;
            };
            let item = available[index].clone();
            let quantity =
                fastrand::u32(item.quantity.min..=item.quantity.max.max(item.quantity.min));
            if item.id != 0 && quantity > 0 {
                // Several pools can give the same item (Wharf Rat has two Animal Skin pools)
                match drops.iter_mut().find(|drop: &&mut LootDrop| {
                    drop.item_id == item.id && drop.is_hq == item.is_hq
                }) {
                    Some(drop) => drop.quantity += quantity,
                    None => drops.push(LootDrop {
                        item_id: item.id,
                        quantity,
                        is_hq: item.is_hq,
                    }),
                }
            }
            if !pool.duplicates {
                available.retain(|other| other.id != item.id);
            }
        }
    }
    drops
}

/// Rolls the loot for an enemy called `enemy_name` (its English `BNpcName`).
///
/// Not every kill rolls its table: `chance_percent` decides that first. In retail captures only
/// about a quarter of the kills dropped anything (3 of 12 FATE enemies, and none of 6 normal ones),
/// while Sapphire's tables alone would drop something almost every time.
pub fn roll_enemy_loot(enemy_name: &str, chance_percent: u8) -> Vec<LootDrop> {
    let Some(table) = tables().get(&normalize_name(enemy_name)) else {
        tracing::debug!("No loot table for {enemy_name}");
        return Vec::new();
    };
    if fastrand::u8(0..100) >= chance_percent {
        return Vec::new();
    }
    roll_table(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_sapphire_tables() {
        assert_eq!(normalize_name("bnpc_wharfRat"), normalize_name("Wharf Rat"));
        assert_eq!(
            normalize_name("bnpc_littleLadybug"),
            normalize_name("little ladybug")
        );
    }

    #[test]
    fn wharf_rat_drops_animal_skin() {
        let contents = std::fs::read_to_string(
            "../../resources/loot_tables/bnpc/UnknownGenus/bnpc_wharfRat.json",
        )
        .unwrap();
        let table: LootTable = serde_json::from_str(&contents).unwrap();
        for _ in 0..100 {
            for drop in roll_table(&table) {
                assert_eq!(drop.item_id, 5291);
                assert!((1..=2).contains(&drop.quantity));
            }
        }
    }
}
