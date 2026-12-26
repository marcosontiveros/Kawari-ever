use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use icarus::Action::ActionSheet;
use icarus::AetherCurrentCompFlgSet::AetherCurrentCompFlgSetSheet;
use icarus::Aetheryte::AetheryteSheet;
use icarus::AetheryteSystemDefine::AetheryteSystemDefineSheet;
use icarus::BNpcBase::BNpcBaseSheet;
use icarus::BNpcCustomize::BNpcCustomizeSheet;
use icarus::BNpcName::BNpcNameSheet;
use icarus::BaseParam::BaseParamSheet;
use icarus::Battalion::BattalionSheet;
use icarus::ClassJob::ClassJobSheet;
use icarus::ContentDirectorManagedSG::ContentDirectorManagedSGSheet;
use icarus::ContentFinderCondition::ContentFinderConditionSheet;
use icarus::CraftAction::CraftActionSheet;
use icarus::CustomTalk::CustomTalkSheet;
use icarus::DawnContent::DawnContentSheet;
use icarus::ENpcBase::ENpcBaseSheet;
use icarus::EObj::EObjSheet;
use icarus::Emote::EmoteSheet;
use icarus::EquipSlotCategory::EquipSlotCategorySheet;
use icarus::EventAction::EventActionSheet;
use icarus::EventItem::EventItemSheet;
use icarus::Fate::FateSheet;
use icarus::FateProgressUI::FateProgressUISheet;
use icarus::FateShop::FateShopSheet;
use icarus::FittingShopCategoryItem::FittingShopCategoryItemSheet;
use icarus::GFATE::{GFATERow, GFATESheet};
use icarus::GatheringItem::GatheringItemSheet;
use icarus::GatheringItemLevelConvertTable::GatheringItemLevelConvertTableSheet;
use icarus::GatheringPoint::GatheringPointSheet;
use icarus::GatheringPointBase::GatheringPointBaseSheet;
use icarus::GilShopItem::GilShopItemSheet;
use icarus::GimmickAccessor::GimmickAccessorSheet;
use icarus::GimmickRect::{GimmickRectRow, GimmickRectSheet};
use icarus::GoldSaucerContent::GoldSaucerContentSheet;
use icarus::HalloweenNpcSelect::HalloweenNpcSelectSheet;
use icarus::HousingAethernet::HousingAethernetSheet;
use icarus::HousingLandSet::{HousingLandSetSheet, LandSetElement};
use icarus::HousingPreset::HousingPresetSheet;
use icarus::HousingRenovation::HousingRenovationSheet;
use icarus::IKDRoute::IKDRouteSheet;
use icarus::InstanceContent::InstanceContentSheet;
use icarus::Item::ItemSheet;
use icarus::ItemAction::ItemActionSheet;
use icarus::ItemLevel::ItemLevelSheet;
use icarus::Mount::MountSheet;
use icarus::NpcEquip::NpcEquipSheet;
use icarus::NpcYell::NpcYellSheet;
use icarus::OnlineStatus::OnlineStatusSheet;
use icarus::Opening::OpeningSheet;
use icarus::ParamGrow::{ParamGrowRow, ParamGrowSheet};
use icarus::PlaceName::PlaceNameSheet;
use icarus::PreHandler::PreHandlerSheet;
use icarus::PublicContent::PublicContentSheet;
use icarus::Quest::QuestSheet;
use icarus::Race::RaceSheet;
use icarus::Recipe::RecipeSheet;
use icarus::SpecialShop::SpecialShopSheet;
use icarus::SwitchTalkVariation::{SwitchTalkVariationRow, SwitchTalkVariationSheet};
use icarus::TerritoryType::TerritoryTypeSheet;
use icarus::TopicSelect::TopicSelectSheet;
use icarus::Trait::TraitSheet;
use icarus::Tribe::TribeRow;
use icarus::WarpLogic::WarpLogicSheet;
use icarus::WeatherRate::WeatherRateSheet;
use icarus::{MonsterNote::MonsterNoteSheet, MonsterNoteTarget::MonsterNoteTargetSheet};
use icarus::{Tribe::TribeSheet, Warp::WarpSheet};
use kawari::ipc::zone::{CommonSpawn, DamageElement, PlotSize};
use parking_lot::Mutex;
use physis::equipment::EquipSlotCategory;
use physis::excel::Sheet;
use physis::layer::WardDivision;
use physis::race::{Gender, Race, Tribe};
use physis::resource::{Resource, ResourceResolver, SqPackResource, UnpackedResource};
use physis::savedata::chardat::ARealmRebornCustomizeData;

use kawari::common::{
    ActionCategory, FateRule, GimmickAccessorType, HandlerId, InstanceContentType,
    PublicContentType, TerritoryIntendedUse, get_aether_current_comp_flg_set_to_screenimage,
    internal_housing_row, is_private_area,
};
use kawari::common::{LegacyEquipmentModelId, WeaponModelId, timestamp_secs};
use kawari::config::get_config;
use strum_macros::FromRepr;
use tokio::task::JoinSet;

use crate::InstanceQuery;

/// Convenient methods built on top of Physis to access data relevant to the server
#[derive(Debug, Clone, Default)]
pub struct GameData {
    pub resource: ResourceResolver,
    pub item_sheet: ItemSheet,
    pub classjob_exp_indexes: Vec<i8>,
    pub weather_rate_sheet: WeatherRateSheet,
    pub territory_type_sheet: TerritoryTypeSheet,
    pub quest_sheet: QuestSheet,
    pub warp_sheet: WarpSheet,
    pub action_sheet: ActionSheet,
    pub place_name_sheet: PlaceNameSheet,
    pub custom_talk_sheet: CustomTalkSheet,
    pub tribe_sheet: TribeSheet,
    pub eobj_sheet: EObjSheet,
    /// Key items (quest items) live here instead of the Item sheet.
    pub event_item_sheet: EventItemSheet,
    /// Interaction bars (picking up quest items, etc.)
    pub event_action_sheet: EventActionSheet,
    pub switch_talk_sheet: SwitchTalkVariationSheet,
    pub param_grow_sheet: ParamGrowSheet,
    pub bnpc_base_sheet: BNpcBaseSheet,
    /// Enemy names, in English (for the loot tables).
    pub bnpc_name_sheet: BNpcNameSheet,
    pub monster_note_sheet: MonsterNoteSheet,
    pub monster_note_target_sheet: MonsterNoteTargetSheet,
    pub bnpc_customize_sheet: BNpcCustomizeSheet,
    pub item_level_sheet: ItemLevelSheet,
    pub gimmick_rect_sheet: GimmickRectSheet,
    pub base_param_sheet: BaseParamSheet,
    pub classjob_sheet: ClassJobSheet,
    pub battalion_sheet: BattalionSheet,
    pub enpc_base_sheet: ENpcBaseSheet,
    pub equip_slot_category_sheet: EquipSlotCategorySheet,
    pub content_finder_condition_sheet: ContentFinderConditionSheet,
    pub instance_content_sheet: InstanceContentSheet,
    pub ikd_route_sheet: IKDRouteSheet,
    pub npc_equip_sheet: NpcEquipSheet,
    pub gathering_point_sheet: GatheringPointSheet,
    pub gathering_point_base_sheet: GatheringPointBaseSheet,
    pub gathering_item_sheet: GatheringItemSheet,
    pub gathering_item_level_convert_table_sheet: GatheringItemLevelConvertTableSheet,
    pub public_content_sheet: PublicContentSheet,
    pub fate_sheet: FateSheet,
    pub dawn_content_sheet: DawnContentSheet,
    pub fate_progress_ui_sheet: FateProgressUISheet,
    pub gold_saucer_content_sheet: GoldSaucerContentSheet,
    pub gimmick_accessor_sheet: GimmickAccessorSheet,
    pub trait_sheet: TraitSheet,
    pub gfate_sheet: GFATESheet,
    pub housing_land_set_sheet: HousingLandSetSheet,
    pub npc_yell_sheet: NpcYellSheet,
    pub mount_sheet: MountSheet,
    pub emote_sheet: EmoteSheet,
    pub online_status_sheet: OnlineStatusSheet,
    pub craft_action_sheet: CraftActionSheet,
    pub recipe_sheet: RecipeSheet,
    pub aetheryte_system_define_sheet: AetheryteSystemDefineSheet,
    pub fitting_shop_category_item_sheet: FittingShopCategoryItemSheet,
    pub opening_sheet: OpeningSheet,
    pub content_director_managed_sg_sheet: ContentDirectorManagedSGSheet,
    pub fate_shop_sheet: FateShopSheet,
    pub topic_select_sheet: TopicSelectSheet,
    pub item_action_sheet: ItemActionSheet,
    pub pre_handler_sheet: PreHandlerSheet,
    pub halloween_npc_select_sheet: HalloweenNpcSelectSheet,
    pub aether_current_comp_flg_set_sheet: AetherCurrentCompFlgSetSheet,
    pub special_shop_sheet: SpecialShopSheet,
    pub gil_shop_item_sheet: GilShopItemSheet,
    pub aetheryte_sheet: AetheryteSheet,
    pub housing_aethernet_sheet: HousingAethernetSheet,
    pub warp_logic_sheet: WarpLogicSheet,
    pub gimmick_rect_lookup: HashMap<u32, u32>,
    pub fate_event_range_lookup: HashMap<u32, u32>,
    pub classjob_category_sheet: Sheet,
    pub race_sheet: RaceSheet,
    pub housing_preset_sheet: HousingPresetSheet,
    pub housing_renovation_sheet: HousingRenovationSheet,
}

