use std::{collections::HashMap, sync::Arc};

use glam::{Affine3A, EulerRot, Vec3A};
use parking_lot::Mutex;
use physis::{
    layer::{
        ExitRangeInstanceObject, InstanceObject, LayerEntryData, PopRangeInstanceObject,
        ServerPathInstanceObject, TriggerBoxShape, WardDivision,
    },
    lgb::Lgb,
    lvb::Lvb,
};

use crate::{
    FromServer, GameData, InstanceQuery, StatusEffects, TerritoryNameKind, ToServer, WarpInfo,
    common::{TerritoryTypeLocation, WarpTarget},
    lua::{KawariLua, LuaZone},
    server::{
        NetworkedActor, WorldDatabase, WorldServer,
        actor::{create_npc_common_spawn, set_character_mode},
        fate::inform_fate_spawn,
        instance::{Instance, remove_actor_from_instance},
        network::{DestinationNetwork, NetworkState},
        task::QueuedTaskData,
    },
    zone_connection::{BaseParameters, TeleportQuery},
};
use kawari::{
    common::{
        CharacterMode, DUEL_RANGE, DistanceRange, DropIn, DropInLayer, DropInObjectData,
        ENTRANCE_CIRCLE_IDS, EOBJ_EXIT, EOBJ_HOUSING_ENTRANCE, EOBJ_SHORTCUT,
        EOBJ_SHORTCUT_EXPLORER_MODE, EstateType, EventState, GimmickRectTriggerType, HandlerType,
        ObjectId, PlotState, Position, TerritoryIntendedUse, WARP_DELAY, cylinder_test,
        euler_to_direction, internal_apartment_lobby_zone_id, internal_apartment_zone_id,
        internal_fc_chamber_zone_id, internal_housing_row,
    },
    config::get_config,
    ipc::zone::{
        ActorControlCategory, ActorSetPos, CharacterDataFlag, CommonSpawn, Conditions, DisplayFlag,
        ObjectKind, PrepareZoning, ServerZoneIpcData, ServerZoneIpcSegment, SpawnNpc, SpawnObject,
        SpawnTreasure, WeatherChange,
    },
};

#[derive(Debug, Clone)]
pub enum MapGimmick {
    /// Seen for final boss triggers in Sastasha
    Generic,
    /// Jump pads like the ones in Gold Saucer.
    Jump {
        /// The position to land on.
        to_position: Vec3A,
        /// The GimmickJump type.
        gimmick_jump_type: u32,
        /// The animation ID to play for the EObj.
        sgb_animation_id: u32,
        /// The EObj's instance ID to play the animation for.
        eobj_instance_id: u32,
    },
    /// Unsure of what to call these, but these are "exit lines" like as seen in the overworld but go to another poprange in the same zone.
    /// Used heavily in instanced content.
    FakeExit { exit_pop_range_id: u32 },
}

/// Simpler form of a MapRange object designed for collision detection.
#[derive(Debug, Default, Clone)]
pub struct MapRange {
    /// Trigger box shape.
    pub trigger_box_shape: TriggerBoxShape,
    /// Position of this range in the world.
    pub position: Vec3A,
    /// Relative scale of this range.
    pub scale: Vec3A,
    /// Whether this map range represents a sanctuary.
    pub sanctuary: bool,
    /// Whether this map range represents a PvP duel area.
    pub duel: bool,
    /// Whether this map range represents a gimmick, like a jumping pad.
    pub gimmick: Option<MapGimmick>,
    /// Game Object ID. Also known as the layout ID. The client sends this when discovering new areas.
    pub instance_id: u32,
    /// The MapRange's discovery index. Unclear if this is the same as DiscoveryIndex on the Map sheet.
    pub discovery_id: Option<u8>,
    /// Whether this map range represents an instance exit.
    pub entrance: bool,
    /// What FATE this MapRange is associated with, if any.
    pub fate: Option<u32>,
    /// Whether this belongs to the housing subdivision.
    pub housing_subdivision: bool,
}

impl MapRange {
    pub fn contains(&self, position: Vec3A) -> bool {
        match self.trigger_box_shape {
            TriggerBoxShape::Box => {
                // TODO: support oriented boxes (this is used by sanctuary boundaries, for some reason)
                let min_x = self.position.x - (self.scale[0]);
                let max_x = self.position.x + (self.scale[0]);

                let min_y = self.position.y - (self.scale[1]);
                let max_y = self.position.y + (self.scale[1]);

                let min_z = self.position.z - (self.scale[2]);
                let max_z = self.position.z + (self.scale[2]);

                position.x >= min_x
                    && position.x <= max_x
                    && position.y >= min_y
                    && position.y <= max_y
                    && position.z >= min_z
                    && position.z <= max_z
            }
            TriggerBoxShape::Cylinder => {
                // TODO: support arbitrarily-rotated cylinders
                let length = self.scale[1] * 2.0;
                let length_sq = f32::powi(length, 2);

                let pt1 = Vec3A::from_array([
                    self.position.x,
                    self.position.y - self.scale[1],
                    self.position.z,
                ]);
                let pt2 = Vec3A::from_array([
                    self.position.x,
                    self.position.y + self.scale[1],
                    self.position.z,
                ]);

                let radius = self.scale[0]; // TODO: support individual radii (if that's even a thing, assert please)
                let radius_sq = f32::powi(radius, 2);

                cylinder_test(pt1, pt2, length_sq, radius_sq, position) != -1.0
            }
            _ => false, // TODO: support other shapes
        }
    }
}

#[derive(Debug)]
struct HousingPlot {
    entrance_position: Vec3A,
}

/// Represents a loaded zone
#[derive(Debug, Default)]
pub struct Zone {
    pub id: u16,
    pub internal_name: String,
    pub region_name: String,
    pub place_name: String,
    pub intended_use: TerritoryIntendedUse,
    pub layer_groups: Vec<Lgb>,
    pub navimesh_path: String,
    cached_npc_base_ids: HashMap<ObjectId, u32>,
    pub map_ranges: Vec<MapRange>,
    dropin_layers: Vec<DropInLayer>,
    cached_objects: HashMap<u32, SpawnObject>,
    cached_npcs: HashMap<u32, SpawnNpc>,
    cached_treasure: HashMap<u32, SpawnTreasure>,
    layer_set: i32,
    cached_housing_plots: Vec<HousingPlot>,
    pub cached_pop_ranges: HashMap<u32, (Position, f32)>,
    pub cached_paths: HashMap<u32, ServerPathInstanceObject>,
}

