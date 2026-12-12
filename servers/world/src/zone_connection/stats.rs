//! Managing statistics, including your classjob and other related information.

use crate::{
    GameData, ToServer, ZoneConnection,
    gamedata::Modifiers,
    inventory::{EquippedStorage, Storage},
};
use icarus::{ParamGrow::ParamGrowRow, Tribe::TribeRow};
use kawari::{
    common::{ActionCategory, MAXIMUM_RESTED_EXP, ObjectId},
    ipc::zone::{
        ActorControlCategory, PlayerStats, ServerZoneIpcData, ServerZoneIpcSegment, UpdateClassInfo,
    },
};
use mlua::{UserData, UserDataMethods};

/// Every BaseParam row, some of them may be useless.
#[derive(Default, Debug, Clone)]
pub struct BaseParameters {
    pub strength: u32,
    pub dexterity: u32,
    pub vitality: u32,
    pub intelligence: u32,
    pub mind: u32,
    pub piety: u32,
    pub hp: u32,
    pub mp: u32,
    pub tp: u32,
    pub gp: u32,
    pub cp: u32,
    pub physical_damage: u32,
    pub magic_damage: u32,
    pub delay: u32,
    pub additional_effect: u32,
    pub attack_speed: u32,
    pub block_rate: u32,
    pub block_strength: u32,
    pub tenacity: u32,
    pub attack_power: u32,
    pub defense: u32,
    pub direct_hit_rate: u32,
    pub evasion: u32,
    pub magic_defense: u32,
    pub critical_hit_power: u32,
    pub critical_hit_resilience: u32,
    pub critical_hit: u32,
    pub critical_hit_evasion: u32,
    pub slashing_resistance: u32,
    pub piercing_resistance: u32,
    pub blunt_resistance: u32,
    pub projectile_resistance: u32,
    pub attack_magic_potency: u32,
    pub healing_magic_potency: u32,
    pub enhancement_magic_potency: u32,
    pub elemental_bonus: u32,
    pub fire_resistance: u32,
    pub ice_resistance: u32,
    pub wind_resistance: u32,
    pub earth_resistance: u32,
    pub lightning_resistance: u32,
    pub water_resistance: u32,
    pub magic_resistance: u32,
    pub determination: u32,
    pub skill_speed: u32,
    pub spell_speed: u32,
    pub haste: u32,
    pub morale: u32,
    pub enmity: u32,
    pub enmity_reduction: u32,
    pub desynthesis_skill_gain: u32,
    pub exp_bonus: u32,
    pub regen: u32,
    pub special_attribute: u32,
    pub main_attribute: u32,
    pub secondary_attribute: u32,
    pub slow_resistance: u32,
    pub petrification_resistance: u32,
    pub paralysis_resistance: u32,
    pub silence_resistance: u32,
    pub blind_resistance: u32,
    pub posion_resistance: u32,
    pub stun_resistance: u32,
    pub sleep_resistance: u32,
    pub bind_resistance: u32,
    pub heavy_resistance: u32,
    pub doom_resistance: u32,
    pub reduced_durability_loss: u32,
    pub increased_spiritbond_gain: u32,
    pub craftmanship: u32,
    pub control: u32,
    pub gathering: u32,
    pub perception: u32,

    // Needed for cast time calculations
    /// The base value of substats at this level (ParamGrow's BaseSpeed, "level sub").
    pub base_speed: i32,
    /// ParamGrow's LevelModifier ("level div").
    pub level_modifier: i32,

    // Needed for damage calculations
    /// The level these parameters were calculated for.
    pub level: u32,
    /// The base value of main stats at this level ("level main").
    pub level_main: u32,
    /// The classjob modifier of the primary stat (100 = unchanged), used for weapon damage.
    pub primary_stat_modifier: u32,
    /// Physical damage of the main hand weapon.
    pub weapon_damage: u32,
    /// Delay of the main hand weapon, in milliseconds.
    pub weapon_delay_ms: u32,
    /// Whether this is a tank, which changes how attack power and tenacity scale.
    pub is_tank: bool,
    /// Scales the damage dealt, in percent. 0 means unchanged (100%).
    pub damage_percent: u32,
}

/// The base value of main stats (strength, vitality...) at a given level, also known as "level main".
///
/// It's not in the game data. Levels 1-5 are confirmed with retail captures (determination equals it),
/// 6-10 are community values, and up to 50 a curve through levels 5, 10 and 50 (202) is used.
/// Above 50 it interpolates between the values documented by the community.
pub fn level_main_stat(level: u32) -> u32 {
    const LOW_LEVELS: [u32; 10] = [20, 21, 22, 24, 26, 27, 29, 31, 33, 35];

    let level = level.clamp(1, 100);
    if level <= 10 {
        return LOW_LEVELS[level as usize - 1];
    }
    if level < 50 {
        let level = level as f64;
        return (19.638889 + 1.008333 * level + 0.052778 * level * level + 1e-6).floor() as u32;
    }

    const ANCHORS: [(u32, u32); 6] = [
        (50, 202),
        (60, 218),
        (70, 292),
        (80, 340),
        (90, 390),
        (100, 440),
    ];
    interpolate(&ANCHORS, level) as u32
}

/// Linearly interpolates between (level, value) points.
fn interpolate(anchors: &[(u32, u32)], level: u32) -> f64 {
    let first = anchors[0];
    if level <= first.0 {
        return first.1 as f64;
    }
    for pair in anchors.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        if level <= to.0 {
            let t = (level - from.0) as f64 / (to.0 - from.0) as f64;
            return from.1 as f64 + (to.1 as f64 - from.1 as f64) * t;
        }
    }
    anchors[anchors.len() - 1].1 as f64
}