/// Struct detailing various information about an item, pulled from the Items sheet.
#[derive(Debug, Default, Clone)]
pub struct ItemRow {
    /// The item's textual name.
    pub name: String,
    /// The item's id number.
    pub id: u32,
    /// The item's price, when sold by an NPC.
    pub price_mid: u32,
    /// The item's price, when sold to an NPC by the player.
    pub price_low: u32,
    /// The item's equip category.
    pub equip_category: EquipSlotCategory,
    /// The item's equip restrictions.
    pub equip_restrictions: ItemEquipRestrictions,
    /// The item's primary model id.
    pub primary_model_id: u64,
    /// The item's sub model id.
    pub sub_model_id: u64,
    /// The item's max stack size.
    pub stack_size: u32,
    /// The item's item level.
    pub item_level: u16,
    /// The item's ClassJobCategory.
    pub classjob_category: u8,

    /// Stat modifier stuff
    pub base_param_ids: [u8; 6],
    pub base_param_values: [i16; 6],

    /// Physical defense.
    pub defense: u16,
    /// Magic defense;
    pub magic_defense: u16,
    /// Physical weapon damage.
    pub damage_phys: u16,
    /// Weapon delay, in milliseconds.
    pub delay_ms: u16,
}

#[derive(Debug)]
pub enum ItemInfoQuery {
    ById(u32),
    ByName(String),
}

/// Struct detailing what slots, if any, this item blocks from equipping. Accessories are not considered here since they never block other items.
#[derive(Clone, Debug, Default)]
pub struct ItemEquipRestrictions {
    pub main_hand: i8,
    pub off_hand: i8,
    pub head: i8,
    pub body: i8,
    pub hands: i8,
    pub legs: i8,
    pub feet: i8,
}

#[derive(Debug, Clone, Copy)]
pub struct Recipe {
    pub id: u32,
    pub item_id: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct Modifiers {
    pub hp: u16,
    pub mp: u16,
    pub strength: u16,
    pub vitality: u16,
    pub dexterity: u16,
    pub intelligence: u16,
    pub mind: u16,
    pub piety: u16,
}

impl Modifiers {
    pub fn apply_to(&self, index: u8, value: u32) -> u32 {
        let modifier = match index {
            1 => self.strength,
            2 => self.dexterity,
            3 => self.vitality,
            4 => self.intelligence,
            5 => self.mind,
            6 => self.piety,
            _ => return value,
        };

        (value as f32 * (modifier as f32 / 100.0)).floor() as u32
    }

    /// The raw modifier (100 = unchanged) for an attribute.
    pub fn get(&self, index: u8) -> u16 {
        match index {
            1 => self.strength,
            2 => self.dexterity,
            3 => self.vitality,
            4 => self.intelligence,
            5 => self.mind,
            6 => self.piety,
            _ => 100,
        }
    }
}

/// Helper enum for picking duties from roulettes.
#[repr(u8)]
#[derive(FromRepr)]
pub enum Roulette {
    Leveling = 1,
    HighLevel = 2,
    MSQ = 3,
    GuildHest = 4,
    Expert = 5,
    Trial = 6,
    DailyFrontline = 7,
    LevelCap = 8,
    Mentor = 9,
    Alliance = 15,
    NormalRaid = 17,
    CrystallineConflictCasual = 40,
    CrystallineConflictRanked = 41,
}

#[derive(Debug, Default, Copy, Clone)]
pub struct GatheringPointItem {
    pub gathering_id: i32,
    pub item_id: i32,
    pub level: u8,
    pub hidden: bool,
}

impl GameData {
    pub async fn new() -> Self {
        let game_data_mutex = Arc::new(Mutex::new(GameData {
            ..Default::default()
        }));

        let config = get_config();
        let game_path = config.filesystem.game_path();

        let setup_resource =
            |game_path: &str, unpack_path: &str, additional_search_paths: &Vec<String>| {
                let sqpack_resource =
                    SqPackResourceSpy::from(SqPackResource::from_existing(game_path), unpack_path);

                let mut resource_resolver = ResourceResolver::new();
                for path in additional_search_paths {
                    let unpacked_resource = UnpackedResource::from_existing(path);
                    resource_resolver.add_source(unpacked_resource);
                }
                resource_resolver.add_source(sqpack_resource);

                resource_resolver
            };

        let mut set = JoinSet::new();

        macro_rules! load_sheet {
            ($sheet_struct:ident, $sheet_name:ident) => {
                load_sheet!($sheet_struct, $sheet_name, config.world.language());
            };
            ($sheet_struct:ident, $sheet_name:ident, $language:expr) => {
                let game_data = game_data_mutex.clone();
                let game_path = game_path.clone();
                let unpack_path = config.filesystem.unpack_path.clone();
                let additional_search_paths = config.filesystem.additional_search_paths.clone();
                let language = $language;
                set.spawn(async move {
                    let sheet = $sheet_struct::read_from(
                        &mut setup_resource(&game_path, &unpack_path, &additional_search_paths),
                        language,
                    )
                    .unwrap();

                    let mut game_data = game_data.lock();
                    game_data.$sheet_name = sheet;
                });
            };
        }

        load_sheet!(ClassJobSheet, classjob_sheet);
        load_sheet!(ItemSheet, item_sheet);
        load_sheet!(WeatherRateSheet, weather_rate_sheet);
        load_sheet!(QuestSheet, quest_sheet);
        load_sheet!(TerritoryTypeSheet, territory_type_sheet);
        load_sheet!(WarpSheet, warp_sheet);
        load_sheet!(ActionSheet, action_sheet);
        load_sheet!(PlaceNameSheet, place_name_sheet);
        load_sheet!(CustomTalkSheet, custom_talk_sheet);
        load_sheet!(TribeSheet, tribe_sheet);
        load_sheet!(EObjSheet, eobj_sheet);
        load_sheet!(EventItemSheet, event_item_sheet);
        load_sheet!(EventActionSheet, event_action_sheet);
        load_sheet!(SwitchTalkVariationSheet, switch_talk_sheet);
        load_sheet!(ParamGrowSheet, param_grow_sheet);
        load_sheet!(BNpcBaseSheet, bnpc_base_sheet);
        // Always in English: loot tables are named after the English names
        load_sheet!(BNpcNameSheet, bnpc_name_sheet, physis::Language::English);
        load_sheet!(MonsterNoteSheet, monster_note_sheet);
        load_sheet!(MonsterNoteTargetSheet, monster_note_target_sheet);
        load_sheet!(BNpcCustomizeSheet, bnpc_customize_sheet);
        load_sheet!(ItemLevelSheet, item_level_sheet);
        load_sheet!(GimmickRectSheet, gimmick_rect_sheet);
        load_sheet!(BaseParamSheet, base_param_sheet);
        load_sheet!(BattalionSheet, battalion_sheet);
        load_sheet!(ENpcBaseSheet, enpc_base_sheet);
        load_sheet!(EquipSlotCategorySheet, equip_slot_category_sheet);
        load_sheet!(ContentFinderConditionSheet, content_finder_condition_sheet);
        load_sheet!(InstanceContentSheet, instance_content_sheet);
        load_sheet!(IKDRouteSheet, ikd_route_sheet);
        load_sheet!(NpcEquipSheet, npc_equip_sheet);
        load_sheet!(GatheringPointSheet, gathering_point_sheet);
        load_sheet!(GatheringPointBaseSheet, gathering_point_base_sheet);
        load_sheet!(GatheringItemSheet, gathering_item_sheet);
        load_sheet!(
            GatheringItemLevelConvertTableSheet,
            gathering_item_level_convert_table_sheet
        );
        load_sheet!(PublicContentSheet, public_content_sheet);
        load_sheet!(FateSheet, fate_sheet);
        load_sheet!(DawnContentSheet, dawn_content_sheet);
        load_sheet!(FateProgressUISheet, fate_progress_ui_sheet);
        load_sheet!(GoldSaucerContentSheet, gold_saucer_content_sheet);
        load_sheet!(GimmickAccessorSheet, gimmick_accessor_sheet);
        load_sheet!(TraitSheet, trait_sheet);
        load_sheet!(GFATESheet, gfate_sheet);
        load_sheet!(HousingLandSetSheet, housing_land_set_sheet);
        load_sheet!(NpcYellSheet, npc_yell_sheet);
        load_sheet!(MountSheet, mount_sheet);
        load_sheet!(EmoteSheet, emote_sheet);
        load_sheet!(OnlineStatusSheet, online_status_sheet);
        load_sheet!(CraftActionSheet, craft_action_sheet);
        load_sheet!(RecipeSheet, recipe_sheet);
        load_sheet!(AetheryteSystemDefineSheet, aetheryte_system_define_sheet);
        load_sheet!(
            FittingShopCategoryItemSheet,
            fitting_shop_category_item_sheet
        );
        load_sheet!(OpeningSheet, opening_sheet);
        load_sheet!(
            ContentDirectorManagedSGSheet,
            content_director_managed_sg_sheet
        );
        load_sheet!(FateShopSheet, fate_shop_sheet);
        load_sheet!(TopicSelectSheet, topic_select_sheet);
        load_sheet!(ItemActionSheet, item_action_sheet);
        load_sheet!(PreHandlerSheet, pre_handler_sheet);
        load_sheet!(HalloweenNpcSelectSheet, halloween_npc_select_sheet);
        load_sheet!(
            AetherCurrentCompFlgSetSheet,
            aether_current_comp_flg_set_sheet
        );
        load_sheet!(SpecialShopSheet, special_shop_sheet);
        load_sheet!(GilShopItemSheet, gil_shop_item_sheet);
        load_sheet!(AetheryteSheet, aetheryte_sheet);
        load_sheet!(HousingAethernetSheet, housing_aethernet_sheet);
        load_sheet!(WarpLogicSheet, warp_logic_sheet);
        load_sheet!(RaceSheet, race_sheet);
        load_sheet!(HousingPresetSheet, housing_preset_sheet);
        load_sheet!(HousingRenovationSheet, housing_renovation_sheet);

        let _ = set.join_all().await;

        let mut game_data = Arc::try_unwrap(game_data_mutex).unwrap().into_inner();

        for (_, row) in game_data.classjob_sheet.into_iter().flatten_subrows() {
            game_data.classjob_exp_indexes.push(row.ExpArrayIndex);
        }

        for (id, row) in game_data.gimmick_rect_sheet.into_iter().flatten_subrows() {
            game_data.gimmick_rect_lookup.insert(row.LayoutID, id);
        }

        for (id, row) in game_data.fate_sheet.into_iter().flatten_subrows() {
            game_data.fate_event_range_lookup.insert(row.Location, id);
        }

        game_data.resource = setup_resource(
            &game_path,
            &config.filesystem.unpack_path.clone(),
            &config.filesystem.additional_search_paths,
        );
        let exh = game_data
            .resource
            .read_excel_sheet_header("ClassJobCategory")
            .unwrap();
        game_data.classjob_category_sheet = game_data
            .resource
            .read_excel_sheet(&exh, "ClassJobCategory", config.world.language())
            .unwrap();

        game_data
    }

