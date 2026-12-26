use async_trait::async_trait;

use crate::{
    Event, EventHandler, InstanceQuery, ZoneConnection,
    inventory::{CurrencyKind, CurrencyStorage},
    lua::LuaPlayer,
};
use kawari::{
    common::{
        ContainerType, CrestData, EstateType, HouseId, LandData, LandFlag, LogMessageType,
        ObjectId, ObjectTypeId, PlotState, SharedEstateFlag, internal_housing_row,
    },
    config::get_config,
    ipc::zone::{
        ActorControlCategory, AvailabilityType, InventoryActionAck, InventoryActionAckAction,
        ItemInfo, PlotAcquireInfo, PlotLottoBidType, PlotLottoResult, PurchaseType, SceneFlags,
        ServerZoneIpcData, ServerZoneIpcSegment, TenantType,
    },
};

/// For housing placard/signboard (a.k.a. CmnDefHousingSignboard_00135) events.
#[derive(Debug)]
pub struct PlacardEventHandler;

impl Default for PlacardEventHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl PlacardEventHandler {
    /// Displays an estate's profile, or an unowned plot's pricing and purchasing info.
    pub const SCENE_SHOW_MENU: u16 = 0;
    /// Displays "You have submitted a lottery result for plot {param 1}, ward {param 0}, <Housing ward name>. Your lottery number is {param 2}, Results will be available from {housing auction datetime, not controlled by scene params}."
    pub const SCENE_LOTTO_BID: u16 = 1;
    /// Displays "Unable to claim refund. You cannot carry any more gil."
    pub const SCENE_REFUND_FAILED: u16 = 2;

    // Scene return values that the client sends
    /// The player exits the placard menus without doing anything.
    pub const EXIT_MENU: i32 = 0;

    // First-come first-serve (FCFS) responses
    /// The player buys a plot for their free company during a FCFS period.
    pub const FCFS_FREECOMPANY: i32 = 1;
    /// The player buys a plot for themselves during a FCFS period.
    pub const FCFS_PRIVATE: i32 = 2;
    /// The player relocates their FC estate during a FCFS period.
    pub const FCFS_MOVE_FC: i32 = 3;
    /// The player reolocates their personal estate during a FCFS period.
    pub const FCFS_MOVE_PRIVATE: i32 = 4;

    // Lottery responses
    /// The player puts in a bid for their free company.
    pub const LOT_FREECOMPANY: i32 = 5;
    /// The player puts in a bid for a personal estate.
    pub const LOT_PRIVATE: i32 = 6;
    /// The player accepts the free company plot they won.
    pub const LOT_ACCEPT_FREECOMPANY: i32 = 7;
    /// The player accepts the personal plot they won.
    pub const LOT_ACCEPT_PRIVATE: i32 = 8;
    /// The player accepts the free company relocation they won.
    pub const LOT_MOVE_FREECOMPANY: i32 = 9;
    /// The player accepts the personal relocation they won.
    pub const LOT_MOVE_PRIVATE: i32 = 10;
    /// The player accepts a refund after failing to claim a previously won/moved plot. Maybe when an auto-demolition has occurred too?
    pub const ACCEPT_REFUND: i32 = 11;

    // ScreenImages to be displayed when the conditions are met
    // TODO: Add the relocation ScreenImage when needed
    /// Displayed when a plot has been acquired.
    pub const SCREENIMAGE_LAND_ACQUIRED: u32 = 152;

    pub fn new() -> Self {
        Self {}
    }
}

impl PlacardEventHandler {
    /// Returns the housing plot index associated with a given placard's ObjectId.
    fn get_plot_index_from_placard(
        &self,
        territory_type_id: u16,
        placard_id: ObjectId,
        connection: &mut ZoneConnection,
    ) -> Option<u8> {
        let mut game_data = connection.game_data.lock();
        let internal_row = internal_housing_row(territory_type_id)?;
        let land_sets = game_data.get_land_sets(internal_row)?;

        land_sets
            .iter()
            .position(|x| x.PlacardId == placard_id.0)
            .map(|index| index as u8)
    }