/// How strongly attack power above the base raises damage, by level.
/// Fitted to a retail capture at levels 3-4 (about 30 for tanks); the higher levels are community values.
fn attack_power_modifier(level: u32, is_tank: bool) -> f64 {
    const TANK: [(u32, u32); 6] = [
        (1, 30),
        (50, 75),
        (70, 105),
        (80, 115),
        (90, 156),
        (100, 190),
    ];
    const OTHER: [(u32, u32); 6] = [
        (1, 37),
        (50, 94),
        (70, 125),
        (80, 165),
        (90, 195),
        (100, 237),
    ];
    interpolate(if is_tank { &TANK } else { &OTHER }, level)
}

impl BaseParameters {
    pub fn get_mut(&mut self, index: u8) -> &mut u32 {
        match index {
            0 => &mut self.strength, // HACK: Classjob #0 (used by enemies) index this value I think, so don't remove that without thinking first.
            1 => &mut self.strength,
            2 => &mut self.dexterity,
            3 => &mut self.vitality,
            4 => &mut self.intelligence,
            5 => &mut self.mind,
            6 => &mut self.piety,
            7 => &mut self.hp,
            8 => &mut self.mp,
            9 => &mut self.tp,
            10 => &mut self.gp,
            11 => &mut self.cp,
            12 => &mut self.physical_damage,
            13 => &mut self.magic_damage,
            14 => &mut self.delay,
            15 => &mut self.additional_effect,
            16 => &mut self.attack_speed,
            17 => &mut self.block_rate,
            18 => &mut self.block_strength,
            19 => &mut self.tenacity,
            20 => &mut self.attack_power,
            21 => &mut self.defense,
            22 => &mut self.direct_hit_rate,
            23 => &mut self.evasion,
            24 => &mut self.magic_defense,
            25 => &mut self.critical_hit_power,
            26 => &mut self.critical_hit_resilience,
            27 => &mut self.critical_hit,
            28 => &mut self.critical_hit_evasion,
            29 => &mut self.slashing_resistance,
            30 => &mut self.piercing_resistance,
            31 => &mut self.blunt_resistance,
            32 => &mut self.projectile_resistance,
            33 => &mut self.attack_magic_potency,
            34 => &mut self.healing_magic_potency,
            35 => &mut self.enhancement_magic_potency,
            36 => &mut self.elemental_bonus,
            37 => &mut self.fire_resistance,
            38 => &mut self.ice_resistance,
            39 => &mut self.wind_resistance,
            40 => &mut self.earth_resistance,
            41 => &mut self.lightning_resistance,
            42 => &mut self.water_resistance,
            43 => &mut self.magic_resistance,
            44 => &mut self.determination,
            45 => &mut self.skill_speed,
            46 => &mut self.spell_speed,
            47 => &mut self.haste,
            48 => &mut self.morale,
            49 => &mut self.enmity,
            50 => &mut self.enmity_reduction,
            51 => &mut self.desynthesis_skill_gain,
            52 => &mut self.exp_bonus,
            53 => &mut self.regen,
            54 => &mut self.special_attribute,
            55 => &mut self.main_attribute,
            56 => &mut self.secondary_attribute,
            57 => &mut self.slow_resistance,
            58 => &mut self.petrification_resistance,
            59 => &mut self.paralysis_resistance,
            60 => &mut self.silence_resistance,
            61 => &mut self.blind_resistance,
            62 => &mut self.posion_resistance,
            63 => &mut self.stun_resistance,
            64 => &mut self.sleep_resistance,
            65 => &mut self.bind_resistance,
            66 => &mut self.heavy_resistance,
            67 => &mut self.doom_resistance,
            68 => &mut self.reduced_durability_loss,
            69 => &mut self.increased_spiritbond_gain,
            70 => &mut self.craftmanship,
            71 => &mut self.control,
            72 => &mut self.gathering,
            73 => &mut self.perception,
            _ => unreachable!(),
        }
    }

    /// Calculates a set of attributes based on the level and class modifiers.
    pub fn perform_calculations(
        &mut self,
        primary_stat: u8,
        tribe_row: &TribeRow,
        param_grow: &ParamGrowRow,
        modifiers: &Modifiers,
        level: u32,
    ) {
        // Main stats start from "level main", substats from "level sub" (BaseSpeed).
        let level_main = level_main_stat(level);
        // Akh Morning data can't be extrapolated from game sheets, and it's missing a significant amount of entries from 50-70, so let's try making a decent approximation with the BaseSpeed, HpModifier and LevelModifier columns.
        self.strength = modifiers
            .apply_to(1, level_main)
            .saturating_add_signed(tribe_row.STR as i32);
        self.dexterity = modifiers
            .apply_to(2, level_main)
            .saturating_add_signed(tribe_row.DEX as i32);
        self.vitality = modifiers
            .apply_to(3, level_main)
            .saturating_add_signed(tribe_row.VIT as i32);
        self.intelligence = modifiers
            .apply_to(4, level_main)
            .saturating_add_signed(tribe_row.INT as i32);
        self.mind = modifiers
            .apply_to(5, level_main)
            .saturating_add_signed(tribe_row.MND as i32);
        self.piety = modifiers
            .apply_to(6, level_main)
            .saturating_add_signed(tribe_row.PIE as i32);

        self.spell_speed = param_grow.BaseSpeed as u32;
        self.tenacity = param_grow.BaseSpeed as u32;
        self.attack_power = *self.get_mut(primary_stat);
        self.skill_speed = self.tenacity;
        self.critical_hit = param_grow.BaseSpeed as u32;
        self.direct_hit_rate = param_grow.BaseSpeed as u32;
        // Determination starts from "level main", unlike the other substats.
        self.determination = level_main;
        self.haste = 100; // Controls cast times

        // This is fixed and isn't modified by any items in retail, so it's safe to be set here.
        self.mp = param_grow.MpModifier as u32;

        // Needed for cast time calculations
        self.base_speed = param_grow.BaseSpeed;
        self.level_modifier = param_grow.LevelModifier;

        self.level = level;
        self.level_main = level_main;
        self.primary_stat_modifier = modifiers.get(primary_stat) as u32;
    }

