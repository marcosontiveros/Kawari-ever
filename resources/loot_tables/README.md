# Loot tables

Enemy loot tables copied from [Sapphire](https://github.com/SapphireServer/Sapphire) (`data/lootTables/bnpc`), licensed under the AGPL-3.0 like Kawari.

Each table is named after the enemy's English name (`bnpc_wharfRat` for Wharf Rat). Kawari looks them up with the enemy's `BNpcName`. Each pool picks `pick.min`-`pick.max` items by weight, and an item with id 0 means "nothing".

How often a kill rolls its table is set with `enemy_loot_chance` in the world config (25 % by default, from retail captures).