impl Zone {
    pub fn load(game_data: &mut GameData, id: u16) -> Self {
        let mut zone = Self {
            id,
            ..Default::default()
        };

        let Some(row) = game_data.territory_type_sheet.row(id as u32) else {
            tracing::warn!("Invalid zone id {id}!");
            return zone;
        };

        if let Some(intended_use) = TerritoryIntendedUse::from_repr(row.TerritoryIntendedUse) {
            zone.intended_use = intended_use;
        } else {
            tracing::warn!(
                "Unknown TerritoryIntendedUse {} for zone id {id}. Please report this as a bug!",
                row.TerritoryIntendedUse
            );
        }

        if row.Bg.is_empty() {
            tracing::warn!("No BG path for zone id {id}. This is not a bug in Kawari.");
            return zone;
        }

        let path = format!("bg/{}.lvb", row.Bg);
        if let Ok(lvb) = game_data.resource.parsed::<Lvb>(&path) {
            let mut load_lgb = |path: &str| -> Option<Lgb> {
                let lgb = game_data.resource.parsed::<Lgb>(path);
                if let Err(e) = &lgb {
                    tracing::warn!("Failed to parse {path}: {e}. Please report this as a bug!")
                }

                lgb.ok()
            };

            for section in &lvb.sections {
                for path in &section.lgb_paths {
                    if let Some(lgb) = load_lgb(path) {
                        zone.layer_groups.push(lgb);
                    }
                }

                for layer_set in &section.layer_sets.layer_sets {
                    if layer_set.territory_type_id == id {
                        zone.layer_set = layer_set.id;
                        zone.navimesh_path = layer_set
                            .nvm_path
                            .value
                            .replace("/server/data/", "")
                            .to_string();

                        break;
                    }
                }
            }

            let mut search_dirs: Vec<String> = get_config()
                .filesystem
                .additional_resource_paths
                .iter()
                .cloned()
                .map(|mut x| {
                    x.push_str("/dropins/");
                    x
                })
                .collect();
            search_dirs.push("resources/dropins/".to_string());

            'outer: for search_dir in search_dirs {
                let Ok(search_dir) = std::fs::read_dir(search_dir) else {
                    continue;
                };

                // Load drop-ins. A zone can have several (for example planmap and planlive), but only
                // from the first search directory that has any, so additional resource paths can override ours.
                let mut found_dropin = false;
                for entry in search_dir.flatten() {
                    if !entry.file_name().to_str().unwrap().ends_with(".json") {
                        continue;
                    }

                    if let Ok(contents) = std::fs::read_to_string(entry.path()) {
                        match serde_json::from_str::<DropIn>(&contents) {
                            Ok(mut dropin) => {
                                for section in &lvb.sections {
                                    if section.lgb_paths.contains(&dropin.appends) {
                                        tracing::info!("Loaded dropin from {:?}", entry.path());
                                        zone.dropin_layers.append(&mut dropin.layers);
                                        found_dropin = true;
                                        break;
                                    }
                                }
                            }
                            Err(err) => {
                                tracing::warn!("Failed to load drop-in {:?}: {err:?}", entry.path())
                            }
                        }
                    }
                }

                if found_dropin {
                    break 'outer;
                }
            }
        }