    // This should be called after item stat calculations.
    pub fn calculate_potencies(
        &mut self,
        param_grow: &ParamGrowRow,
        modifiers: Option<&Modifiers>,
    ) {
        // Attack power follows the primary stat (strength for Marauder, and so on), including gear.
        self.physical_damage = self.strength;
        self.attack_magic_potency = self.intelligence;
        self.healing_magic_potency = self.mind;

        // To calculate HP, we use a formula loosely inspired by Akh Morning and take some liberties to keep it fairly simple, at least for now.
        // TODO: This formula isn't the greatest for 1-50, as near the end of that range it's fairly low compared to retail. For level 80+ though it's pretty close.
        // In clearer terms without all the casts: (100 + hp_modifier + (total_vit - base_vit) * (level_mod / 100)) * job_hp_modifier
        let classjob_hp_mod;
        let classjob_vit_mod;

        if let Some(modifiers) = modifiers {
            classjob_hp_mod = modifiers.hp as f32 / 100.0;
            classjob_vit_mod = modifiers.vitality as f32 / 100.0;
        } else {
            classjob_hp_mod = 1.0;
            classjob_vit_mod = 1.0;
        };

        let hp_mod = param_grow.HpModifier as f32;
        let base_vit = (self.level_main as f32) * classjob_vit_mod;
        let lv_mod = param_grow.LevelModifier as f32;

        self.hp = (100.0
            + hp_mod
            + ((self.vitality as f32 - base_vit) * (lv_mod / 100.0)) * classjob_hp_mod)
            .round() as u32;
    }

    /// Calculates amount of physical damage to apply based on potency, following the community's
    /// damage formula (Allagan Studies), including the random ±5%.
    /// Returns the damage and whether it was a critical hit.
    fn calc_physical_damage(&self, potency: u32) -> (u16, bool) {
        let base =
            self.physical_damage_before_variance(potency, self.weapon_damage_factor() as f64);
        self.finish_damage(base)
    }

    /// Calculates auto-attack damage, which also scales with the weapon's delay.
    fn calc_auto_attack_damage(&self, potency: u32) -> (u16, bool) {
        let delay_ms = if self.weapon_delay_ms > 0 {
            self.weapon_delay_ms
        } else {
            3000
        };
        // Keeping the decimals here matches retail better (10.3 average at level 3 with a 3.20 delay axe).
        let auto_attack = self.weapon_damage_factor() as f64 * delay_ms as f64 / 3000.0;
        let base = self.physical_damage_before_variance(potency, auto_attack);
        self.finish_damage(base)
    }

    /// f(WD): weapon damage plus a part of "level main" depending on the classjob.
    fn weapon_damage_factor(&self) -> u64 {
        (self.level_main as u64 * self.primary_stat_modifier.max(1) as u64 / 1000)
            + self.weapon_damage as u64
    }

    /// The damage formula without the random variation (and without critical/direct hits).
    fn physical_damage_before_variance(&self, potency: u32, weapon_factor: f64) -> u64 {
        let level_main = self.level_main.max(1) as f64;
        let level_sub = self.base_speed.max(1) as f64;
        let level_div = self.level_modifier.max(1) as f64;

        // f(AP)
        let ap_modifier = attack_power_modifier(self.level, self.is_tank);
        let f_ap = ((ap_modifier * (self.attack_power as f64 - level_main) / level_main).floor()
            + 100.0)
            .max(1.0) as u64;
        // f(DET)
        let f_det = ((140.0 * (self.determination as f64 - level_main) / level_div).floor()
            + 1000.0)
            .max(1.0) as u64;
        // f(TNC), only for tanks
        let f_tnc = if self.is_tank {
            ((112.0 * (self.tenacity as f64 - level_sub) / level_div).floor() + 1000.0).max(1.0)
                as u64
        } else {
            1000
        };

        let d1 = potency as u64 * f_ap * f_det / 100 / 1000;
        ((d1 * f_tnc / 1000) as f64 * weapon_factor / 100.0).floor() as u64
    }

    /// Applies `damage_percent`, critical hits and then the random variation.
    /// Returns the damage and whether it was a critical hit.
    fn finish_damage(&self, damage: u64) -> (u16, bool) {
        let damage = if self.damage_percent > 0 {
            damage * self.damage_percent as u64 / 100
        } else {
            damage
        };

        let critical = fastrand::u32(0..1000) < self.critical_hit_rate();
        let damage = if critical {
            damage * self.critical_hit_multiplier() / 1000
        } else {
            damage
        };

        (Self::apply_variance(damage), critical)
    }

    /// How much critical hit is above the base value, scaled like retail.
    fn critical_hit_bonus(&self) -> i64 {
        let level_sub = self.base_speed.max(1) as i64;
        let level_div = self.level_modifier.max(1) as i64;
        (200 * (self.critical_hit as i64 - level_sub) / level_div).max(0)
    }

    /// Chance of a critical hit, in thousandths (50 = 5% at the base value).
    fn critical_hit_rate(&self) -> u32 {
        (self.critical_hit_bonus() + 50) as u32
    }

    /// Critical hit damage multiplier, in thousandths (1400 = x1.4 at the base value).
    fn critical_hit_multiplier(&self) -> u64 {
        (self.critical_hit_bonus() + 1400) as u64
    }

    /// Random damage variation of ±5%, like retail.
    fn apply_variance(damage: u64) -> u16 {
        let variance = fastrand::u64(95..=105);
        (damage * variance / 100).min(u16::MAX as u64) as u16
    }