    /// Sends a given plot's PlotAcquireInfo, used to tell the client about the plot's current purchase status.
    async fn send_plotacquireinfo(
        &self,
        event: &Event,
        placard_id: ObjectTypeId,
        player: &LuaPlayer,
        connection: &mut ZoneConnection,
    ) {
        let placard_id = placard_id.object_id;

        let Some(plot_index) =
            self.get_plot_index_from_placard(player.zone_data.zone_id, placard_id, connection)
        else {
            tracing::warn!(
                "send_plotacquireinfo: Unable to get plot index for placard id {placard_id} in zone {}",
                player.zone_data.zone_id
            );
            connection
                .send_eventlogmessage(
                    Some(event.id),
                    LogMessageType::UnexpectedErrorOccurred,
                    None,
                )
                .await;
            return;
        };

        let ward_index = if let crate::InstanceQuery::Ward { ward } = player.zone_data.query {
            ward as u8
        } else {
            return;
        };

        let house_id = HouseId::from_plot_ids(
            player.zone_data.zone_id,
            ward_index,
            plot_index,
            get_config().world.world_id,
        );

        let house_info;
        let owns_personal;
        {
            let mut database = connection.database.lock();
            house_info = database.find_house(house_id);
            owns_personal = !database
                .find_owned_housing(connection.player_data.character.content_id as u64, false)
                .personal
                .is_empty();
        }

        // To reduce confusion we'll display that the lotto ends 1 minute in the future instead of February 2106, unless the player needs to claim their plot.
        use std::time::{SystemTime, UNIX_EPOCH};
        let phase_ends_at = (SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            + 60) as u32;

        // There are three situations for the PlotAcquireInfo:
        // The player doesn't own a personal estate and the plot is unowned, allowing them to bid on it.
        // The player owns the land and hasn't claimed it yet, allowing them to claim it.
        // The plot is owned and thus it's completely unavailable.
        let acquire_info = if !owns_personal && house_info.is_none() {
            PlotAcquireInfo {
                purchase_type: PurchaseType::Lottery,
                tenant_type: TenantType::Personal,
                availability_type: AvailabilityType::Available,
                bid_type: PlotLottoBidType::None,
                phase_ends_at,
                unk1: u32::MAX,
                unk2: u32::MAX,
                ..Default::default()
            }
        } else if let Some(house_info) = house_info
            && house_info.owner_id == connection.player_data.character.content_id
            && house_info.house_type == 0
        {
            PlotAcquireInfo {
                purchase_type: PurchaseType::Lottery,
                tenant_type: TenantType::Personal,
                availability_type: AvailabilityType::InResultsPeriod,
                lottery_result: PlotLottoResult::BidWon,
                bid_type: PlotLottoBidType::Personal,
                phase_ends_at: u32::MAX, // Intentionally display the plot as claimable forever (February 2106), as long as we don't do actual lotteries
                winning_bid_number: 1,
                entry_count: 1,
                unk1: u32::MAX,
                unk2: u32::MAX,
                ..Default::default()
            }
        } else {
            PlotAcquireInfo {
                phase_ends_at,
                unk1: u32::MAX,
                unk2: u32::MAX,
                ..Default::default()
            }
        };

        connection
            .send_ipc_self(ServerZoneIpcSegment::new(
                ServerZoneIpcData::PlotAcquireInfo(acquire_info),
            ))
            .await;
    }
}

#[async_trait]
impl EventHandler for PlacardEventHandler {
    async fn on_talk(
        &self,
        event: &Event,
        target_id: ObjectTypeId,
        player: &mut LuaPlayer,
        connection: &mut ZoneConnection,
    ) {
        // The placard must send PlotAcquireInfo before showing any scenes, or the client will end up displaying incorrect info.
        self.send_plotacquireinfo(event, target_id, player, connection)
            .await;
        player.play_scene(Self::SCENE_SHOW_MENU, SceneFlags::HIDE_HOTBAR, Vec::new());
    }