    /// Gets the starting city-state from a given class/job id.
    pub fn get_citystate(&mut self, classjob_id: u16) -> Option<u8> {
        Some(self.classjob_sheet.row(classjob_id as u32)?.StartingTown)
    }

    pub fn get_tribe(&mut self, tribe_id: u8) -> Option<TribeRow> {
        self.tribe_sheet.row(tribe_id as u32)
    }

    /// Gets various information from the Item sheet.
    pub fn get_item_info(&mut self, query: ItemInfoQuery) -> Option<ItemRow> {
        let mut result = None;
        match query {
            ItemInfoQuery::ById(ref query_item_id) => {
                if let Some(row) = self.item_sheet.row(*query_item_id) {
                    result = Some((row, *query_item_id));
                }
            }

            ItemInfoQuery::ByName(ref query_item_name) => {
                for (id, row) in self.item_sheet.into_iter().flatten_subrows() {
                    if row
                        .Name
                        .to_string() // Item names do not use SeString features
                        .to_lowercase()
                        .contains(&query_item_name.to_lowercase())
                    {
                        result = Some((row.clone(), id));
                        break;
                    }
                }
            }
        }

        // Key items (quest items like Making a Name's Peculiar Herbs) aren't in the Item sheet.
        if result.is_none() {
            let event_item = match &query {
                ItemInfoQuery::ById(id) => self.event_item_sheet.row(*id).map(|row| (*id, row)),
                ItemInfoQuery::ByName(name) => {
                    let name = name.to_lowercase();
                    self.event_item_sheet
                        .into_iter()
                        .flatten_subrows()
                        .find(|(_, row)| {
                            let row_name = row.Name.to_string().to_lowercase();
                            !row_name.is_empty() && row_name.contains(&name)
                        })
                        .map(|(id, row)| (id, row.clone()))
                }
            };
            if let Some((id, event_item)) = event_item {
                return Some(ItemRow {
                    id,
                    name: event_item.Name.to_string(),
                    stack_size: (event_item.StackSize as u32).max(1),
                    ..Default::default()
                });
            }
        }

        if let Some((matched_row, item_id)) = result {
            let item_info = ItemRow {
                id: item_id,
                name: matched_row.Name.to_string(), // Item names do not use SeString features
                price_mid: matched_row.PriceMid,
                price_low: matched_row.PriceLow,
                equip_category: EquipSlotCategory::from_repr(matched_row.EquipSlotCategory)
                    .unwrap_or_default(),
                primary_model_id: matched_row.ModelMain,
                sub_model_id: matched_row.ModelSub,
                stack_size: matched_row.StackSize,
                item_level: matched_row.LevelItem,
                classjob_category: matched_row.ClassJobCategory,
                base_param_ids: matched_row.BaseParam,
                base_param_values: matched_row.BaseParamValue,
                defense: matched_row.DefensePhys,
                magic_defense: matched_row.DefenseMag,
                damage_phys: matched_row.DamagePhys,
                delay_ms: matched_row.Delayms,
                equip_restrictions: self
                    .get_equipslot_restrictions(matched_row.EquipSlotCategory)
                    .unwrap(),
            };

            return Some(item_info);
        }

        None
    }

    /// The quest a key item belongs to (its full quest id), if it's a key item tied to a quest.
    pub fn get_key_item_quest(&self, item_id: u32) -> Option<u32> {
        self.event_item_sheet
            .row(item_id)
            .map(|row| row.Quest)
            .filter(|quest| *quest != 0)
    }

    /// An enemy's name in English (lowercase, like "wharf rat"), from its BNpcName id.
    /// The hunting log of a classjob (3 for Marauder), from ClassJob's MonsterNote column.
    /// That column counts from 0 (-1 for classjobs without one), while MonsterNote rows start at
    /// 10001 for the first one, so the retail ids (30001 for Marauder) are (MonsterNote + 1) * 10000 + n.
    pub fn get_hunting_log_category(&self, classjob_id: u8) -> Option<u32> {
        let monster_note = self.classjob_sheet.row(classjob_id as u32)?.MonsterNote;
        (monster_note >= 0).then(|| monster_note as u32 + 1)
    }

    /// A hunting log entry (MonsterNote row like 30002): its EXP reward and up to 4 targets, each as
    /// (BNpcName id, kills needed).
    pub fn get_hunting_log_entry(&self, id: u32) -> Option<crate::hunting_log::HuntingLogEntry> {
        let row = self.monster_note_sheet.row(id)?;
        let mut targets = [(0u32, 0u8); 4];
        for (i, target) in targets.iter_mut().enumerate() {
            let count = row.Count[i];
            let target_id = row.MonsterNoteTarget[i];
            if count == 0 || target_id == 0 {
                continue;
            }
            if let Some(target_row) = self.monster_note_target_sheet.row(target_id as u32) {
                *target = (target_row.BNpcName as u32, count);
            }
        }
        Some(crate::hunting_log::HuntingLogEntry {
            reward_exp: row.Reward,
            targets,
        })
    }

    pub fn get_bnpc_name_english(&self, name_id: u32) -> Option<String> {
        self.bnpc_name_sheet
            .row(name_id)
            .map(|row| row.Singular.to_string())
            .filter(|name| !name.is_empty())
    }

    /// Cast time in seconds of an EventAction (the interaction bar), if it exists.
    pub fn get_event_action_cast_time(&self, id: u32) -> Option<u8> {
        self.event_action_sheet.row(id).map(|row| row.CastTime)
    }

    /// Gets the primary model ID for a given item ID.
    pub fn get_primary_model_id(&mut self, item_id: u32) -> Option<u64> {
        if let Some(item_info) = self.get_item_info(ItemInfoQuery::ById(item_id)) {
            return Some(item_info.primary_model_id);
        }

        None
    }

    /// Gets the sub model ID for a given item ID.
    pub fn get_sub_model_id(&mut self, item_id: u32) -> Option<u64> {
        if let Some(item_info) = self.get_item_info(ItemInfoQuery::ById(item_id)) {
            // Only return an id if the item actually has a sub model.
            if item_info.sub_model_id != 0 {
                return Some(item_info.sub_model_id);
            }
        }

        None
    }

    /// Returns the pop range object id that's associated with the warp id
    pub fn get_warp(&mut self, warp_id: u32) -> Option<(u32, u16)> {
        let row = self.warp_sheet.row(warp_id)?;

        Some((row.PopRange, row.TerritoryType))
    }

    /// Returns the handler id for this warp's success condition.
    pub fn get_warp_default_talk_success(&mut self, warp_id: u32) -> Option<u32> {
        Some(self.warp_sheet.row(warp_id)?.ConditionSuccessEvent)
    }

    /// Returns the warp logic name (if any) for this Warp.
    pub fn get_warp_logic_name(&mut self, warp_id: u32) -> String {
        let row = self.warp_sheet.row(warp_id).unwrap();
        let warp_logic_row = self.warp_logic_sheet.row(row.WarpLogic as u32).unwrap();

        warp_logic_row.WarpName.to_string() // This shouldn't use SeString features
    }

    /// Returns the pop range and zone id from the Aetheryte or HousingAethernet sheet, whichever is applicable.
    pub fn get_aetheryte(&mut self, aetheryte_id: u32) -> Option<(u32, u16)> {
        if aetheryte_id < HousingAethernetSheet::STARTING_ROW {
            let row = self.aetheryte_sheet.row(aetheryte_id)?;

            // Pick a random pop range to stop people from spawning in the same position
            let locations: Vec<u32> = row
                .Level
                .to_vec()
                .iter()
                .filter(|x| **x != 0)
                .copied()
                .collect();
            let pop_range_id = fastrand::choice(locations).unwrap();
            let zone_id = row.Territory;

            Some((pop_range_id, zone_id))
        } else {
            let row = self.housing_aethernet_sheet.row(aetheryte_id)?;

            // Note that the HousingAethernet sheet's Level column isn't an array.
            let pop_range_id = row.Level;
            let zone_id = row.TerritoryType;

            Some((pop_range_id, zone_id))
        }
    }