    /// Reduces physical damage taken by this actor's defense.
    pub fn mitigate_physical_damage(&self, amount: u16) -> u16 {
        let level_div = self.level_modifier.max(1) as u64;
        let reduction = (15 * self.defense as u64 / level_div).min(100);
        (amount as u64 * (100 - reduction) / 100) as u16
    }

    /// Calculates amount of magic damage to apply based on potency.
    fn calc_magical_damage(&self, potency: u32) -> u16 {
        let normalized_potency = potency as f32 / 100.0;
        (normalized_potency * self.attack_magic_potency as f32).floor() as u16
    }

    /// Calculates amount of healing to apply based on potency.
    fn calc_heal_amount(&self, potency: u32) -> u16 {
        let normalized_potency = potency as f32 / 100.0;
        (normalized_potency * self.healing_magic_potency as f32).floor() as u16
    }

    /// Iterates over the given equipped items and calculates defense, along with any stat bonuses.
    pub fn calculate_stat_across_all_items(
        &mut self,
        equipped: &EquippedStorage,
        item_level_attributes: Option<&[u16]>,
    ) {
        for i in 0..equipped.max_slots() {
            let slot = equipped.get_slot(i as u16);
            if slot.quantity > 0 {
                // The main hand is the weapon
                if i == 0 {
                    self.weapon_damage = slot.damage_phys as u32;
                    self.weapon_delay_ms = slot.delay_ms as u32;
                }
                self.defense += slot.defense as u32;
                self.magic_defense += slot.magic_defense as u32;

                for (i, param_id) in slot.base_param_ids.iter().enumerate() {
                    if *param_id != 0 {
                        // Make sure to cap attributes when ilvl syncing:
                        let value = if let Some(item_level_attributes) = item_level_attributes {
                            let attribute_cap = item_level_attributes[i];
                            (slot.base_param_values[i].min(attribute_cap as i16)) as i32
                        } else {
                            slot.base_param_values[i] as i32
                        };
                        *self.get_mut(*param_id) =
                            self.get_mut(*param_id).saturating_add_signed(value);
                    }
                }
            }
        }
    }

    /// Takes into account the haste and skill/speed stat based on `Client::Game::ActionManager::GetAdjustedCastTime`.
    /// `cast_time` should be in milliseconds!
    /// Returns a cast time in milliseconds.
    pub fn get_adjusted_cast_time(&self, action_category: ActionCategory, cast_time: u32) -> i32 {
        // It only applies to these kinds of actions...
        if action_category != ActionCategory::Invalid
            && action_category != ActionCategory::AutoAttack
            && action_category != ActionCategory::Spell
            && action_category != ActionCategory::Weaponskill
        {
            return cast_time as i32;
        }

        let stat_speed_value = match action_category {
            ActionCategory::Weaponskill => self.skill_speed as i32,
            ActionCategory::Spell => self.spell_speed as i32,
            _ => self.base_speed,
        };

        let ivar12 = ((self.base_speed - stat_speed_value) * 0x82) / (self.level_modifier) + 1000;
        let mut new_val = 0;
        if -1 < ivar12 {
            new_val = ivar12;
        }

        (self.haste as i32 * ((new_val * cast_time as i32) / 1000)) / 100
    }
}

impl UserData for BaseParameters {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("calc_physical_damage", |_, this, potency: u32| {
            Ok(this.calc_physical_damage(potency))
        });
        methods.add_method("calc_auto_attack_damage", |_, this, potency: u32| {
            Ok(this.calc_auto_attack_damage(potency))
        });
        methods.add_method("calc_magical_damage", |_, this, potency: u32| {
            Ok(this.calc_magical_damage(potency))
        });
        methods.add_method("calc_heal_amount", |_, this, potency: u32| {
            Ok(this.calc_heal_amount(potency))
        });
    }
}

impl ZoneConnection {
    pub async fn update_class_info(&mut self) {
        let ipc;
        {
            let game_data = self.game_data.lock();

            ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::UpdateClassInfo(UpdateClassInfo {
                classjob_id: self.player_data.classjob.current_class as u8,
                class_level: self.current_level(&game_data),
                current_level: self.current_level(&game_data),
                synced_level: self.synced_level.unwrap_or_default() as u16,
                current_exp: self.current_exp(&game_data),
                ..Default::default()
            }));
        }
        self.send_ipc_self(ipc).await;

        // Update rested EXP so the bar doesn't reset.
        self.actor_control_self(ActorControlCategory::UpdateRestedExp {
            exp: self.player_data.classjob.rested_exp as u32,
        })
        .await;