    async fn on_return(
        &self,
        event: &Event,
        connection: &mut ZoneConnection,
        scene: u16,
        results: &[i32],
        player: &mut LuaPlayer,
    ) {
        let decision = results[0];

        if scene == Self::SCENE_SHOW_MENU && decision != Self::EXIT_MENU {
            // First we need to gather a bunch of information since we're only given the placard's ObjectId and the player's decision.
            let Some(plot_index) = self.get_plot_index_from_placard(
                player.zone_data.zone_id,
                event.actor_id.object_id,
                connection,
            ) else {
                connection
                    .send_eventlogmessage(
                        Some(event.id),
                        LogMessageType::UnexpectedErrorOccurred,
                        None,
                    )
                    .await;
                player.finish_event(Vec::default());
                return;
            };

            let world_id = get_config().world.world_id;

            let plot_is_owned;
            let owned_estates;
            let ward_index;
            let house_id;
            {
                if let InstanceQuery::Ward { ward } = player.zone_data.query {
                    ward_index = ward;
                    house_id = HouseId::from_plot_ids(
                        player.zone_data.zone_id,
                        ward_index as u8,
                        plot_index,
                        world_id,
                    );
                    let mut database = connection.database.lock();
                    plot_is_owned = database.find_house(house_id).is_some();
                    owned_estates = database.find_owned_housing(
                        connection.player_data.character.content_id as u64,
                        false,
                    );
                } else {
                    connection
                        .send_eventlogmessage(
                            Some(event.id),
                            LogMessageType::UnexpectedErrorOccurred,
                            None,
                        )
                        .await;
                    player.finish_event(Vec::default());
                    return;
                }
            }

            // Once we have all our info, we look to see what decision the player made and act accordingly.
            match decision {
                Self::LOT_PRIVATE => {
                    // If the plot is owned or the player already owns a personal estate, don't let them bid
                    if plot_is_owned || !owned_estates.personal.is_empty() {
                        connection
                            .send_eventlogmessage(
                                Some(event.id),
                                LogMessageType::NotAuthorizedToPurchasePlot,
                                None,
                            )
                            .await;
                        player.finish_event(Vec::default());
                        return;
                    }

                    // Look up the price and subtract it, or show an error if they don't have enough money.
                    let plot_price;
                    {
                        let mut game_data = connection.game_data.lock();
                        plot_price =
                            game_data.get_plot_price(house_id.territory_type_id, plot_index);
                    }
                    if let Some(plot_price) = plot_price {
                        if plot_price
                            > connection.player_data.inventory.currency.gil.quantity as u32
                        {
                            connection
                                .send_eventlogmessage(
                                    Some(event.id),
                                    LogMessageType::PlotBidInsufficientGil,
                                    None,
                                )
                                .await;
                            player.finish_event(Vec::default());
                            return;
                        } else {
                            // TODO: Maybe we should make this a common function somewhere since it's mostly copy-pasted from the shop event handler
                            connection.player_data.inventory.currency.gil.quantity -=
                                plot_price as i32;
                            connection.player_data.shop_sequence += 1;

                            let ipc = ServerZoneIpcSegment::new(
                                ServerZoneIpcData::UpdateInventorySlot(ItemInfo {
                                    sequence: connection.player_data.shop_sequence,
                                    container: ContainerType::Currency,
                                    slot: CurrencyStorage::get_slot_for_id(CurrencyKind::Gil),
                                    quantity: connection
                                        .player_data
                                        .inventory
                                        .currency
                                        .gil
                                        .quantity,
                                    item_id: CurrencyKind::Gil as u32,
                                    ..Default::default()
                                }),
                            );
                            connection.send_ipc_self(ipc).await;

                            let ipc = ServerZoneIpcSegment::new(
                                ServerZoneIpcData::InventoryActionAck(InventoryActionAck {
                                    action: InventoryActionAckAction::Discard,
                                    ..Default::default()
                                }),
                            );
                            connection.send_ipc_self(ipc).await;
                        }
                    } else {
                        tracing::warn!(
                            "placard: Unable to find price info for plot {:?}",
                            house_id
                        );
                        connection
                            .send_eventlogmessage(
                                Some(event.id),
                                LogMessageType::UnexpectedErrorOccurred,
                                None,
                            )
                            .await;
                        player.finish_event(Vec::default());
                        return;
                    }

                    // Once the bid is placed, create the house in the database and inform the player they placed the bid
                    let mut database = connection.database.lock();
                    let mut game_data = connection.game_data.lock();
                    database.add_house(
                        &mut game_data,
                        house_id,
                        connection.player_data.character.content_id as u64,
                    );
                    player.play_scene(
                        Self::SCENE_LOTTO_BID,
                        SceneFlags::HIDE_HOTBAR,
                        vec![(ward_index + 1) as u32, (plot_index + 1) as u32, 1u32], // The indices are +1 because the client expects them to start from 1, not 0, when displaying text related to them. The ending 1 is their bid number; since we don't do an actual lottery currently, it's always 1.
                    );
                    return;
                }
                Self::LOT_ACCEPT_PRIVATE => {
                    // If the player won the lottery, display all of the needed fanfare and log messages
                    let plot_info;
                    {
                        let mut database = connection.database.lock();
                        plot_info = database.find_house(house_id);
                    }
                    if let Some(plot_info) = plot_info
                        && plot_info.owner_id == connection.player_data.character.content_id
                    {
                        // Advance the housing "sequence" to indicate the plot is now claimed.
                        {
                            let mut database = connection.database.lock();
                            database.set_housing_sequence(house_id, 1);
                        }

                        // We need the row of the placename so the client can display the name of the ward.
                        let placename_id;
                        {
                            let mut game_data = connection.game_data.lock();
                            placename_id =
                                game_data.get_territory_placename_data(player.zone_data.zone_id);
                        }

                        if let Some(placename_id) = placename_id {
                            connection
                                .actor_control_self(ActorControlCategory::ShowScreenImage {
                                    screen_image: Self::SCREENIMAGE_LAND_ACQUIRED,
                                    target_actor_id: ObjectId::default(),
                                })
                                .await;

                            // TODO: UpdateWardMapIcon probably needs to be networked so observing players have their maps updated too
                            connection
                                .actor_control_self(ActorControlCategory::UpdateWardMapIcon {
                                    plot_index,
                                    plot_state: PlotState::OwnedLand,
                                    estate_type: EstateType::PersonalEstate,
                                })
                                .await;

                            // Tell them they purchased the deed to their plot.
                            connection
                                .actor_control_self(ActorControlCategory::LogMessagePlayer {
                                    log_message: LogMessageType::PersonalPlotPurchased as u32,
                                    param1: placename_id as u32,
                                    param2: (ward_index + 1) as u32,
                                    param3: (plot_index + 1) as u32,
                                    param4: 0,
                                    param5: 0,
                                })
                                .await;

                            // Update their owned housing so they can interact with the plot immediately
                            let ipc =
                                ServerZoneIpcSegment::new(ServerZoneIpcData::UpdateLandData {
                                    estate_type: EstateType::PersonalEstate,
                                    land_data: LandData {
                                        id: house_id,
                                        land_flags: LandFlag::TELEPORTABLE, // TODO: Take this away once we support furniture, it's here simply for testing
                                        shared_estate_flags: SharedEstateFlag::default(),
                                    },
                                });
                            connection.send_ipc_self(ipc).await;

                            let house_id = HouseId::from_plot_ids(
                                player.zone_data.zone_id,
                                ward_index as u8,
                                plot_index,
                                connection.config.world_id,
                            );

                            connection
                                .actor_control_self(ActorControlCategory::SetPlotCrest {
                                    house_id,
                                    crest_data: CrestData::from(1), // TODO: Get proper values
                                })
                                .await;
                        } else {
                            connection
                                .send_eventlogmessage(
                                    Some(event.id),
                                    LogMessageType::UnexpectedErrorOccurred,
                                    None,
                                )
                                .await;
                        }
                    } else {
                        connection
                            .send_eventlogmessage(
                                Some(event.id),
                                LogMessageType::NotAuthorizedToPurchasePlot,
                                None,
                            )
                            .await;
                    }
                }
                _ => {
                    // Display generic unauthorized message for now since all other actions are unimplemented
                    tracing::warn!(
                        "PlacardEventHandler: client {} attempted to perform a currently unsupported placard action: {decision}",
                        connection.player_data.character.content_id as u64
                    );
                    connection
                        .send_eventlogmessage(
                            Some(event.id),
                            LogMessageType::NotAuthorizedToPurchasePlot,
                            None,
                        )
                        .await;
                }
            }
        }

        player.finish_event(Vec::default());
    }

    fn disable_event_pos_rollback(&self) -> bool {
        true
    }
}