    pub fn get_aetheryte_division(&mut self, aetheryte_id: u32) -> WardDivision {
        if let Some(row) = self.housing_aethernet_sheet.row(aetheryte_id)
            && row.Order >= 8
        {
            // For now at least, all subdivision aetherytes have a value of 8 or higher.
            WardDivision::SubDivision
        } else {
            WardDivision::MainDivision
        }
    }

    /// Checks if it's a big Aetheryte (true) or just a shard (false.)
    pub fn is_aetheryte(&mut self, aetheryte_id: u32) -> bool {
        self.aetheryte_sheet.row(aetheryte_id).unwrap().IsAetheryte
    }

    /// Retrieves a zone's internal name, place name or parent region name.
    pub fn get_territory_name(&mut self, zone_id: u32, which: TerritoryNameKind) -> Option<String> {
        let row = self.territory_type_sheet.row(zone_id)?;

        let offset = match which {
            TerritoryNameKind::Internal => {
                return Some(row.Name.to_string()); // This shouldn't use use SeString features
            }
            TerritoryNameKind::Region => row.PlaceNameRegion,
            TerritoryNameKind::Place => row.PlaceName,
        };

        let row = self.place_name_sheet.row(offset as u32)?;
        Some(row.Name.to_string()) // This shouldn't use use SeString features
    }

    // Returns information on what item slots, if any, this equipslot configuration blocks.
    // For example, a two-handed weapon (MainHand = 1, OffHand = -1) will always block an off-hand from being equipped.
    fn get_equipslot_restrictions(&mut self, equipslot_id: u8) -> Option<ItemEquipRestrictions> {
        let row = self.equip_slot_category_sheet.row(equipslot_id as u32)?;

        Some(ItemEquipRestrictions {
            main_hand: row.MainHand,
            off_hand: row.OffHand,
            head: row.Head,
            body: row.Body,
            hands: row.Gloves,
            legs: row.Legs,
            feet: row.Feet,
        })
    }

    /// Returns the cast time in milliseconds.
    pub fn get_casttime(&mut self, action_id: u32) -> Option<(ActionCategory, u32)> {
        let row = self.action_sheet.row(action_id)?;

        Some((
            ActionCategory::from_repr(row.ActionCategory)?,
            row.Cast100ms as u32 * 100,
        ))
    }

    /// Calculates the current weather at the current time
    pub fn get_weather_rate(&mut self, weather_rate_id: u32) -> Option<i32> {
        let row = self.weather_rate_sheet.row(weather_rate_id)?;

        // sum up the rates
        let mut rates = row.Rate;
        let mut sum = 0;
        for rate in &mut rates {
            sum += *rate;
            *rate = sum;
        }

        let target = Self::calculate_target();
        let weather_and_rates: Vec<(i32, i32)> = row
            .Weather
            .iter()
            .cloned()
            .zip(rates)
            .map(|(x, y)| (x, y as i32))
            .filter(|x| x.0 > 0) // don't take into account invalid weather ids
            .collect();

        Some(
            weather_and_rates
                .iter()
                .filter(|(_, rate)| target <= *rate)
                .take(1)
                .collect::<Vec<&(i32, i32)>>()
                .first()?
                .0,
        )
    }

    /// Calculate target window for weather calculations
    fn calculate_target() -> i32 {
        let unix_seconds = timestamp_secs();
        let eorzean_hours = f32::floor(unix_seconds as f32 / 175.0) as u32;
        let eorzean_days = f32::floor(eorzean_hours as f32 / 24.0) as u32;

        let time_chunk = (eorzean_hours % 24) - (eorzean_hours % 8);
        let time_chunk = (time_chunk + 8) % 24;
        let calc_base = (eorzean_days * 100) + time_chunk;

        let step1 = (calc_base << 0xB) ^ calc_base;
        let step2 = (step1 >> 8) ^ step1;

        (step2 % 100) as i32
    }

    /// Gets the current weather for the given zone id
    pub fn get_weather(&mut self, zone_id: u32) -> Option<i32> {
        let row = self.territory_type_sheet.row(zone_id)?;

        let weather_rate_id = row.WeatherRate;
        self.get_weather_rate(weather_rate_id as u32)
    }

    /// Gets the array index used in EXP & levels.
    pub fn get_exp_array_index(&self, classjob_id: u16) -> Option<i8> {
        self.classjob_exp_indexes
            .get(classjob_id as usize)
            .copied()
            .filter(|x| *x != -1)
    }

    /// Gets the primary stat for a given class.
    pub fn get_job_primary_stat(&mut self, classjob_id: u16) -> Option<u8> {
        Some(self.classjob_sheet.row(classjob_id as u32)?.PrimaryStat)
    }

    /// Gets the item and its cost from the specified shop.
    pub fn get_gilshop_item(&mut self, gilshop_id: u32, index: u16) -> Option<ItemRow> {
        let row = self.gil_shop_item_sheet.subrow(gilshop_id, index)?;
        let item_id = row.Item;

        self.get_item_info(ItemInfoQuery::ById(item_id as u32))
    }

    /// Gets the item and its cost from the specified SpecialShop.
    pub fn get_specialshop_item(&mut self, gilshop_id: u32, index: u16) -> Option<ItemRow> {
        let row = self.special_shop_sheet.row(gilshop_id)?;
        let item_id = row.Item[index as usize].Item[0]; // TODO: why are there two items?

        self.get_item_info(ItemInfoQuery::ById(item_id as u32))
    }

    /// Gets the zone id for the given ContentFinderCondition ID.
    pub fn find_zone_for_content(&mut self, content_id: u16) -> Option<u16> {
        Some(
            self.content_finder_condition_sheet
                .row(content_id as u32)?
                .TerritoryType,
        )
    }

    /// Grabs needed BattleNPC information such as their model id and more.
    pub fn find_bnpc(
        &mut self,
        id: u32,
    ) -> Option<(u16, u8, ARealmRebornCustomizeData, u8, u16, u16)> {
        let bnpc_row = self.bnpc_base_sheet.row(id)?;
        let model_row_id = bnpc_row.ModelChara;
        let customize_row_id = bnpc_row.BNpcCustomize;
        let customize_row = self.bnpc_customize_sheet.row(customize_row_id as u32)?;

        let customize = ARealmRebornCustomizeData {
            race: Race::from_repr(customize_row.Race).unwrap(),
            gender: Gender::from_repr(customize_row.Gender).unwrap(),
            age: customize_row.BodyType,
            height: customize_row.Height,
            tribe: Tribe::from_repr(customize_row.Tribe).unwrap(),
            face: customize_row.Face,
            hair: customize_row.HairStyle,
            enable_highlights: customize_row.HairHighlight == 1,
            skin_tone: customize_row.SkinColor,
            right_eye_color: customize_row.EyeColor,
            hair_tone: customize_row.HairColor,
            highlights: customize_row.HairHighlightColor,
            facial_features: customize_row.FacialFeature,
            facial_feature_color: customize_row.FacialFeatureColor,
            eyebrows: customize_row.Eyebrows,
            left_eye_color: customize_row.EyeHeterochromia,
            eyes: customize_row.EyeShape,
            nose: customize_row.Nose,
            jaw: customize_row.Jaw,
            mouth: customize_row.Mouth,
            lips_tone_fur_pattern: customize_row.LipColor,
            race_feature_size: customize_row.BustOrTone1,
            race_feature_type: customize_row.ExtraFeature1,
            bust: customize_row.ExtraFeature2OrBust,
            face_paint: customize_row.FacePaint,
            face_paint_color: customize_row.FacePaintColor,
        };

        Some((
            model_row_id,
            bnpc_row.Battalion,
            customize,
            bnpc_row.Rank,
            bnpc_row.NpcEquip,
            bnpc_row.Behavior,
        ))
    }

    /// Grabs needed EventNpc information such as their name, model id and more.
    pub fn find_enpc(&mut self, id: u32) -> Option<(u16, ARealmRebornCustomizeData, u16, u16)> {
        let row = self.enpc_base_sheet.row(id)?;
        let model_row_id = row.ModelChara;

        let customize = ARealmRebornCustomizeData {
            race: Race::from_repr(row.Race).unwrap(),
            gender: Gender::from_repr(row.Gender).unwrap(),
            age: row.BodyType,
            height: row.Height,
            tribe: Tribe::from_repr(row.Tribe).unwrap(),
            face: row.Face,
            hair: row.HairStyle,
            enable_highlights: row.HairHighlight == 1,
            skin_tone: row.SkinColor,
            right_eye_color: row.EyeColor,
            hair_tone: row.HairColor,
            highlights: row.HairHighlightColor,
            facial_features: row.FacialFeature,
            facial_feature_color: row.FacialFeatureColor,
            eyebrows: row.Eyebrows,
            left_eye_color: row.EyeHeterochromia,
            eyes: row.EyeShape,
            nose: row.Nose,
            jaw: row.Jaw,
            mouth: row.Mouth,
            lips_tone_fur_pattern: row.LipColor,
            race_feature_size: row.BustOrTone1,
            race_feature_type: row.ExtraFeature1,
            bust: row.ExtraFeature2OrBust,
            face_paint: row.FacePaint,
            face_paint_color: row.FacePaintColor,
        };

        Some((model_row_id, customize, row.NpcEquip, row.Behavior))
    }

    /// Gets the content type for the given InstanceContent.
    pub fn find_type_for_content(&mut self, content_id: u16) -> Option<InstanceContentType> {
        InstanceContentType::from_repr(
            self.instance_content_sheet
                .row(content_id as u32)?
                .InstanceContentType,
        )
    }