        // create NPC ID cache
        for layer_group in &zone.layer_groups {
            for chunk in &layer_group.chunks {
                for layer in &chunk.layers {
                    for object in &layer.objects {
                        let (scale, rotation, translation) =
                            Affine3A::from(object.transform).to_scale_rotation_translation();

                        match &object.data {
                            LayerEntryData::EventNPC(npc) => {
                                zone.cached_npc_base_ids.insert(
                                    ObjectId(object.instance_id),
                                    npc.parent_data.parent_data.base_id,
                                );
                            }
                            LayerEntryData::MapRange(map_range) => {
                                zone.map_ranges.push(MapRange {
                                    trigger_box_shape: map_range.parent_data.trigger_box_shape,
                                    position: translation.into(),
                                    scale: scale.into(),
                                    sanctuary: map_range.rest_bonus_enabled,
                                    instance_id: object.instance_id,
                                    discovery_id: if map_range.discovery_enabled {
                                        Some(map_range.discovery_id)
                                    } else {
                                        None
                                    },
                                    housing_subdivision: map_range.housing_enabled
                                        && map_range.housing_subdivision
                                            == WardDivision::SubDivision,
                                    ..Default::default()
                                });
                            }
                            LayerEntryData::EventRange(event_range) => {
                                zone.map_ranges.push(MapRange {
                                    trigger_box_shape: event_range.parent_data.trigger_box_shape,
                                    position: translation.into(),
                                    scale: scale.into(),
                                    duel: object.instance_id == DUEL_RANGE,
                                    instance_id: object.instance_id,
                                    fate: game_data.find_fate_by_event_range(object.instance_id),
                                    ..Default::default()
                                });
                            }
                            LayerEntryData::PopRange(_) => {
                                // Don't check layer set here because it fails pop ranges in Moonfire Faire?
                                zone.cached_pop_ranges.insert(
                                    object.instance_id,
                                    (
                                        Position(translation.into()),
                                        euler_to_direction(rotation.to_euler(EulerRot::XYZ)),
                                    ),
                                );
                            }
                            _ => {}
                        }
                    }

                    // Second pass for eobjs
                    for object in &layer.objects {
                        if !layer.header.has_layer_set(zone.layer_set as u32) {
                            continue;
                        }

                        if let LayerEntryData::EventObject(eobj) = &object.data {
                            let eobj_data = game_data.get_eobj_data(eobj.parent_data.base_id);

                            if eobj_data.handler_type() == HandlerType::GimmickRect {
                                // GimmickRects are used for stuff like the Golden Saucer jumping pads, and is handled server-side.
                                // Thus, we need to go through and mark these MapRanges to play said event.
                                if let Some(gimmick_rect_info) =
                                    game_data.get_gimmick_rect_info(eobj_data.event_id())
                                    && let Some(target_pop_range) =
                                        zone.find_pop_range(gimmick_rect_info.Params[1])
                                {
                                    let gimmick_jump_type = gimmick_rect_info.Params[0];
                                    let target_event_range = gimmick_rect_info.LayoutID;
                                    let sgb_animation_id = gimmick_rect_info.Params[2];

                                    // 8 seems to indicate a jumping pad
                                    if GimmickRectTriggerType::from_repr(
                                        gimmick_rect_info.TriggerIn,
                                    )
                                    .unwrap()
                                        == GimmickRectTriggerType::Jump
                                    {
                                        let (_, _, translation) =
                                            Affine3A::from(target_pop_range.0.transform)
                                                .to_scale_rotation_translation();

                                        let map_gimmick = MapGimmick::Jump {
                                            to_position: translation.into(),
                                            gimmick_jump_type,
                                            sgb_animation_id,
                                            eobj_instance_id: object.instance_id,
                                        };

                                        for map_range in &mut zone.map_ranges {
                                            if map_range.instance_id == target_event_range {
                                                map_range.gimmick = Some(map_gimmick);
                                                break;
                                            }
                                        }
                                    } else {
                                        tracing::warn!(
                                            "Unsupported Gimmick trigger for EventObj {}",
                                            gimmick_rect_info.TriggerIn
                                        );
                                    }
                                } else {
                                    tracing::warn!("Failed to lookup Gimmick {}?!", eobj_data);
                                }
                            }
                        } else if let LayerEntryData::EventRange(_) = &object.data
                            && let Some(gimmick_rect_info) =
                                game_data.lookup_gimmick_rect(object.instance_id)
                        {
                            let mut map_gimmick = None;
                            match GimmickRectTriggerType::from_repr(gimmick_rect_info.TriggerIn)
                                .unwrap()
                            {
                                GimmickRectTriggerType::Cutscene
                                | GimmickRectTriggerType::VVDRouteTrigger => {
                                    // FIXME: We should make this less "generic".
                                    map_gimmick = Some(MapGimmick::Generic {});
                                }
                                GimmickRectTriggerType::FakeExit => {
                                    // Seen for same-zone "exit ranges" like the one in the beginning of Sycrus Tower
                                    map_gimmick = Some(MapGimmick::FakeExit {
                                        exit_pop_range_id: gimmick_rect_info.Params[0],
                                    });
                                }
                                GimmickRectTriggerType::FaithTalk => {
                                    // TODO: not sure what the param for this one means. It obviously plugs into NpcYell somehow
                                }
                                _ => tracing::warn!(
                                    "Unknown GimmickRect type: {} for EventRange {}",
                                    gimmick_rect_info.TriggerIn,
                                    object.instance_id
                                ),
                            }

                            for map_range in &mut zone.map_ranges {
                                if map_range.instance_id == object.instance_id {
                                    map_range.gimmick = map_gimmick;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        // load names
        let fallback = "<Unable to load name!>";
        zone.internal_name = game_data
            .get_territory_name(id as u32, TerritoryNameKind::Internal)
            .unwrap_or(fallback.to_string());
        zone.region_name = game_data
            .get_territory_name(id as u32, TerritoryNameKind::Region)
            .unwrap_or(fallback.to_string());
        zone.place_name = game_data
            .get_territory_name(id as u32, TerritoryNameKind::Place)
            .unwrap_or(fallback.to_string());

        // create housing plot cache
        if zone.intended_use == TerritoryIntendedUse::HousingOutdoor
            && let Some(housing_row) = internal_housing_row(id)
            && let Some(land_sets) = game_data.get_land_sets(housing_row)
        {
            for land_set in land_sets {
                if let Some(map_range) = zone
                    .map_ranges
                    .iter()
                    .find(|x| x.instance_id == land_set.MapRange)
                {
                    zone.cached_housing_plots.push(HousingPlot {
                        entrance_position: map_range.position,
                    });
                } else {
                    tracing::warn!(
                        "Failed to find map range for {land_set:?}? The entrance won't spawn!"
                    );
                }
            }
        }

        // create path cache
        for layer in &zone.dropin_layers {
            for object in &layer.objects {
                if let DropInObjectData::ServerPath(server_path) = &object.data {
                    zone.cached_paths
                        .insert(object.layout_id, server_path.clone());
                }
            }
        }

        zone
    }

    /// Search for an exit box matching an id.
    pub fn find_exit_box(
        &self,
        instance_id: u32,
    ) -> Option<(&InstanceObject, &ExitRangeInstanceObject)> {
        for layer_group in &self.layer_groups {
            for layer in &layer_group.chunks[0].layers {
                if !layer.header.has_layer_set(self.layer_set as u32) {
                    continue;
                }

                for object in &layer.objects {
                    if let LayerEntryData::ExitRange(exit_range) = &object.data
                        && object.instance_id == instance_id
                    {
                        return Some((object, exit_range));
                    }
                }
            }
        }

        None
    }

    pub fn find_pop_range(
        &self,
        instance_id: u32,
    ) -> Option<(&InstanceObject, &PopRangeInstanceObject)> {
        for layer_group in &self.layer_groups {
            for layer in &layer_group.chunks[0].layers {
                if !layer.header.has_layer_set(self.layer_set as u32) {
                    continue;
                }

                for object in &layer.objects {
                    if let LayerEntryData::PopRange(pop_range) = &object.data
                        && object.instance_id == instance_id
                    {
                        return Some((object, pop_range));
                    }
                }
            }
        }

        None
    }

    pub fn to_lua_zone(&self, weather_id: u8, query: InstanceQuery) -> LuaZone {
        LuaZone {
            zone_id: self.id,
            weather_id,
            internal_name: self.internal_name.clone(),
            region_name: self.region_name.clone(),
            place_name: self.place_name.clone(),
            intended_use: self.intended_use,
            cached_npc_base_ids: self.cached_npc_base_ids.clone(),
            cached_pop_ranges: self.cached_pop_ranges.clone(),
            query,
            housing_subdivision_map_range: self
                .map_ranges
                .iter()
                .find(|x| x.housing_subdivision)
                .cloned(),
            ..Default::default()
        }
    }

    fn find_entrance_from_base_id(&self, base_id: u32) -> Option<&InstanceObject> {
        // First, we need to find the EventObject for the entrance:
        let mut bound_id = None;
        for layer_group in &self.layer_groups {
            for layer in &layer_group.chunks[0].layers {
                if !layer.header.has_layer_set(self.layer_set as u32) {
                    continue;
                }

                for object in &layer.objects {
                    if let LayerEntryData::EventObject(eobj) = &object.data
                        && eobj.parent_data.base_id == base_id
                    {
                        bound_id = Some(eobj.bound_instance_id);
                        break;
                    }
                }
            }
        }

        bound_id?;

        // Then find the linked instance object, which is usually a SGB.
        for layer_group in &self.layer_groups {
            for layer in &layer_group.chunks[0].layers {
                if !layer.header.has_layer_set(self.layer_set as u32) {
                    continue;
                }

                for object in &layer.objects {
                    if object.instance_id == bound_id.unwrap() {
                        return Some(object);
                    }
                }
            }
        }

        None
    }

    /// Tries to locate the entrance circle used in instanced content.
    pub fn find_entrance(&self) -> Option<&InstanceObject> {
        for base_id in ENTRANCE_CIRCLE_IDS {
            if let Some(object) = self.find_entrance_from_base_id(base_id) {
                return Some(object);
            }
        }

        None
    }

    /// Returns a random pop range in this zone.
    pub fn find_random_pop_range(&self) -> Option<&InstanceObject> {
        let object_id = fastrand::choice(&self.cached_pop_ranges)?.0;
        self.find_pop_range(*object_id).map(|x| x.0)
    }

    /// Returns a random pop range from a given layer.
    pub fn find_pop_range_by_layer(&self, name: &str) -> Option<u32> {
        for layer_group in &self.layer_groups {
            for layer in &layer_group.chunks[0].layers {
                if layer.header.name.value == name
                    && layer.header.has_layer_set(self.layer_set as u32)
                {
                    for object in &layer.objects {
                        // Return the first one for now
                        if let LayerEntryData::PopRange(_) = &object.data {
                            return Some(object.instance_id);
                        }
                    }
                }
            }
        }

        None
    }

    /// Returns a list of event objects to spawn by default. If `explorer_mode`, replaces the shortcut object.
    ///
    /// For example, the Gold Saucer arcade machines or shortcuts in dungeons.
    pub fn get_event_objects(
        &mut self,
        game_data: &mut GameData,
        explorer_mode: bool,
    ) -> Vec<(SpawnObject, String)> {
        let mut object_spawns = Vec::new();

        for layer_group in &self.layer_groups {
            for layer in &layer_group.chunks[0].layers {
                if !layer.header.has_layer_set(self.layer_set as u32) {
                    continue;
                }

                for object in &layer.objects {
                    let (scale, rotation, translation) =
                        Affine3A::from(object.transform).to_scale_rotation_translation();

                    if let LayerEntryData::EventObject(eobj) = &object.data {
                        let base_id = if eobj.parent_data.base_id == EOBJ_SHORTCUT && explorer_mode
                        {
                            EOBJ_SHORTCUT_EXPLORER_MODE
                        } else {
                            eobj.parent_data.base_id
                        };

                        // Hide shortcuts and exits, these are spawned later by the director.
                        let event_state = if (eobj.parent_data.base_id == EOBJ_SHORTCUT
                            && !explorer_mode)
                            || eobj.parent_data.base_id == EOBJ_EXIT
                        {
                            EventState::OFF | EventState::UNK2 | EventState::UNK3
                        } else if explorer_mode {
                            // HACK: disable all walls in Explorer Mode
                            EventState::OFF | EventState::UNK2 | EventState::UNK3
                        } else {
                            EventState::empty()
                        };

                        let (pop_type, targetable) =
                            game_data.get_eobj_extra_data(eobj.parent_data.base_id);

                        let spawn = SpawnObject {
                            kind: ObjectKind::EventObj,
                            base_id,
                            not_targetable: !targetable,
                            event_state,
                            entity_id: ObjectId(fastrand::u32(..)),
                            layout_id: object.instance_id,
                            bind_layout_id: eobj.bound_instance_id,
                            radius: scale[0],
                            rotation: euler_to_direction(rotation.to_euler(EulerRot::XYZ)),
                            position: Position(translation.into()),
                            ..Default::default()
                        };
                        self.cached_objects.insert(eobj.parent_data.base_id, spawn);
                        if pop_type == 1 {
                            object_spawns.push((spawn, layer.header.name.value.clone()));
                        }
                    }

                    if let LayerEntryData::Treasure(treasure) = &object.data
                        && !explorer_mode
                    {
                        self.cached_treasure.insert(
                            treasure.parent_data.base_id,
                            SpawnTreasure {
                                base_id: treasure.parent_data.base_id,
                                entity_id: ObjectId(fastrand::u32(..)),
                                layout_id: object.instance_id,
                                rotation: euler_to_direction(rotation.to_euler(EulerRot::XYZ)),
                                position: Position(translation.into()),
                                ..Default::default()
                            },
                        );
                    }
                }
            }
        }

        // Only dropins are checked for gathering points, because they strip that from retail LGBs.
        for layer in &self.dropin_layers {
            for object in &layer.objects {
                if let DropInObjectData::GatheringPoint { base_id } = object.data {
                    let spawn = SpawnObject {
                        kind: ObjectKind::GatheringPoint,
                        base_id,
                        entity_id: ObjectId(fastrand::u32(..)),
                        layout_id: object.layout_id,
                        radius: 1.0,
                        // Only the last value is needed to spawn the node.
                        // First value is remaining count I believe, but it's immediately overwriten by an ActorControl so I don't see the point in setting it here?
                        // Third value might be index?
                        // If it's >3 then the node doesn't seme to spawn.
                        args1: u32::from_le_bytes([0, 0, 0, 1]),
                        position: object.position,
                        ..Default::default()
                    };
                    self.cached_objects.insert(base_id, spawn);
                    object_spawns.push((spawn, String::default()));
                }
            }
        }

        // housing plot entrances
        for (i, plot) in self.cached_housing_plots.iter().enumerate() {
            let spawn = SpawnObject {
                kind: ObjectKind::EventObj,
                base_id: EOBJ_HOUSING_ENTRANCE,
                entity_id: ObjectId(fastrand::u32(..)),
                radius: 1.0,
                position: Position(plot.entrance_position),
                args2: u32::from_le_bytes([0, i as u8, 0, 0]),
                ..Default::default()
            };
            object_spawns.push((spawn, String::default()));
        }

        object_spawns
    }

    /// Returns an SpawnObject for the given base ID.
    pub fn get_event_object(&self, base_id: u32) -> Option<SpawnObject> {
        self.cached_objects.get(&base_id).cloned()
    }

    /// Returns an SpawnNpc for the given instance ID.
    pub fn get_battle_npc(&self, instance_id: u32) -> Option<SpawnNpc> {
        self.cached_npcs.get(&instance_id).cloned()
    }

    /// Returns an SpawnTreasure for the given base ID.
    pub fn get_treasure(&self, base_id: u32) -> Option<SpawnTreasure> {
        self.cached_treasure.get(&base_id).cloned()
    }

    /// Returns a list of battle NPCs to spawn.
    pub fn get_npcs(&mut self, game_data: &mut GameData) -> Vec<SpawnNpc> {
        let mut npc_spawns = Vec::new();

        // Only dropins are checked for battle npcs, because they strip that from retail LGBs.
        for layer in &self.dropin_layers {
            for object in &layer.objects {
                if let DropInObjectData::BattleNpc {
                    base_id,
                    name_id,
                    hp,
                    level,
                    nonpop,
                    hostile,
                    gimmick_id,
                    max_links,
                    link_family,
                    link_range,
                } = object.data
                {
                    let base_npc = create_npc_common_spawn(game_data, base_id, name_id, hp, level);
                    let spawn = SpawnNpc {
                        gimmick_id,
                        character_data_flags: if hostile {
                            CharacterDataFlag::HOSTILE
                        } else {
                            CharacterDataFlag::empty()
                        },
                        max_links,
                        link_family,
                        link_range,
                        common: CommonSpawn {
                            position: object.position,
                            rotation: object.rotation,
                            layout_id: object.layout_id,
                            ..base_npc.common
                        },
                        ..base_npc
                    };

                    self.cached_npcs.insert(object.layout_id, spawn.clone());
                    if !nonpop {
                        npc_spawns.push(spawn);
                    }
                }
                if let DropInObjectData::EventNpc { base_id } = object.data {
                    let (model_chara, customize, equip, behavior) =
                        game_data.find_enpc(base_id).unwrap();

                    let spawn = SpawnNpc {
                        common: CommonSpawn {
                            base_id,
                            name_id: base_id,
                            model_chara,
                            object_kind: ObjectKind::EventNpc,
                            position: object.position,
                            rotation: object.rotation,
                            look: customize,
                            layout_id: object.layout_id,
                            behavior,
                            ..game_data.get_npc_equip(equip as u32).unwrap_or_default()
                        },
                        ..Default::default()
                    };

                    self.cached_npcs.insert(object.layout_id, spawn.clone());
                    npc_spawns.push(spawn);
                }
            }
        }

        npc_spawns
    }

    /// Returns a list of MapRanges that overlap this position.
    pub fn get_overlapping_map_ranges(&self, position: Vec3A) -> Vec<&MapRange> {
        self.map_ranges
            .iter()
            .filter(|x| x.contains(position))
            .collect()
    }
}

pub fn begin_change_zone<'a>(
    data: &'a mut WorldServer,
    network: &mut NetworkState,
    game_data: &mut GameData,
    lua: &KawariLua,
    territory_type_id: u16,
    actor_id: ObjectId,
    query: Option<InstanceQuery>,
    info: &WarpInfo,
) -> (&'a mut Instance, bool) {
    let mut needs_init_zone = false;
    let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::PrepareZoning(PrepareZoning {
        territory_type_id,
        warp_type: info.warp_type,
        vfx_id: info.vfx_id,
        loading_screen_vfx_id: info.loading_screen_vfx_id,
        player_visibility: info.player_visibility,
        fade_out_length: info.fade_out_length,
        flags: info.flags,
        ..Default::default()
    }));

    network.send_to_by_actor_id(
        actor_id,
        FromServer::PacketSegment(ipc, actor_id),
        DestinationNetwork::ZoneClients,
    );

    if let Some(current_instance) = data.find_actor_instance_mut(actor_id) {
        // This is to prevent actors from disappearing when warping within the same zone.
        if current_instance.zone.id != territory_type_id {
            needs_init_zone = true;
        }
    } else {
        needs_init_zone = true;
    }

    // The ward is only populated when ToServer::ChangeZone is sent, and is generally needed for all housing I guess
    if matches!(query, Some(InstanceQuery::Ward { .. })) {
        needs_init_zone = true;
    }

    if needs_init_zone {
        remove_actor_from_instance(data, network, actor_id);
    }

    // TODO: use these
    let mut position = Default::default();
    let mut rotation = Default::default();

    // Only call ensure_exists if we actually need to create a zone, otherwise it could throw away housing information
    let instance = if needs_init_zone {
        if let Some(query) = query {
            data.ensure_exists_query(game_data, lua, territory_type_id, query)
        } else {
            data.ensure_exists(
                network,
                game_data,
                lua,
                actor_id,
                territory_type_id,
                &mut position,
                &mut rotation,
            )
        }
    } else {
        data.find_actor_instance_mut(actor_id).unwrap()
    };

    if needs_init_zone {
        // Insert an empty actor that will be filled later
        instance.insert_empty_actor(actor_id);
    }

    (instance, needs_init_zone)
}

/// Finds a random position from the pop range. Most have several positions available to stop people from spawning in the same place.
fn pick_point_in_pop_range(object: &InstanceObject) -> Position {
    let LayerEntryData::PopRange(pop_range) = &object.data else {
        return Position(glam::Vec3A::from_array(object.transform.translation));
    };

    let Some(rand) = fastrand::choice(&pop_range.positions) else {
        return Position(glam::Vec3A::from_array(object.transform.translation));
    };

    Position(glam::Vec3A::from_array(object.transform.translation) + glam::Vec3A::from_slice(rand))
}

/// Sends the needed information to ZoneConnection for a zone change.
pub fn change_zone_warp_to_pop_range(
    data: &mut WorldServer,
    network: &mut NetworkState,
    game_data: &mut GameData,
    lua: &KawariLua,
    destination_zone_id: u16,
    destination_instance_id: u32,
    from_actor_id: ObjectId,
    query: Option<InstanceQuery>,
    info: &WarpInfo,
) {
    let (target_instance, needs_init_zone) = begin_change_zone(
        data,
        network,
        game_data,
        lua,
        destination_zone_id,
        from_actor_id,
        query,
        info,
    );

    let exit_position;
    let exit_rotation;
    if let Some((destination_object, _)) =
        target_instance.zone.find_pop_range(destination_instance_id)
    {
        let (_, rotation, _) =
            Affine3A::from(destination_object.transform).to_scale_rotation_translation();
        exit_position = Some(pick_point_in_pop_range(destination_object));
        exit_rotation = Some(euler_to_direction(rotation.to_euler(EulerRot::XYZ)));
    } else {
        tracing::warn!(
            "Failed to find pop range {destination_instance_id} in zone {}",
            target_instance.zone.id
        );
        exit_position = None;
        exit_rotation = None;
    }

    do_change_zone(
        network,
        target_instance,
        needs_init_zone,
        exit_position,
        exit_rotation,
        from_actor_id,
        info,
    );
}

/// Sends the needed information to ZoneConnection for a zone change.
pub fn change_zone_warp_to_entrance(
    network: &mut NetworkState,
    game_data: &mut GameData,
    target_instance: &mut Instance,
    needs_init_zone: bool,
    from_actor_id: ObjectId,
    warp_info: &WarpInfo,
) {
    let mut destiation_object = None;

    if let Some(director) = &target_instance
        .directors
        .iter()
        .find(|x| x.id.handler_type() == HandlerType::PublicContent)
    {
        // Some PublicContent has the pop range defined in the Excel sheet, we can use that if available.
        if let Some(pop_range_id) = game_data.find_public_content_pop_range(director.id.event_id())
        {
            destiation_object = target_instance
                .zone
                .find_pop_range(pop_range_id)
                .map(|(x, _)| x);
        }
    }

    let exit_position;
    let exit_rotation;
    if let Some(destination_object) = destiation_object.or(target_instance.zone.find_entrance()) {
        let (_, rotation, _) =
            Affine3A::from(destination_object.transform).to_scale_rotation_translation();
        exit_position = Some(pick_point_in_pop_range(destination_object));
        exit_rotation = Some(euler_to_direction(rotation.to_euler(EulerRot::XYZ)));
    } else {
        tracing::warn!(
            "Failed to find instanced content entrance?! This is a bug in Kawari, please report it!"
        );
        // I strongly suspect things like the Battlehall actuall end up doing this anyway (but not as a fallback)
        if let Some(destination_object) = target_instance.zone.find_random_pop_range() {
            tracing::warn!("Picking a random poprange as a fallback...");

            let (_, rotation, _) =
                Affine3A::from(destination_object.transform).to_scale_rotation_translation();
            exit_position = Some(pick_point_in_pop_range(destination_object));
            exit_rotation = Some(euler_to_direction(rotation.to_euler(EulerRot::XYZ)));
        } else {
            exit_position = None;
            exit_rotation = None;
        }
    }

    do_change_zone(
        network,
        target_instance,
        needs_init_zone,
        exit_position,
        exit_rotation,
        from_actor_id,
        warp_info,
    );
}

/// Teleports one player to another.
pub fn change_zone_to_player(
    network: &mut NetworkState,
    data: &mut WorldServer,
    game_data: &mut GameData,
    lua: &KawariLua,
    from_actor_id: ObjectId,
    to_actor_id: ObjectId,
) {
    let destination_zone_id;
    {
        let Some(target_instance) = data.find_actor_instance(to_actor_id) else {
            return;
        };

        destination_zone_id = target_instance.zone.id;
    }

    let (target_instance, needs_init_zone) = begin_change_zone(
        data,
        network,
        game_data,
        lua,
        destination_zone_id,
        from_actor_id,
        None,
        &WarpInfo::default(),
    );

    let Some(target_actor) = target_instance.find_actor(to_actor_id) else {
        return;
    };

    do_change_zone(
        network,
        target_instance,
        needs_init_zone,
        Some(target_actor.position()),
        Some(target_actor.rotation()),
        from_actor_id,
        &WarpInfo::default(),
    );
}

/// Sends the needed information to ZoneConnection for a zone change.
pub fn change_zone_warp_to_house_entrance(
    data: &mut WorldServer,
    network: &mut NetworkState,
    game_data: &mut GameData,
    lua: &KawariLua,
    destination_zone_id: u16,
    from_actor_id: ObjectId,
    query: Option<InstanceQuery>,
    info: &WarpInfo,
) {
    let (target_instance, needs_init_zone) = begin_change_zone(
        data,
        network,
        game_data,
        lua,
        destination_zone_id,
        from_actor_id,
        query,
        info,
    );

    // seems to be in all housing zones
    let destination_instance_id = target_instance
        .zone
        .find_pop_range_by_layer("LVD_entrance_01")
        .unwrap_or_default();

    let exit_position;
    let exit_rotation;
    if let Some((destination_object, _)) =
        target_instance.zone.find_pop_range(destination_instance_id)
    {
        let (_, rotation, _) =
            Affine3A::from(destination_object.transform).to_scale_rotation_translation();
        exit_position = Some(pick_point_in_pop_range(destination_object));
        exit_rotation = Some(euler_to_direction(rotation.to_euler(EulerRot::XYZ)));
    } else {
        tracing::warn!(
            "Failed to find pop range {destination_instance_id} in zone {}",
            target_instance.zone.id
        );
        exit_position = None;
        exit_rotation = None;
    }

    do_change_zone(
        network,
        target_instance,
        needs_init_zone,
        exit_position,
        exit_rotation,
        from_actor_id,
        info,
    );
}

/// Sends the needed information to ZoneConnection for a zone change.
pub fn do_change_zone(
    network: &mut NetworkState,
    target_instance: &mut Instance,
    needs_init_zone: bool,
    exit_position: Option<Position>,
    exit_rotation: Option<f32>,
    from_actor_id: ObjectId,
    info: &WarpInfo,
) {
    let from_id = network.find_by_actor(from_actor_id).unwrap();
    let state = network.get_state_mut(from_id).unwrap();

    if needs_init_zone {
        // Clear spawn pools
        state.actor_allocator.clear();
        state.object_allocator.clear();

        // now that we have all of the data needed, inform the connection of where they need to be
        let msg = FromServer::ChangeZone(
            exit_position.unwrap_or_default(),
            exit_rotation.unwrap_or_default(),
            target_instance
                .zone
                .to_lua_zone(target_instance.weather_id, target_instance.query),
            target_instance.content_handler_id(),
        );
        network.send_to(from_id, msg, DestinationNetwork::ZoneClients);
    } else {
        // We want to delay sending this to give time for the client to fade out.
        let segment = ServerZoneIpcSegment::new(ServerZoneIpcData::ActorSetPos(ActorSetPos {
            position: exit_position.unwrap_or_default(),
            rotation: exit_rotation.unwrap_or_default(),
            warp_type: info.warp_type,
            arg: 2, // unknown
            ..Default::default()
        }));
        target_instance.insert_task(
            from_id,
            from_actor_id,
            WARP_DELAY,
            QueuedTaskData::PacketSegment { segment },
        );
    }
}

/// Process zone-related messages.
pub fn handle_zone_messages(
    data: Arc<Mutex<WorldServer>>,
    network: Arc<Mutex<NetworkState>>,
    game_data: Arc<Mutex<GameData>>,
    lua: Arc<Mutex<KawariLua>>,
    database: Arc<Mutex<WorldDatabase>>,
    msg: &ToServer,
) -> bool {
    match msg {
        ToServer::ZoneLoaded(from_id, from_actor_id, player_spawn) => {
            tracing::info!(
                "Client {from_id:?} has now loaded into the zone, sending them existing player data."
            );

            let mut data = data.lock();

            // replace the connection's actor in the table
            let Some(instance) = data.find_actor_instance_mut(*from_actor_id) else {
                tracing::warn!(
                    "Client {from_id:?} loaded into a zone, but their actor isn't in any instance!"
                );
                return true;
            };
            let Some(actor) = instance.find_actor_mut(*from_actor_id) else {
                return true;
            };
            *actor = NetworkedActor::Player {
                spawn: player_spawn.clone(),
                status_effects: StatusEffects::default(),
                teleport_query: TeleportQuery::default(),
                distance_range: DistanceRange::Normal,
                conditions: Conditions::default(),
                executing_gimmick_jump: false,
                inside_instance_exit: false,
                parameters: BaseParameters::default(),
                dueling_opponent_id: ObjectId::default(),
                remove_cooldowns: false,
                cooldowns_ready_at: Default::default(),
                last_combo_action: 0,
                combo_sequence: 0,
                autoattack_target: None,
                autoattack_timing: 0,
                homepoint: 0,
            };

            true
        }
        ToServer::Warp(from_actor_id, warp_info, query) => {
            let mut data = data.lock();
            let mut network = network.lock();
            let mut game_data = game_data.lock();
            let lua = lua.lock();

            // first, find the warp and it's destination
            match &warp_info.target {
                WarpTarget::None => {}
                WarpTarget::Aetheryte(id) => {
                    let (destination_instance_id, destination_zone_id) = game_data
                        .get_aetheryte(*id)
                        .expect("Failed to find the aetheryte!");

                    change_zone_warp_to_pop_range(
                        &mut data,
                        &mut network,
                        &mut game_data,
                        &lua,
                        destination_zone_id,
                        destination_instance_id,
                        *from_actor_id,
                        None,
                        warp_info,
                    );
                }
                WarpTarget::HousingWard {
                    territory_type_id,
                    pop_range_id,
                    ward,
                } => {
                    change_zone_warp_to_pop_range(
                        &mut data,
                        &mut network,
                        &mut game_data,
                        &lua,
                        *territory_type_id,
                        *pop_range_id,
                        *from_actor_id,
                        Some(InstanceQuery::Ward { ward: *ward }),
                        warp_info,
                    );
                }
                WarpTarget::TerritoryType {
                    territory_type_id,
                    location,
                } => match location {
                    TerritoryTypeLocation::PositionRotation { position, rotation } => {
                        let (target_instance, needs_init_zone) = begin_change_zone(
                            &mut data,
                            &mut network,
                            &mut game_data,
                            &lua,
                            *territory_type_id,
                            *from_actor_id,
                            *query,
                            warp_info,
                        );
                        do_change_zone(
                            &mut network,
                            target_instance,
                            needs_init_zone,
                            *position,
                            *rotation,
                            *from_actor_id,
                            warp_info,
                        );
                    }
                    TerritoryTypeLocation::PopRange(id) => {
                        change_zone_warp_to_pop_range(
                            &mut data,
                            &mut network,
                            &mut game_data,
                            &lua,
                            *territory_type_id,
                            *id,
                            *from_actor_id,
                            None,
                            warp_info,
                        );
                    }
                },
                WarpTarget::Warp(id) => {
                    let (destination_instance_id, destination_zone_id) =
                        game_data.get_warp(*id).expect("Failed to find the warp!");

                    change_zone_warp_to_pop_range(
                        &mut data,
                        &mut network,
                        &mut game_data,
                        &lua,
                        destination_zone_id,
                        destination_instance_id,
                        *from_actor_id,
                        None,
                        warp_info,
                    );
                }
                WarpTarget::House(house_id) => {
                    // The zone id we need has to be looked up.
                    let zone_id;
                    {
                        let mut database = database.lock();

                        // Select the zone id based on the interior type. Apartments & FC chambers ask their respective functions and houses ask the database.
                        zone_id = if house_id.is_apartment_lobby()
                            && let Some(apt_lobby_zone_id) =
                                internal_apartment_lobby_zone_id(house_id.territory_type_id)
                        {
                            Some(apt_lobby_zone_id)
                        } else if house_id.is_apartment()
                            && let Some(apt_zone_id) =
                                internal_apartment_zone_id(house_id.territory_type_id)
                        {
                            Some(apt_zone_id)
                        } else if house_id.is_fc_chamber()
                            && let Some(chamber_zone_id) =
                                internal_fc_chamber_zone_id(house_id.territory_type_id)
                        {
                            Some(chamber_zone_id)
                        } else if house_id.is_house()
                            && let Some(style) = database.find_estate_style(*house_id)
                        {
                            game_data.get_housing_territory_from_housingrenovation(style)
                        } else {
                            None
                        };
                    }

                    if let Some(zone_id) = zone_id {
                        change_zone_warp_to_house_entrance(
                            &mut data,
                            &mut network,
                            &mut game_data,
                            &lua,
                            zone_id,
                            *from_actor_id,
                            Some(InstanceQuery::House {
                                house_id: *house_id,
                            }),
                            warp_info,
                        );
                    } else {
                        // TODO: How can we better handle this?
                        tracing::warn!("Unable to find zone id for house id: {:?}!?", *house_id);
                    }
                }
                WarpTarget::ExitBox(id) => {
                    // first, find the zone jump in the current zone
                    let mut destination_zone_id;
                    let destination_instance_id;
                    if let Some(current_instance) = data.find_actor_instance(*from_actor_id) {
                        let Some((_, new_exit_box)) = current_instance.zone.find_exit_box(*id)
                        else {
                            tracing::warn!("Couldn't find exit box {id}?!");
                            return true;
                        };
                        destination_zone_id = new_exit_box.territory_type;

                        // Seen when attempting to enter underwater portals in Ruby Sea
                        if new_exit_box.territory_type == 0
                            && new_exit_box.zone_id == 0
                            && new_exit_box.exit_type == physis::layer::ExitType::Invisible
                        {
                            destination_zone_id = current_instance.zone.id;
                        }

                        destination_instance_id = new_exit_box.destination_instance_id;
                    } else {
                        tracing::warn!("Couldn't find the instance for actor {from_actor_id}?!");
                        return true;
                    }

                    change_zone_warp_to_pop_range(
                        &mut data,
                        &mut network,
                        &mut game_data,
                        &lua,
                        destination_zone_id,
                        destination_instance_id,
                        *from_actor_id,
                        None,
                        warp_info,
                    );
                }
            }

            true
        }
        ToServer::ZoneIn(from_id, from_actor_id) => {
            tracing::info!("Player {from_id:?} has finally zoned in, informing other players...");

            let mut data = data.lock();
            let mut is_raise = false;
            let mut is_teleport = false;
            if let Some(instance) = data.find_actor_instance_mut(*from_actor_id)
                && let Some(actor) = instance.find_actor_mut(*from_actor_id)
            {
                // HACK: maybe there's states where you're dead, zone in and yet not raised?
                is_raise = actor.get_common_spawn().mode == CharacterMode::Dead;

                is_teleport = if let NetworkedActor::Player { teleport_query, .. } = actor {
                    teleport_query.aetheryte_id != 0
                } else {
                    false
                };
            }

            // Inform all clients to play the zone in animation
            let mut network = network.lock();
            let mut to_remove = Vec::new();
            for (id, (handle, _)) in &mut network.clients {
                let id = *id;

                let category = ActorControlCategory::ZoneIn {
                    warp_finish_anim: 1,
                    raise_anim: if is_raise { 1 } else { 0 },
                    unk1: if is_teleport { 110 } else { 0 },
                };

                if id == *from_id {
                    let msg = FromServer::ActorControlSelf(category);

                    if handle.send(msg).is_err() {
                        to_remove.push(id);
                    }
                } else {
                    let msg = FromServer::ActorControl(*from_actor_id, category);

                    if handle.send(msg).is_err() {
                        to_remove.push(id);
                    }
                }
            }
            network.to_remove.append(&mut to_remove);

            // Then update the PlayerSpawn so respawning this player doesn't appear invisible again
            if let Some(instance) = data.find_actor_instance_mut(*from_actor_id)
                && let Some(actor) = instance.find_actor_mut(*from_actor_id)
            {
                actor
                    .get_common_spawn_mut()
                    .display_flags
                    .remove(DisplayFlag::INVISIBLE);

                // Send them the current list of FATEs
                if let Some(director) = &instance.directors.first()
                    && director.id.handler_type() == HandlerType::Fate
                {
                    for fate in &instance.fates {
                        inform_fate_spawn(&mut network, *from_actor_id, fate);
                    }
                }
            }

            if let Some(instance) = data.find_actor_instance_mut(*from_actor_id)
                && is_raise
            {
                set_character_mode(
                    instance,
                    &mut network,
                    *from_actor_id,
                    CharacterMode::Normal,
                    0,
                    true,
                );
            }

            true
        }
        ToServer::NewLocationDiscovered(from_id, layout_id, _pos, zone_id) => {
            let data = data.lock();
            let mut network = network.lock();

            for instance in &data.instances {
                if instance.zone.id == *zone_id {
                    for range in &instance.zone.map_ranges {
                        if range.instance_id == *layout_id
                            && let Some(discovery_id) = range.discovery_id
                        {
                            // TODO: Check if the player is actually in this range?
                            // TODO: This is the "old" style of map discovery where every chunk is revealed one by one as the player runs into them. It's currently unclear how retail reveals the entire map at once. As an example, for North Shroud, retail sends map_part_id 164, which reveals its entire map. When we enter North Shroud from Old Gridania, Kawari currently sends 1.
                            let mut game_data = game_data.lock();
                            let Some(map_id) = game_data.get_territory_info_map_data(*zone_id)
                            else {
                                tracing::error!(
                                    "Unable to get Map column data from TerritoryInfo sheet for zone id {zone_id}"
                                );
                                return true;
                            };

                            let msg =
                                FromServer::LocationDiscovered(map_id.into(), discovery_id.into());
                            network.send_to(*from_id, msg, DestinationNetwork::ZoneClients);
                            return true;
                        }
                    }

                    // If we somehow didn't get any discoverable ranges, exit early. Is that even possible?
                    break;
                }
            }

            true
        }
        ToServer::PlaceFurniture(
            from_actor_id,
            container,
            slot,
            item_id,
            stain,
            position,
            indoors,
            rotation,
            plot_index,
        ) => {
            let mut network = network.lock();
            let data = data.lock();

            let Some(instance) = data.find_actor_instance(*from_actor_id) else {
                return true;
            };

            let msg = FromServer::FurniturePlaced(
                *container,
                *slot,
                *item_id,
                *stain,
                *position,
                *indoors,
                *rotation,
                *plot_index,
            );

            // We *do* want to include the sender here
            network.send_in_range_inclusive_instance(
                *from_actor_id,
                instance,
                msg,
                DestinationNetwork::ZoneClients,
            );

            true
        }
        ToServer::TranslateFurniture(
            from_actor_id,
            plot_info,
            slot,
            position,
            rotation,
            indoors,
        ) => {
            let mut network = network.lock();
            let data = data.lock();

            let Some(instance) = data.find_actor_instance(*from_actor_id) else {
                return true;
            };

            let msg =
                FromServer::FurnitureTranslated(*plot_info, *slot, *position, *rotation, *indoors);

            // We *don't* want to include the sender here
            network.send_in_range_instance(
                *from_actor_id,
                instance,
                msg,
                DestinationNetwork::ZoneClients,
            );

            true
        }
        ToServer::UpdateHouseExterior(from_actor_id, update_house) => {
            let mut network = network.lock();
            let data = data.lock();

            let Some(instance) = data.find_actor_instance(*from_actor_id) else {
                return true;
            };

            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::UpdateHouse(*update_house));

            network.send_in_range_inclusive_instance(
                *from_actor_id,
                instance,
                FromServer::PacketSegment(ipc, *from_actor_id),
                DestinationNetwork::ZoneClients,
            );

            true
        }
        ToServer::ChangeWeather(from_actor_id, weather_id) => {
            let mut network = network.lock();
            let mut data = data.lock();

            let Some(instance) = data.find_actor_instance_mut(*from_actor_id) else {
                return true;
            };

            instance.weather_id = *weather_id;

            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::WeatherId(WeatherChange {
                weather_id: *weather_id,
                fade_length: 1.0,
                ..Default::default()
            }));
            network.send_to_instance(
                ObjectId::default(),
                instance,
                FromServer::PacketSegment(ipc, ObjectId::default()),
                DestinationNetwork::ZoneClients,
            );

            true
        }
        ToServer::IsOkToVacateApartment(from_id, instance_query) => {
            if !matches!(instance_query, InstanceQuery::House { .. }) {
                return true;
            }

            let mut network = network.lock();
            let data = data.lock();

            let mut okay_to_vacate = true;

            for instance in &data.instances {
                if instance.query == *instance_query {
                    okay_to_vacate = false;
                    break;
                }
            }

            let msg = FromServer::VacateApartmentReply(okay_to_vacate);
            network.send_to(*from_id, msg, DestinationNetwork::ZoneClients);

            true
        }
        ToServer::ApartmentBuildingUpdated(
            from_actor_id,
            instance_query,
            zone_id,
            building_is_full,
            is_subdivision,
        ) => {
            if !matches!(instance_query, InstanceQuery::Ward { .. }) {
                return true;
            }

            let mut network = network.lock();
            let data = data.lock();

            for instance in &data.instances {
                if (instance.zone.id == *zone_id) && (instance.query == *instance_query) {
                    let msg =
                        FromServer::ActorControlSelf(ActorControlCategory::UpdateWardMapIcon {
                            plot_index: if *is_subdivision { 129 } else { 128 }, // Apartment buildings always use these plot numbers.
                            plot_state: if *building_is_full {
                                PlotState::UnownedLandOrApartmentsFull
                            } else {
                                PlotState::NoneOrApartmentsOpen
                            },
                            estate_type: EstateType::ApartmentBuilding,
                        });
                    network.send_to_instance(
                        *from_actor_id,
                        instance,
                        msg,
                        DestinationNetwork::ZoneClients,
                    );
                    break;
                }
            }

            true
        }
        _ => false,
    }
}