        // Send this too, otherwise actions dependent on the gauge won't function
        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::ActorGauge {
            classjob_id: self.player_data.classjob.current_class as u8,
            data: [0; 15],
        });
        self.send_ipc_self(ipc).await;
    }

    pub async fn finish_changing_class(&mut self) {
        // Play the VFX!
        self.broadcast_actor_control(ActorControlCategory::ClassJobChangeVFX {
            classjob_id: self.player_data.classjob.current_class as u32,
        })
        .await;

        let ipc;
        {
            let game_data = self.game_data.lock();

            ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::PlayerClassInfo {
                classjob_id: self.player_data.classjob.current_class as u8,
                class_level: self.current_level(&game_data),
                current_level: self.current_level(&game_data),
            });
        }
        self.send_ipc_self(ipc).await;

        // Commit back our classjob data after changing. Done here so it gets picked up by any paths that change classjob.
        {
            let mut db = self.database.lock();
            db.commit_classjob_and_inventory(&self.player_data);
        }
    }

    /// Scaled parameters based on level and item level sync.
    pub fn base_parameters(&self) -> BaseParameters {
        let mut game_data = self.game_data.lock();

        let modifiers = game_data
            .get_class_job_modifiers(self.player_data.classjob.current_class as u32)
            .expect("Failed to read param grow");

        let tribe_row = game_data
            .get_tribe(self.player_data.customize.chara_make.customize.tribe as u8)
            .expect("Failed to read tribe");

        let level = self
            .synced_level
            .map(|x| x as u16)
            .unwrap_or(self.current_level(&game_data));

        let item_level_sync;
        {
            let param_grow = game_data
                .get_param_grow(level as u32)
                .expect("Failed to read param grow");

            if self.synced_level.is_some() {
                item_level_sync = Some(param_grow.ItemLevelSync);
            } else {
                item_level_sync = None;
            }
        }

        let item_level_attributes =
            game_data.get_item_level_attributes(item_level_sync.unwrap_or_default());

        let param_grow = game_data
            .get_param_grow(level as u32)
            .expect("Failed to read param grow");

        let primary_stat = game_data
            .get_job_primary_stat(self.player_data.classjob.current_class as u16)
            .unwrap_or(1);

        let mut base_parameters = BaseParameters::default();
        base_parameters.perform_calculations(
            primary_stat,
            &tribe_row,
            &param_grow,
            &modifiers,
            level as u32,
        );
        base_parameters.is_tank =
            game_data.is_tank_class_job(self.player_data.classjob.current_class as u32);
        base_parameters.calculate_stat_across_all_items(
            &self.player_data.inventory.equipped,
            if item_level_sync.is_some() {
                Some(&item_level_attributes)
            } else {
                None
            },
        );
        base_parameters.calculate_potencies(&param_grow, Some(&modifiers));

        base_parameters
    }

    /// Same as `base_parameters` but doesn't take into account level or item level sync.
    pub fn unscaled_base_parameters(&mut self) -> BaseParameters {
        let mut game_data = self.game_data.lock();

        let modifiers = game_data
            .get_class_job_modifiers(self.player_data.classjob.current_class as u32)
            .expect("Failed to read param grow");

        let tribe_row = game_data
            .get_tribe(self.player_data.customize.chara_make.customize.tribe as u8)
            .expect("Failed to read tribe");

        let level = self.current_level(&game_data);

        let param_grow = game_data
            .get_param_grow(level as u32)
            .expect("Failed to read param grow");

        let primary_stat = game_data
            .get_job_primary_stat(self.player_data.classjob.current_class as u16)
            .unwrap_or(1);

        let mut base_parameters = BaseParameters::default();
        base_parameters.perform_calculations(
            primary_stat,
            &tribe_row,
            &param_grow,
            &modifiers,
            level as u32,
        );
        base_parameters.is_tank =
            game_data.is_tank_class_job(self.player_data.classjob.current_class as u32);
        base_parameters.calculate_stat_across_all_items(&self.player_data.inventory.equipped, None);
        base_parameters.calculate_potencies(&param_grow, Some(&modifiers));

        base_parameters
    }

    pub async fn send_stats(&mut self) {
        let base_parameters = self.base_parameters();
        let unscaled_base_parameters = self.unscaled_base_parameters();

        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::PlayerStats(PlayerStats {
            strength: base_parameters.strength,
            dexterity: base_parameters.dexterity,
            vitality: base_parameters.vitality,
            intelligence: base_parameters.intelligence,
            mind: base_parameters.mind,
            piety: base_parameters.piety,
            hp: base_parameters.hp,
            mp: base_parameters.mp,
            tp: base_parameters.tp,
            gp: base_parameters.gp,
            cp: base_parameters.cp,
            delay: base_parameters.delay,
            tenacity: base_parameters.tenacity,
            attack_power: base_parameters.attack_power,
            defense: base_parameters.defense,
            direct_hit_rate: base_parameters.direct_hit_rate,
            evasion: base_parameters.evasion,
            magic_defense: base_parameters.magic_defense,
            critical_hit: base_parameters.critical_hit,
            attack_magic_potency: base_parameters.attack_magic_potency,
            healing_magic_potency: base_parameters.healing_magic_potency,
            elemental_bonus: base_parameters.elemental_bonus,
            determination: base_parameters.determination,
            skill_speed: base_parameters.skill_speed,
            spell_speed: base_parameters.spell_speed,
            haste: base_parameters.haste,
            craftmanship: base_parameters.craftmanship,
            control: base_parameters.control,
            gathering: base_parameters.gathering,
            perception: base_parameters.perception,
            base_strength: unscaled_base_parameters.strength,
            base_dexterity: unscaled_base_parameters.dexterity,
            base_vitality: unscaled_base_parameters.vitality,
            base_intelligence: unscaled_base_parameters.intelligence,
            base_mind: unscaled_base_parameters.mind,
            base_piety: unscaled_base_parameters.piety,
        }));
        self.send_ipc_self(ipc).await;

        self.update_server_stats().await;
    }

    /// Inform the server of new updated level/HP/MP stats.
    async fn update_server_stats(&mut self) {
        let current_level;
        {
            let game_data = self.game_data.lock();
            if let Some(synced_level) = self.synced_level {
                current_level = synced_level;
            } else {
                current_level = self.current_level(&game_data) as u8;
            }
        }

        let base_parameters = self.base_parameters();

        self.handle
            .send(ToServer::SetNewStatValues(
                self.player_data.character.actor_id,
                current_level,
                self.player_data.classjob.current_class as u8,
                base_parameters,
            ))
            .await;
        self.handle
            .send(ToServer::SetHomepoint(
                self.player_data.character.actor_id,
                self.player_data.aetheryte.homepoint,
            ))
            .await;
    }

    pub fn current_level(&self, game_data: &GameData) -> u16 {
        let index = game_data
            .get_exp_array_index(self.player_data.classjob.current_class as u16)
            .expect("Failed to find EXP array index?!");
        self.player_data.classjob.levels.0[index as usize]
    }

    pub fn set_current_level(&mut self, level: u16) {
        self.set_level_for(self.player_data.classjob.current_class as u8, level);
    }

    pub fn set_level_for(&mut self, classjob_id: u8, level: u16) {
        let game_data = self.game_data.lock();

        let index = game_data
            .get_exp_array_index(classjob_id as u16)
            .expect("Failed to find EXP array index?!");
        self.player_data.classjob.levels.0[index as usize] = level;
    }

    pub fn current_exp(&self, game_data: &GameData) -> i32 {
        let index = game_data
            .get_exp_array_index(self.player_data.classjob.current_class as u16)
            .expect("Failed to find EXP array index?!");
        self.player_data.classjob.exp.0[index as usize]
    }

    pub async fn update_hp_mp(&mut self, actor_id: ObjectId, hp: u32, mp: u16) {
        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::UpdateHpMpTp { hp, mp, unk: 0 });

        self.send_ipc_from(actor_id, ipc).await;
    }

    /// Gives the EXP for defeating an enemy of `enemy_level`.
    pub async fn gain_enemy_exp(&mut self, enemy_actor_id: ObjectId, enemy_level: u8) {
        let (exp, player_level) = {
            let mut game_data = self.game_data.lock();
            let player_level = self.current_level(&game_data);
            (
                enemy_exp(&mut game_data, enemy_level as u32, player_level as u32),
                player_level as u32,
            )
        };
        if exp <= 0 {
            return;
        }

        // Kill chains: like retail, only enemies at or above your level count
        let chain_bonus = if enemy_level as u32 >= player_level {
            let now = std::time::Instant::now();
            let chain = match self.exp_chain {
                Some((last_kill, chain)) if now < last_kill + exp_chain_window(chain) => {
                    (chain + 1).min(EXP_CHAIN_MAX)
                }
                _ => 0,
            };
            self.exp_chain = Some((now, chain));
            tracing::info!(
                "Kill chain {chain}: enemy level {enemy_level}, player level {player_level}"
            );
            self.actor_control_self(ActorControlCategory::ExpChain {
                chain,
                window: exp_chain_window(chain).as_millis() as u32 / 10,
            })
            .await;
            exp_chain_bonus(chain)
        } else {
            tracing::info!(
                "No kill chain: enemy level {enemy_level} is below player level {player_level}"
            );
            0
        };

        // The rested EXP bonus only applies to EXP from enemies (and gathering/crafting), not quests
        self.add_exp_from(exp, enemy_actor_id, true, chain_bonus)
            .await;
    }

    /// Adds EXP to the current classjob, handles level-up and so on. No rested bonus, like quest rewards.
    pub async fn add_exp(&mut self, exp: i32) {
        self.add_exp_from(exp, ObjectId::default(), false, 0).await;
    }

    /// Like `add_exp`, telling the client which actor (an enemy) it came from,
    /// whether the rested EXP bonus applies, and any other bonus (kill chains) in percent.
    pub async fn add_exp_from(
        &mut self,
        exp: i32,
        source_actor_id: ObjectId,
        use_rested: bool,
        extra_bonus_percent: i32,
    ) {
        let (bonus_percent, exp) = if use_rested {
            self.use_exp_bonus(exp, extra_bonus_percent)
        } else {
            (
                extra_bonus_percent,
                exp_with_bonus(exp, extra_bonus_percent),
            )
        };

        self.actor_control_self(ActorControlCategory::EXPFloatingMessage {
            classjob_id: self.player_data.classjob.current_class as u32,
            amount: exp as u32,
            bonus_percent: bonus_percent as u32,
            source_actor_id: source_actor_id.0,
        })
        .await;

        self.send_rested_exp().await; // If the EXP bonus was used, we need to update in case.

        let index;
        let mut level_up = 0;
        {
            let mut game_data = self.game_data.lock();

            index = game_data
                .get_exp_array_index(self.player_data.classjob.current_class as u16)
                .expect("Failed to find EXP array index?!");

            self.player_data.classjob.exp.0[index as usize] += exp;

            // Keep going until we have leftover EXP
            loop {
                let curr_exp = self.player_data.classjob.exp.0[index as usize];
                let max_exp = game_data
                    .get_max_exp(self.player_data.classjob.levels.0[index as usize] as u32);
                let difference = curr_exp - max_exp;
                if difference >= 0 {
                    level_up += 1;
                    self.player_data.classjob.exp.0[index as usize] = difference;
                } else {
                    break;
                }
            }
        }

        if level_up > 0 {
            let curr_level = self.player_data.classjob.levels.0[index as usize];
            let new_level = curr_level + level_up;
            self.set_current_level(new_level);

            self.actor_control_self(ActorControlCategory::LevelUpMessage {
                classjob_id: self.player_data.classjob.current_class as u32,
                level: new_level as u32,
                unk2: 0,
                unk3: 0,
            })
            .await;
        }

        // Like retail, the classjob's new EXP total
        let total_exp = {
            let game_data = self.game_data.lock();
            self.current_exp(&game_data)
        };
        self.actor_control_self(ActorControlCategory::SetEXP {
            classjob_id: self.player_data.classjob.current_class as u32,
            amount: total_exp as u32,
            rested_exp: 0,
        })
        .await;

        self.send_stats().await;
        self.update_class_info().await;
    }

    /// The number of seconds to add to the rested EXP bonus.
    pub async fn add_rested_exp_seconds(&mut self, seconds: i32) {
        self.player_data.classjob.rested_exp += seconds;
        self.player_data.classjob.rested_exp = self
            .player_data
            .classjob
            .rested_exp
            .clamp(0, MAXIMUM_RESTED_EXP);

        self.send_rested_exp().await;
    }

    /// Sends the rested EXP bonus to the client.
    pub async fn send_rested_exp(&mut self) {
        self.actor_control_self(ActorControlCategory::UpdateRestedExp {
            exp: self.player_data.classjob.rested_exp as u32,
        })
        .await;
    }

    /// "Use" an EXP bonus for the specified amount. Returns the bonus percentage and new amount of EXP earned.
    /// Remember to update rested EXP when calling this function!
    pub fn use_exp_bonus(&mut self, exp: i32, extra_bonus_percent: i32) -> (i32, i32) {
        let mut bonus_percent = extra_bonus_percent;

        // TODO: Please write a unit test for this
        if self.player_data.classjob.rested_exp > 0 {
            // Here is where the fun calculations come in for rested EXP.
            // We need to basically convert EXP to "seconds" - which is what rested EXP is counted in.

            let mut game_data = self.game_data.lock();
            let current_level = self.current_level(&game_data);

            // This is the size of the bar in EXP.
            let max_exp = game_data.get_max_exp(current_level as u32);
            assert!(max_exp > 0);

            // This is the size of the bar in seconds.
            let max_seconds = 201600;

            // Get a relative amount of the bar.
            let new_exp_relative = exp as f32 / max_exp as f32;

            // Get the amount of seconds to remove from the rested EXP bonus.
            let seconds_to_remove = new_exp_relative * max_seconds as f32;
            self.player_data.classjob.rested_exp -= seconds_to_remove.round() as i32;

            // Add that sweet EXP bonus.
            bonus_percent += 50;
        }

        // Add the EXP bonus on top of the earned EXP, rounding halves up like retail
        // (29 with +50% gives 44, and 51 gives 77)
        let exp = exp_with_bonus(exp, bonus_percent);

        (bonus_percent, exp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // RDM lv 52 as of 7.56h1
    #[test]
    fn test_jolt_cast_time() {
        let stat = BaseParameters {
            level_modifier: 392,
            base_speed: 344,
            spell_speed: 385,
            haste: 100,
            ..Default::default()
        };

        // 1.97 seconds
        assert_eq!(
            stat.get_adjusted_cast_time(ActionCategory::Spell, 2000),
            1974
        );
    }

    // THM lv 31 as of 7.56h1
    #[test]
    fn test_blizzard_cast_time() {
        let stat = BaseParameters {
            level_modifier: 181,
            base_speed: 181,
            spell_speed: 181,
            haste: 100,
            ..Default::default()
        };

        // 1.97 seconds
        assert_eq!(
            stat.get_adjusted_cast_time(ActionCategory::Spell, 2000),
            2000
        );
    }
}

#[cfg(test)]
mod damage_tests {
    use super::*;

    /// A level 3 or 4 Marauder with a Weathered War Axe, like in the retail capture.
    fn marauder(level: u32, strength: u32, level_sub: i32) -> BaseParameters {
        BaseParameters {
            level,
            level_main: level_main_stat(level),
            base_speed: level_sub,
            level_modifier: level_sub,
            attack_power: strength,
            determination: level_main_stat(level),
            tenacity: level_sub as u32,
            primary_stat_modifier: 105,
            weapon_damage: 8,
            weapon_delay_ms: 3200,
            is_tank: true,
            ..Default::default()
        }
    }

    #[test]
    fn level_main_matches_known_values() {
        assert_eq!(level_main_stat(1), 20);
        assert_eq!(level_main_stat(2), 21);
        assert_eq!(level_main_stat(3), 22);
        assert_eq!(level_main_stat(4), 24);
        assert_eq!(level_main_stat(5), 26);
        assert_eq!(level_main_stat(10), 35);
        assert_eq!(level_main_stat(50), 202);
        assert_eq!(level_main_stat(90), 390);
        assert_eq!(level_main_stat(100), 440);
    }

    #[test]
    fn damage_matches_retail_capture() {
        for parameters in [marauder(3, 29, 60), marauder(4, 31, 62)] {
            let weapon = parameters.weapon_damage_factor() as f64;
            // Heavy Swing (150): 15-17 in retail, so 16 before the ±5%
            assert_eq!(parameters.physical_damage_before_variance(150, weapon), 16);
            // Maim after Heavy Swing (250): 28-29 in retail
            let maim = parameters.physical_damage_before_variance(250, weapon);
            assert!((26..=29).contains(&maim), "{maim}");
            // Auto-attack (90): 9-11 in retail
            let auto = parameters.physical_damage_before_variance(90, weapon * 3200.0 / 3000.0);
            assert_eq!(auto, 10);
        }
    }

    #[test]
    fn defense_reduces_damage_taken() {
        // Level 4 Marauder with 38 defense takes 9% less damage
        let parameters = BaseParameters {
            defense: 38,
            level_modifier: 62,
            ..Default::default()
        };
        assert_eq!(parameters.mitigate_physical_damage(100), 91);
    }

    #[test]
    fn variance_stays_within_five_percent() {
        for _ in 0..100 {
            let damage = BaseParameters::apply_variance(100);
            assert!((95..=105).contains(&damage));
        }
    }

    /// An enemy as set up in `Instance::insert_npc`, attacking a level 3 Marauder with 38 defense.
    fn enemy_auto_attack(level: u32) -> u64 {
        let enemy = BaseParameters {
            level,
            level_main: level_main_stat(level),
            base_speed: 60,
            level_modifier: 60,
            attack_power: level_main_stat(level),
            determination: level_main_stat(level),
            primary_stat_modifier: 100,
            weapon_damage: level.saturating_sub(1) * 3 / 2,
            ..Default::default()
        };
        let marauder = BaseParameters {
            defense: 38,
            level_modifier: 60,
            ..Default::default()
        };
        let damage =
            enemy.physical_damage_before_variance(100, enemy.weapon_damage_factor() as f64);
        marauder.mitigate_physical_damage(damage as u16) as u64
    }

    #[test]
    fn enemy_damage_matches_retail_capture() {
        // Retail: about 1 at level 1 (Little Ladybug), 2-3 at level 2 and 5 at level 4
        assert_eq!(enemy_auto_attack(1), 1);
        assert!((2..=3).contains(&enemy_auto_attack(2)));
        assert!((4..=6).contains(&enemy_auto_attack(4)));
    }

    #[test]
    fn player_damage_at_level_5_matches_retail_capture() {
        // Level 5 Marauder: 33 strength, Weathered War Axe
        let parameters = marauder(5, 33, 65);
        let weapon = parameters.weapon_damage_factor() as f64;
        // Heavy Swing: 16-17 in retail
        assert_eq!(parameters.physical_damage_before_variance(150, weapon), 16);
        // Maim combo: 26-29 in retail
        assert_eq!(parameters.physical_damage_before_variance(250, weapon), 27);
    }

    #[test]
    fn exp_bonuses_round_like_retail() {
        // Rested EXP (+50%)
        assert_eq!(exp_with_bonus(29, 50), 44);
        assert_eq!(exp_with_bonus(51, 50), 77);
        assert_eq!(exp_with_bonus(119, 50), 179);
        // Kill chains
        assert_eq!(exp_with_bonus(95, 20), 114);
        assert_eq!(exp_with_bonus(94, 25), 118);
        assert_eq!(exp_with_bonus(110, 30), 143);
        assert_eq!(exp_with_bonus(110, 40), 154);
    }

    #[test]
    fn exp_chain_like_retail() {
        let windows: Vec<u64> = (0..5).map(|c| exp_chain_window(c).as_secs()).collect();
        assert_eq!(windows, vec![100, 80, 60, 40, 20]);
        let bonuses: Vec<i32> = (0..6).map(exp_chain_bonus).collect();
        assert_eq!(bonuses, vec![0, 20, 25, 30, 40, 40]);
    }

    #[test]
    fn critical_hits_at_base_stats() {
        // 5% chance and x1.4 damage at the base critical hit value, like retail
        let parameters = marauder(4, 31, 62);
        let parameters = BaseParameters {
            critical_hit: 62,
            ..parameters
        };
        assert_eq!(parameters.critical_hit_rate(), 50);
        assert_eq!(parameters.critical_hit_multiplier(), 1400);

        let criticals = (0..2000)
            .filter(|_| parameters.finish_damage(100).1)
            .count();
        assert!((40..=170).contains(&criticals), "{criticals}");
    }
}

/// `exp` plus `bonus_percent`, rounding halves up like retail.
pub fn exp_with_bonus(exp: i32, bonus_percent: i32) -> i32 {
    exp + (exp * bonus_percent + 50) / 100
}

/// The highest kill chain seen in retail (+40%).
const EXP_CHAIN_MAX: u32 = 4;

/// How long the next kill has to keep a chain going. Retail sends it in hundredths of a second:
/// 100 seconds after the first kill, then 20 seconds less for each chain (kills 53, 11, 27, 21 seconds
/// apart kept it going, and 22 seconds after chain 4 it reset).
fn exp_chain_window(chain: u32) -> std::time::Duration {
    std::time::Duration::from_secs(100 - 20 * chain.min(EXP_CHAIN_MAX) as u64)
}

/// The EXP bonus of each kill chain, in percent, from a retail capture.
fn exp_chain_bonus(chain: u32) -> i32 {
    match chain {
        0 => 0,
        1 => 20,
        2 => 25,
        3 => 30,
        _ => 40,
    }
}

/// EXP for defeating an enemy of `enemy_level` at `player_level`, before any bonus.
///
/// From retail captures (player levels 3 to 9, enemies 1 to 15), give or take 1:
/// - the base is 45 + 5 × the enemy's level (level 1: 50, 4: 65, 10: 95, 13: 110, 15: 120),
///   and enemies above your level don't give more than that.
/// - enemies more than 2 levels below you give less: 80% at 3 levels below, 68% at 4, 59% at 5
///   and 48% at 6. 7 to 9 levels below continue that line, and 10 or more give nothing.
///
/// TODO: above enemy level 15 there's no data yet, so it continues from the level 15 value, scaled
/// with the EXP needed for each level.
pub fn enemy_exp(game_data: &mut GameData, enemy_level: u32, player_level: u32) -> i32 {
    // Highest enemy level with retail data
    const KNOWN_LEVEL: u32 = 15;
    // The EXP table ends at the level cap
    const MAX_ENEMY_EXP_LEVEL: u32 = 100;

    let enemy_level = enemy_level.clamp(1, MAX_ENEMY_EXP_LEVEL);

    // Percent of the base EXP, by how many levels the enemy is below you
    let levels_below = player_level.saturating_sub(enemy_level);
    let percent: i64 = match levels_below {
        0..=2 => 100,
        3 => 80,
        4 => 68,
        5 => 59,
        6 => 48,
        7 => 37,
        8 => 26,
        9 => 15,
        _ => return 0,
    };

    let base_exp = |level: u32| (45 + 5 * level) as i64;
    let base = if enemy_level <= KNOWN_LEVEL {
        base_exp(enemy_level)
    } else {
        let reference = game_data.get_max_exp(KNOWN_LEVEL) as i64;
        let needed = game_data.get_max_exp(enemy_level) as i64;
        if reference <= 0 {
            base_exp(KNOWN_LEVEL)
        } else {
            needed * base_exp(KNOWN_LEVEL) / reference
        }
    };

    (base * percent / 100) as i32
}