    /// Gets the order of the mount.
    pub fn find_mount_order(&mut self, mount_id: u32) -> Option<i16> {
        Some(self.mount_sheet.row(mount_id)?.Order)
    }

    /// Gets the Item ID of the Orchestrion Roll.
    pub fn find_orchestrion_item_id(&mut self, orchestrion_id: u32) -> Option<u32> {
        for (id, row) in self.item_sheet.into_iter().flatten_subrows() {
            // If filter_group is 32, then this item is an Orchestrion Roll...
            if row.FilterGroup != 32 {
                continue;
            }

            if row.AdditionalData == orchestrion_id {
                return Some(id);
            }
        }

        None
    }

    /// Gets the Set/Zone of the Aether Current
    pub fn find_aether_current_set(&mut self, aether_current_id: i32) -> Option<u32> {
        // Start searching for Zone ID
        for (id, row) in self
            .aether_current_comp_flg_set_sheet
            .into_iter()
            .flatten_subrows()
        {
            let aether_currents = row.AetherCurrents;
            if aether_currents.contains(&aether_current_id) {
                return Some(id);
            }
        }

        None
    }

    /// Gets the Aether Currents needed for a zone.
    pub fn get_aether_currents_from_zone(
        &mut self,
        aether_current_comp_flg_set_id: u32,
    ) -> Option<Vec<i32>> {
        Some(
            self.aether_current_comp_flg_set_sheet
                .row(aether_current_comp_flg_set_id)?
                .AetherCurrents
                .to_vec(),
        )
    }

    pub fn get_screenimage_from_aether_current_comp_flg_set(
        &mut self,
        aether_current_comp_flg_set_id: u32,
    ) -> Option<u32> {
        let aether_current_comp_flg_set_to_screenimage =
            get_aether_current_comp_flg_set_to_screenimage();

        Some(aether_current_comp_flg_set_to_screenimage[&aether_current_comp_flg_set_id])
    }

    /// Returns the internal script name for this CustomTalk event.
    pub fn get_custom_talk_name(&mut self, custom_talk_id: u32) -> String {
        self.custom_talk_sheet
            .row(custom_talk_id)
            .unwrap()
            .Name
            .to_string() // This shouldn't use use SeString features
    }

    /// Returns the internal script name for this Opening event.
    pub fn get_opening_name(&mut self, opening_id: u32) -> String {
        self.opening_sheet.row(opening_id).unwrap().Name.to_string() // This shouldn't use use SeString features
    }

    /// Returns data useful for performing item actions.
    pub fn lookup_item_action_data(&mut self, item_id: u32) -> Option<(u16, [u16; 9], u32)> {
        if let Some(row) = self.item_sheet.row(item_id) {
            let additional_data = row.AdditionalData;

            let item_action_row = self.item_action_sheet.row(row.ItemAction as u32)?;

            return Some((
                item_action_row.Action,
                item_action_row.Data,
                additional_data,
            ));
        }

        None
    }

    /// Returns the target event for a given PreHandler event.
    pub fn get_pre_handler_target(&mut self, pre_handler_id: u32) -> Option<u32> {
        Some(self.pre_handler_sheet.row(pre_handler_id)?.Target)
    }

    /// Returns a list of SwitchTalkRows for a given id.
    pub fn get_switch_talk_subrows(
        &mut self,
        switch_talk_id: u32,
    ) -> Vec<(u16, SwitchTalkVariationRow)> {
        let subrows = self
            .switch_talk_sheet
            .into_iter()
            .filter(|(row_id, _)| switch_talk_id == *row_id)
            .take(1)
            .next();
        subrows.map(|(_, subrows)| subrows).unwrap_or_default()
    }

    /// Returns the target Transform Row ID for a given selected NPC. (Only applicable to the Halloween Transform NPC.)
    pub fn get_halloween_npc_transform(&mut self, npc_id: u32) -> Option<u16> {
        Some(self.halloween_npc_select_sheet.row(npc_id)?.Transformation)
    }

    /// Returns the internal script name for this Quest event.
    pub fn get_quest_name(&mut self, quest_id: u32) -> String {
        self.quest_sheet.row(quest_id).unwrap().Id.to_string() // This shouldn't use use SeString features
    }

    /// Returns the target event of a TopicSelect event.
    pub fn get_topic_select_target(
        &mut self,
        topic_select_id: u32,
        selected_index: usize,
    ) -> Option<u32> {
        Some(self.topic_select_sheet.row(topic_select_id)?.Shop[selected_index])
    }

    /// Returns the rewards for this Quest, EXP and Gil respectively.
    pub fn get_quest_rewards(&mut self, quest_id: u32) -> (u16, u32) {
        let row = self.quest_sheet.row(quest_id).unwrap();

        (row.ExpFactor, row.GilReward)
    }

    /// Returns the item rewards for this quest as (item id, quantity) pairs: every fixed reward, plus the
    /// optional reward the player picked (if the quest has any).
    pub fn get_quest_item_rewards(
        &mut self,
        quest_id: u32,
        optional_choice: Option<usize>,
    ) -> Vec<(u32, u32)> {
        let Some(row) = self.quest_sheet.row(quest_id) else {
            return Vec::new();
        };

        let mut rewards: Vec<(u32, u32)> = row
            .Reward
            .iter()
            .zip(row.ItemCountReward.iter())
            .filter(|(item_id, count)| **item_id != 0 && **count != 0)
            .map(|(item_id, count)| (*item_id, *count as u32))
            .collect();

        if let Some(choice) = optional_choice
            && let Some(item_id) = row.OptionalItemReward.get(choice)
            && *item_id != 0
        {
            let count = row
                .OptionalItemCountReward
                .get(choice)
                .copied()
                .unwrap_or(1);
            rewards.push((*item_id, count.max(1) as u32));
        }

        rewards
    }

    /// Returns the crystals (shards, crystals, clusters) a quest rewards, as (item id, count).
    /// The Quest sheet keeps them apart from the other items.
    pub fn get_quest_crystal_rewards(&mut self, quest_id: u32) -> Vec<(u32, u32)> {
        let Some(row) = self.quest_sheet.row(quest_id) else {
            return Vec::new();
        };

        row.ItemCatalyst
            .iter()
            .zip(row.ItemCountCatalyst.iter())
            .filter(|(item_id, count)| **item_id != 0 && **count != 0)
            .map(|(item_id, count)| (*item_id as u32, *count as u32))
            .collect()
    }

    /// Returns the max EXP or the exp "needed to grow" for a given level.
    pub fn get_max_exp(&mut self, level: u32) -> i32 {
        self.param_grow_sheet.row(level).unwrap().ExpToNext
    }

    /// Gets the short name for a given content finder condition.
    pub fn get_content_short_name(&mut self, content_finder_row_id: u16) -> Option<String> {
        Some(
            self.content_finder_condition_sheet
                .row(content_finder_row_id as u32)?
                .ShortCode
                .to_string(),
        ) // This shouldn't use use SeString features
    }

    /// Returns the DefaultTalk for a given FateShop and index.
    pub fn get_fate_default_talk(&mut self, fate_shop_id: u32, index: u8) -> u32 {
        self.fate_shop_sheet.row(fate_shop_id).unwrap().DefaultTalk[index as usize]
    }

    /// Returns the SpecialShop for a given FateShop and rank.
    pub fn get_fate_special_shop(&mut self, fate_shop_id: u32, index: u8) -> u32 {
        self.fate_shop_sheet.row(fate_shop_id).unwrap().SpecialShop[index as usize]
    }

    /// Returns the pop type for this EObj.
    pub fn get_eobj_extra_data(&mut self, eobj_id: u32) -> (u8, bool) {
        let row = self.eobj_sheet.row(eobj_id).unwrap();

        (row.PopType, row.Targetable)
    }

    /// Returns the InstanceContent for a given ContentFinderCondition id.
    pub fn find_content_for_content_finder_id(
        &mut self,
        content_finder_row_id: u16,
    ) -> Option<u16> {
        Some(
            self.content_finder_condition_sheet
                .row(content_finder_row_id as u32)?
                .Content,
        )
    }

    /// Checks if the duty recorder is allowed for this content.
    pub fn is_duty_recorder_allowed(&mut self, content_finder_row_id: u16) -> bool {
        self.content_finder_condition_sheet
            .row(content_finder_row_id as u32)
            .unwrap()
            .DutyRecorderAllowed
    }

    /// Returns the time limit in minutes for a given InstanceContent id.
    pub fn find_content_time_limit(&mut self, instance_content_id: u16) -> Option<u16> {
        Some(
            self.instance_content_sheet
                .row(instance_content_id as u32)?
                .TimeLimitmin,
        )
    }

    /// Returns information about a specific GimmickRect.
    pub fn get_gimmick_rect_info(&mut self, gimmick_rect_id: u32) -> Option<GimmickRectRow> {
        self.gimmick_rect_sheet.row(gimmick_rect_id)
    }

    /// Returns information about a specific GimmickRect based on the layout id.
    pub fn lookup_gimmick_rect(&mut self, layout_id: u32) -> Option<GimmickRectRow> {
        self.gimmick_rect_sheet
            .row(*self.gimmick_rect_lookup.get(&layout_id)?)
    }

    /// Returns the data associated with this EObj.
    pub fn get_eobj_data(&mut self, eobj_id: u32) -> HandlerId {
        HandlerId(self.eobj_sheet.row(eobj_id).unwrap().Data)
    }

    /// Returns the Map column value on the TerritoryType sheet. Used for revealing portions of ingame maps.
    pub fn get_territory_info_map_data(&mut self, zone_id: u16) -> Option<u16> {
        Some(self.territory_type_sheet.row(zone_id.into())?.Map)
    }

    /// Returns the PlaceNameZone column value on the TerritoryType sheet. Used for determining if a zone is located in a certain region in the world.
    pub fn get_territory_placenamezone_data(&mut self, zone_id: u16) -> Option<u16> {
        Some(self.territory_type_sheet.row(zone_id.into())?.PlaceNameZone)
    }

    /// Returns the PlaceName column value on the TerritoryType sheet. Used for obtaining the row this zone uses on the PlaceName sheet.
    pub fn get_territory_placename_data(&mut self, zone_id: u16) -> Option<u16> {
        Some(self.territory_type_sheet.row(zone_id.into())?.PlaceName)
    }

    /// Returns the entrance ID for this content finder condition.
    pub fn get_content_entrance_id(&mut self, content_finder_id: u16) -> Option<u32> {
        let content_finder_row = self
            .content_finder_condition_sheet
            .row(content_finder_id as u32)?;
        let instance_content_row = self
            .instance_content_sheet
            .row(content_finder_row.Content as u32)?;

        Some(instance_content_row.LGBEventRange)
    }

    /// Returns the list of applicable classjob IDs based on the ClassJobCategory.
    pub fn get_applicable_classjobs(&mut self, classjob_category_id: u16) -> Vec<u8> {
        let mut classjobs = Vec::new();
        let row = self
            .classjob_category_sheet
            .row(classjob_category_id as u32)
            .unwrap();

        let applicable_classes = &row.columns[1..]; // First column is the label e.g. "Disciple of War"
        for (i, applicable) in applicable_classes.iter().enumerate() {
            if applicable.into_bool().copied().unwrap_or_default() {
                classjobs.push(i as u8);
            }
        }

        classjobs
    }

    /// Gets the soul crystal item ID for the classjob, if applicable.
    pub fn get_soul_crystal_item_id(&mut self, classjob_id: u16) -> Option<u32> {
        Some(self.classjob_sheet.row(classjob_id as u32)?.ItemSoulCrystal).filter(|x| *x != 0)
    }

    /// Gets the starting level for the classjob.
    pub fn get_starting_level(&mut self, classjob_id: u16) -> Option<u8> {
        Some(self.classjob_sheet.row(classjob_id as u32)?.StartingLevel)
    }

    /// Returns the ParamGrow for this level.
    pub fn get_param_grow(&mut self, level: u32) -> Option<ParamGrowRow> {
        self.param_grow_sheet.row(level)
    }

    /// Returns the ParamGrow for this level.
    pub fn get_class_job_modifiers(&mut self, classjob_id: u32) -> Option<Modifiers> {
        let row = self.classjob_sheet.row(classjob_id)?;

        Some(Modifiers {
            hp: row.ModifierHitPoints,
            mp: row.ModifierManaPoints,
            strength: row.ModifierStrength,
            vitality: row.ModifierVitality,
            dexterity: row.ModifierDexterity,
            intelligence: row.ModifierIntelligence,
            mind: row.ModifierMind,
            piety: row.ModifierPiety,
        })
    }

    /// Whether this classjob is a tank (its Role is 1).
    pub fn is_tank_class_job(&mut self, classjob_id: u32) -> bool {
        self.classjob_sheet
            .row(classjob_id)
            .is_some_and(|row| row.Role == 1)
    }

    /// Gets the classjob ID associated with this soul crystal item ID.
    pub fn get_applicable_classjob(&mut self, soul_crystal_id: u32) -> Option<u32> {
        for (id, row) in self.classjob_sheet.into_iter().flatten_subrows() {
            if row.ItemSoulCrystal == soul_crystal_id {
                return Some(id);
            }
        }

        None
    }

    /// Returns the layout IDs for the map effects of this InstanceContent.
    pub fn get_map_effects(&mut self, content_id: u32) -> Option<Vec<i32>> {
        let instance_content_row = self.instance_content_sheet.row(content_id)?;
        let content_id = instance_content_row.ContentDirectorManagedSG;

        let subrows = self
            .content_director_managed_sg_sheet
            .into_iter()
            .find(|(row_id, _)| *row_id == content_id as u32)?;

        Some(subrows.1.iter().map(|(_, row)| row.LayoutId).collect())
    }

    /// Returns a list of variable name and value pairs for this Opening.
    pub fn get_opening_variables(&mut self, opening_id: u32) -> Vec<(String, u32)> {
        let row = self.opening_sheet.row(opening_id).unwrap();

        let mut translated_variables = Vec::new();
        for variable in row.Variables {
            let name = variable.Name;
            let value = variable.Value;

            if !name.is_empty() {
                translated_variables.push((name.to_string(), value));
            }
        }

        translated_variables
    }

    /// Returns a list of variable name and value pairs for this Quest.
    pub fn get_quest_variables(&mut self, quest_id: u32) -> Vec<(String, u32)> {
        let row = self.quest_sheet.row(quest_id).unwrap();

        let mut translated_variables = Vec::new();
        for variable in row.QuestParams {
            let name = variable.ScriptInstruction;
            let value = variable.ScriptArg;

            if !name.is_empty() {
                translated_variables.push((name.to_string(), value));
            }
        }

        translated_variables
    }

    /// Returns a list of variable name and value pairs for this CustomTalk.
    pub fn get_custom_talk_variables(&mut self, custom_talk_id: u32) -> Vec<(String, u32)> {
        let row = self.custom_talk_sheet.row(custom_talk_id).unwrap();

        let mut translated_variables = Vec::new();
        for variable in row.Script {
            let name = variable.ScriptInstruction;
            let value = variable.ScriptArg;

            if !name.is_empty() {
                translated_variables.push((name.to_string(), value));
            }
        }

        translated_variables
    }

    /// Tries to guess the latest items for the Fitting Shop.
    /// Since this is server-controlled, we will never know - but we can guess!
    pub fn get_latest_fittingshop_display_ids(&mut self) -> [u8; 8] {
        let mut display_id_set = HashSet::new();

        // Assuming row 1 is "Latest Trends".
        let subrows = self
            .fitting_shop_category_item_sheet
            .into_iter()
            .filter(|(row_id, _)| 1 == *row_id)
            .take(1)
            .next()
            .unwrap()
            .1;
        for (_, subrow) in subrows {
            // This is needed to weed out certain items that are invalid, but still in the Excel sheet.
            let item_id = subrow.Item;
            if item_id == 0 || (item_id < 1000000 && !self.is_item_valid(item_id as u32)) {
                continue;
            }

            display_id_set.insert(subrow.DisplayId);
        }

        // Sort so the highest display id is sent first.
        let mut display_id_vec: Vec<u8> = display_id_set.into_iter().collect();
        display_id_vec.resize(8, 0); // ensure we are at least eight items
        display_id_vec.sort();
        display_id_vec.reverse();

        let mut display_id_arr = [0u8; 8];
        display_id_arr.copy_from_slice(&display_id_vec);

        display_id_arr
    }

    /// Simple heurestic to determine if the Item is actually filled with useful/valid data.
    pub fn is_item_valid(&mut self, item_id: u32) -> bool {
        let Some(row) = self.item_sheet.row(item_id) else {
            return false;
        };

        !row.Singular.is_empty()
    }

    /// Returns a list of variable name and value pairs for all Aetherytes.
    pub fn get_aetheryte_variables(&mut self) -> Vec<(String, u32)> {
        let mut variables = Vec::new();
        for (_, row) in self
            .aetheryte_system_define_sheet
            .into_iter()
            .flatten_subrows()
        {
            let name = row.Text;
            let value = row.DefineValue;

            if !name.is_empty() {
                variables.push((name.to_string(), value));
            }
        }

        variables
    }

    /// Returns the base id, level and count for a GatheringPoint.
    pub fn get_gathering_point(&mut self, id: u32) -> (i32, u8, u8, [u16; 2], u8) {
        let row = self.gathering_point_sheet.row(id).unwrap();

        let base_id = row.GatheringPointBase;
        let base_row = self.gathering_point_base_sheet.row(base_id as u32).unwrap();

        (
            base_id,
            base_row.GatheringLevel,
            row.Count,
            row.GatheringPointBonus,
            row.Type,
        )
    }

    /// Returns the item list for a gathering point.
    pub fn get_gathering_point_items(&mut self, id: u32) -> [GatheringPointItem; 8] {
        let row = self.gathering_point_sheet.row(id).unwrap();

        let base_id = row.GatheringPointBase;
        let base_row = self.gathering_point_base_sheet.row(base_id as u32).unwrap();

        let mut new_items = [GatheringPointItem::default(); 8];
        for (i, new_item) in new_items.iter_mut().enumerate() {
            let row = self
                .gathering_item_sheet
                .row(base_row.Item[i] as u32)
                .unwrap();

            *new_item = GatheringPointItem {
                gathering_id: base_row.Item[i],
                item_id: row.Item,
                level: self
                    .gathering_item_level_convert_table_sheet
                    .row(row.GatheringItemLevel as u32)
                    .unwrap()
                    .GatheringItemLevel,
                hidden: row.IsHidden,
            };
        }

        new_items
    }

    /// Returns the ClassJobCategory for this item.
    pub fn get_item_classjobcategory(&mut self, item_id: u32) -> u8 {
        self.item_sheet.row(item_id).unwrap().ClassJobCategory
    }

    /// Returns a Recipe.
    pub fn get_recipe(&mut self, id: u32) -> Recipe {
        let row = self.recipe_sheet.row(id).unwrap();

        Recipe {
            id,
            item_id: row.ItemResult,
        }
    }

    /// Returns a CraftAction's animation start/end.
    pub fn get_craft_action_animations(&mut self, id: u32) -> (u16, u16) {
        let row = self.craft_action_sheet.row(id).unwrap();

        (row.AnimationStart, row.AnimationEnd)
    }

    /// Returns a list of priorities for each online status.
    pub fn online_status_priorities(&mut self) -> Vec<u8> {
        self.online_status_sheet
            .into_iter()
            .flatten_subrows()
            .map(|(_, x)| x.Priority)
            .collect()
    }

    /// Returns the synced level for this content.
    pub fn find_content_synced_level(&mut self, content_finder_row_id: u16) -> Option<u8> {
        Some(
            self.content_finder_condition_sheet
                .row(content_finder_row_id as u32)?
                .ClassJobLevelSync,
        )
        .filter(|x| *x != 0)
    }

    /// Returns the attributes for a given item level;
    pub fn get_item_level_attributes(&mut self, item_level: u16) -> [u16; 6] {
        let row = self.item_level_sheet.row(item_level as u32).unwrap();

        [
            row.Strength,
            row.Dexterity,
            row.Vitality,
            row.Intelligence,
            row.Mind,
            row.Piety,
        ]
    }

    /// The action's recast time in milliseconds (before skill/spell speed), or 0 if unknown.
    pub fn get_action_recast_ms(&mut self, id: u32) -> u32 {
        self.action_sheet
            .row(id)
            .map(|row| row.Recast100ms as u32 * 100)
            .unwrap_or_default()
    }

    pub fn get_action_cooldown_group(&mut self, id: u32) -> u8 {
        self.action_sheet.row(id).unwrap().CooldownGroup
    }

    /// Tells us if this item belongs to the Seasonal Miscellany or Miscellany categories.
    pub fn item_is_misc(&mut self, id: u32) -> bool {
        let Some(row) = self.item_sheet.row(id) else {
            return false;
        };

        let is_seasonal_misc = row.ItemUICategory == 85;
        let is_misc = row.ItemUICategory == 61;

        is_seasonal_misc || is_misc
    }

    /// Returns the emote mode (if any), really only relevant for persistent/loopable emotes.
    pub fn get_emote_mode(&mut self, emote_id: u32) -> Option<u8> {
        Some(self.emote_sheet.row(emote_id)?.EmoteMode).filter(|x| *x != 0)
    }

    pub fn get_mount_id_from_name(&mut self, mount_name: String) -> Option<u16> {
        for (id, row) in self.mount_sheet.into_iter().flatten_subrows() {
            if row
                .Singular
                .to_string() // This shouldn't use use SeString features
                .to_lowercase()
                .contains(&mount_name.to_lowercase())
            {
                return Some(id as u16);
            }
        }

        None
    }

    /// Returns the list of battalions that should be considered an enemy to this battalion.
    pub fn get_battalion_enemies(&mut self, battalion_id: u32) -> Vec<bool> {
        self.battalion_sheet
            .row(battalion_id)
            .unwrap()
            .IsEnemyTo
            .to_vec()
    }

    /// Returns a ContentFinderCondition for a given roulette.
    pub fn pick_roulette_duty(&mut self, roulette: Roulette) -> u32 {
        let rows: Vec<u32> = self
            .content_finder_condition_sheet
            .into_iter()
            .flatten_subrows()
            .filter(|(_, row)| match roulette {
                Roulette::Leveling => row.LevelingRoulette,
                Roulette::HighLevel => row.HighLevelRoulette,
                Roulette::MSQ => row.MSQRoulette,
                Roulette::GuildHest => row.GuildHestRoulette,
                Roulette::Expert => row.ExpertRoulette,
                Roulette::Trial => row.TrialRoulette,
                Roulette::DailyFrontline => row.DailyFrontlineChallenge,
                Roulette::LevelCap => row.LevelCapRoulette,
                Roulette::Mentor => row.MentorRoulette,
                Roulette::Alliance => row.AllianceRoulette,
                Roulette::NormalRaid => row.NormalRaidRoulette,
                Roulette::CrystallineConflictCasual => row.CrystallineConflictCasualRoulette,
                Roulette::CrystallineConflictRanked => row.CrystallineConflictRankedRoulette,
            })
            .map(|(id, _)| id)
            .collect();

        fastrand::choice(rows).unwrap()
    }

    /// Returns the name ID for a given NpcYell.
    pub fn get_npc_yell_name_id(&mut self, npc_yell_id: u32) -> Option<u32> {
        Some(self.npc_yell_sheet.row(npc_yell_id)?.Name)
    }

    /// Returns the land sets in a housing district.
    pub fn get_land_sets(&mut self, housing_id: u32) -> Option<Vec<LandSetElement>> {
        Some(
            self.housing_land_set_sheet
                .row(housing_id)?
                .LandSet
                .to_vec(),
        )
    }

    /// Returns the price of a given plot in a housing district.
    pub fn get_plot_price(&mut self, territory_type_id: u16, plot_index: u8) -> Option<u32> {
        let internal_row = internal_housing_row(territory_type_id)?;
        let land_sets = self.get_land_sets(internal_row)?;

        Some(land_sets[plot_index as usize].InitialPrice)
    }

    /// Returns a CommonSpawn with the NPC's equipment.
    pub fn get_npc_equip(&mut self, equip_id: u32) -> Option<CommonSpawn> {
        let row = self.npc_equip_sheet.row(equip_id)?;

        // TODO: support dyes
        Some(CommonSpawn {
            main_weapon_model: WeaponModelId::from(row.ModelMainHand),
            sec_weapon_model: WeaponModelId::from(row.ModelOffHand),
            models: [
                LegacyEquipmentModelId::from(row.ModelHead),
                LegacyEquipmentModelId::from(row.ModelBody),
                LegacyEquipmentModelId::from(row.ModelHands),
                LegacyEquipmentModelId::from(row.ModelLegs),
                LegacyEquipmentModelId::from(row.ModelFeet),
                LegacyEquipmentModelId::from(row.ModelEars),
                LegacyEquipmentModelId::from(row.ModelNeck),
                LegacyEquipmentModelId::from(row.ModelWrists),
                LegacyEquipmentModelId::from(row.ModelLeftRing),
                LegacyEquipmentModelId::from(row.ModelRightRing),
            ],
            glasses_ids: row.Glasses,
            ..Default::default()
        })
    }

    /// Returns a piece of furniture's catalog id from its item id. In this context, "catalog id" means the low 12 bits of the furniture's row number on the HousingFurniture/HousingYardObject sheet, which is what we send to the client when placing furniture.
    pub fn get_furniture_item_id(&mut self, item_id: u32) -> Option<u16> {
        // First, we need the item's AdditionalData column to point us to where we need to look on the HousingFurniture sheet.
        let row = self.item_sheet.row(item_id)?;
        let item_ui_category = row.ItemUICategory;

        // TODO: A better way to do this is checking if the link in AdditionalData leads to the HousingFurniture/HousingYardObject sheet or not.
        // In order: Furnishing, Outdoor Furnishing, Table, Tabletop, Wall-mounted, Rug
        let acceptable_ui_categories = [57, 76, 77, 78, 79, 80];
        let next_row = row.AdditionalData;

        // If the item is a piece of furniture, return the low 12 bits of the row number.
        if acceptable_ui_categories.contains(&item_ui_category) && next_row != 0 {
            return Some((next_row & 0x0FFF) as u16);
        }

        None
    }

    /// Returns the damage element of this action.
    pub fn get_action_damage_element(&mut self, id: u32) -> DamageElement {
        DamageElement::from_repr(self.action_sheet.row(id).unwrap().Aspect).unwrap()
    }

    /// Returns the id of the action this action comboes with.
    pub fn get_combo_action(&mut self, id: u32) -> u16 {
        self.action_sheet.row(id).unwrap().ActionCombo
    }

    /// Returns the ContentFinderCondition for a given IKDRoute.
    pub fn lookup_ikd_route_content(&mut self, id: u32) -> u32 {
        self.ikd_route_sheet.row(id).unwrap().Instance
    }

    /// Returns the IKDRoute's spots for a given ContentFinderCondition id.
    pub fn lookup_ikd_route_spots_via_content(&mut self, id: u32) -> Option<[u32; 3]> {
        self.ikd_route_sheet
            .into_iter()
            .flatten_subrows()
            .find(|x| x.1.Instance == id)
            .map(|x| x.1.Spot)
    }

    /// Returns the pop range ID for this public content, if one is defined.
    pub fn find_public_content_pop_range(&mut self, id: u32) -> Option<u32> {
        Some(self.public_content_sheet.row(id)?.LGBPopRange).filter(|x| *x != 0)
    }

    /// Returns the type of PublicContent this is.
    pub fn find_public_content_type(&mut self, id: u32) -> Option<PublicContentType> {
        PublicContentType::from_repr(self.public_content_sheet.row(id)?.Type)
    }

    /// Returns the max level for a FATE.
    pub fn get_fate_max_level(&mut self, id: u32) -> Option<u8> {
        Some(self.fate_sheet.row(id)?.ClassJobLevelMax)
    }

    /// Returns the max level for a FATE
    pub fn find_fate_by_event_range(&mut self, id: u32) -> Option<u32> {
        self.fate_event_range_lookup.get(&id).copied()
    }

    /// Returns the FateRule for a FATE.
    pub fn get_fate_rule(&mut self, id: u32) -> Option<FateRule> {
        FateRule::from_repr(self.fate_sheet.row(id)?.Rule)
    }

    /// Returns the list of ContentFinderCondition IDs in DawnContent.
    pub fn list_dawn_content_content_finder_conditions(&mut self) -> Vec<(u32, u32)> {
        self.dawn_content_sheet
            .into_iter()
            .flatten_subrows()
            .map(|x| (x.0, x.1.Content))
            .skip(1) // Don't consider the first empty row
            .collect()
    }

    /// Returns the ContentFinderCondition for this DawnContent.
    pub fn get_dawn_content_cfc_id(&mut self, id: u32) -> Option<u32> {
        Some(self.dawn_content_sheet.row(id)?.Content)
    }

    /// Returns the FateChain and special content information for this FATE.
    pub fn get_fate_chain_special(&mut self, id: u32) -> Option<(u32, bool)> {
        let row = self.fate_sheet.row(id)?;
        // TODO: Unknown8 seems to be a marker for special fates, despite there being another column for that?!
        Some((row.FATEChain, row.Unknown8))
    }

    /// Returns the FateProgressUI row for a given TerritoryType ID, if available.
    pub fn get_fate_progress_ui_row(&mut self, territorytype_id: i32) -> Option<u32> {
        self.fate_progress_ui_sheet
            .into_iter()
            .flatten_subrows()
            .find(|x| x.1.Location == territorytype_id)
            .map(|x| x.0)
    }

    /// Returns the maximum number of FATEs needed for this FateProgressUI row.
    pub fn get_fate_progress_maximum_count(&mut self, row: u32) -> Option<u8> {
        let row = self.fate_progress_ui_sheet.row(row)?;
        Some(row.ReqFatesToRank2 + row.ReqFatesToRank3 + row.ReqFatesToRank4)
    }

    /// Determines the current FATE rank based on the FateProgressUI row and number of FATEs completed.
    pub fn get_fate_rank(&mut self, row: u32, count: u8) -> Option<u8> {
        let row = self.fate_progress_ui_sheet.row(row)?;
        if count > row.ReqFatesToRank4 {
            return Some(4);
        }
        if count > row.ReqFatesToRank3 {
            return Some(3);
        }
        if count > row.ReqFatesToRank2 {
            return Some(2);
        }
        if count > 0 {
            return Some(1);
        }
        Some(0)
    }

    /// Returns the ContentFinderCondition for a given GoldSaucerContent.
    pub fn lookup_gold_saucer_content(&mut self, id: u32) -> u16 {
        self.gold_saucer_content_sheet
            .row(id)
            .unwrap()
            .ContentFinderCondition
    }

    /// Returns information about a GimmickAccessor.
    pub fn lookup_gimmick_accessor(
        &mut self,
        id: u32,
    ) -> Option<(GimmickAccessorType, u32, u32, u32)> {
        let row = self.gimmick_accessor_sheet.row(id)?;
        Some((
            GimmickAccessorType::from_repr(row.Param0)?, // TODO: Rename to Type upstream
            row.Param1,                                  // TODO: Rename to Param0
            row.Param2,                                  // TODO: Rename to Param1
            row.Type,                                    // TODO: Rename to Param2
        ))
    }

    /// Look up the requirements for a given Trait.
    pub fn get_trait_requirements(&mut self, id: u32) -> Option<(u8, u32)> {
        let row = self.trait_sheet.row(id)?;
        Some((row.Level, row.Quest))
    }

    /// Returns this GATE's information.
    pub fn get_gate(&mut self, id: u32) -> Option<GFATERow> {
        self.gfate_sheet.row(id)
    }

    /// Determines a suitable `InstanceQuery` from a given TerritoryType id.
    ///
    /// If it returns `None`, that means the zone is invalid and the player needs to be reset.
    pub fn determine_default_query(&self, territory_type_id: u16) -> Option<InstanceQuery> {
        let row = self.territory_type_sheet.row(territory_type_id.into())?;
        // Don't allow players to spawn back into dungeons for now.
        if row.ContentFinderCondition != 0 {
            return None;
        }

        let intended_use =
            TerritoryIntendedUse::from_repr(row.TerritoryIntendedUse).unwrap_or_default();

        // Don't allow players to spawn back into houses (this isn't allowed in retail anyway)
        // And also don't allow players to spawn back into housing wards, because we don't keep track of which ward were in while logged out yet.
        if intended_use == TerritoryIntendedUse::HousingOutdoor
            || intended_use == TerritoryIntendedUse::HousingIndoor
        {
            return None;
        }

        if is_private_area(intended_use) {
            Some(InstanceQuery::UniqueInstance)
        } else {
            Some(InstanceQuery::Public)
        }
    }

    /// Returns a tuple containing the exterior roof, walls, windows and door associated with a given housing permit item.
    pub fn get_housingpreset_exterior_details_from_permit(
        &self,
        housing_permit_item_id: u32,
    ) -> Option<(u16, u16, u16, u16)> {
        let permit_data = self.item_sheet.row(housing_permit_item_id)?;
        let housing_preset = self.housing_preset_sheet.row(permit_data.AdditionalData)?;
        let roof_id = self
            .item_sheet
            .row(housing_preset.ExteriorRoof as u32)?
            .AdditionalData;
        let walls_id = self
            .item_sheet
            .row(housing_preset.ExteriorWall as u32)?
            .AdditionalData;
        let window_id = self
            .item_sheet
            .row(housing_preset.ExteriorWindow as u32)?
            .AdditionalData;
        let door_id = self
            .item_sheet
            .row(housing_preset.ExteriorDoor as u32)?
            .AdditionalData;

        Some((
            roof_id as u16,
            walls_id as u16,
            window_id as u16,
            door_id as u16,
        ))
    }

    /// Returns a PlotSize associated with a given zone id and plot index.
    pub fn get_plot_size(&mut self, territory_type_id: u16, plot_index: u32) -> Option<PlotSize> {
        let land_sets = self.get_land_sets(internal_housing_row(territory_type_id)?)?;
        PlotSize::from_repr(land_sets[plot_index as usize].PlotSize)
    }

    /// Returns a zone id from a given housing style on the HousingRenovation sheet.
    pub fn get_housing_territory_from_housingrenovation(&self, style_id: i32) -> Option<u16> {
        let row = self.housing_renovation_sheet.row(style_id as u32)?;
        Some(row.Territory)
    }
}

impl mlua::UserData for GameData {
    fn add_methods<M: mlua::UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method_mut("get_pre_handler_target", |_, this, pre_handler_id: u32| {
            Ok(this.get_pre_handler_target(pre_handler_id))
        });
        methods.add_method_mut("get_halloween_npc_transform", |_, this, npc_id: u32| {
            Ok(this.get_halloween_npc_transform(npc_id))
        });
        methods.add_method_mut(
            "get_topic_select_target",
            |_, this, (topic_select_id, selected_topic): (u32, usize)| {
                Ok(this.get_topic_select_target(topic_select_id, selected_topic))
            },
        );
        methods.add_method_mut(
            "get_fate_default_talk",
            |_, this, (fate_shop_id, index): (u32, u8)| {
                Ok(this.get_fate_default_talk(fate_shop_id, index))
            },
        );
        methods.add_method_mut(
            "get_fate_special_shop",
            |_, this, (fate_shop_id, index): (u32, u8)| {
                Ok(this.get_fate_special_shop(fate_shop_id, index))
            },
        );
        methods.add_method_mut("lookup_ikd_route_content", |_, this, id: u32| {
            Ok(this.lookup_ikd_route_content(id))
        });
        methods.add_method_mut("lookup_gold_saucer_content", |_, this, id: u32| {
            Ok(this.lookup_gold_saucer_content(id))
        });
        methods.add_method_mut("get_warp_default_talk_success", |_, this, id: u32| {
            Ok(this.get_warp_default_talk_success(id))
        });
        methods.add_method_mut("get_warp_territory_type", |_, this, id: u32| {
            Ok(this.get_warp(id).map(|x| x.1))
        });
    }
}

/// Simple enum for GameData::get_territory_name
pub enum TerritoryNameKind {
    Internal,
    Region,
    Place,
}

/// Wrapper around SqPackResource to let us spy when it reads files
#[derive(Clone, Debug)]
struct SqPackResourceSpy {
    sqpack_resource: SqPackResource,
    output_directory: String,
}

impl SqPackResourceSpy {
    pub fn from(sqpack_resource: SqPackResource, output_directory: &str) -> Self {
        Self {
            sqpack_resource,
            output_directory: output_directory.to_string(),
        }
    }
}

impl Resource for SqPackResourceSpy {
    fn read(&mut self, path: &str) -> physis::Result<physis::ByteBuffer> {
        if let Ok(buffer) = self.sqpack_resource.read(path) {
            if !self.output_directory.is_empty() {
                let mut new_path = PathBuf::from(&self.output_directory);
                new_path.push(path.to_lowercase());

                if !std::fs::exists(&new_path).unwrap_or_default() {
                    // create directory if it doesn't exist'
                    let parent_directory = new_path.parent().unwrap();
                    if !std::fs::exists(parent_directory).unwrap_or_default() {
                        std::fs::create_dir_all(parent_directory)
                            .expect("Couldn't create directory for extraction?!");
                    }

                    std::fs::write(new_path, &buffer).expect("Couldn't extract file!!");
                }
            }

            return Ok(buffer);
        }

        Err(physis::Error::FileNotFound {
            path: path.to_string(),
        })
    }

    fn exists(&mut self, path: &str) -> bool {
        self.sqpack_resource.exists(path)
    }
}
