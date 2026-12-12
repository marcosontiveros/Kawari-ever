use async_trait::async_trait;

use crate::{
    Event, EventHandler, InstanceQuery, ToServer, ZoneConnection, inventory::Item, lua::LuaPlayer,
};
use kawari::{
    common::{
        ContainerType, EstateType, HousingFlag, LandData, LandFlag, LogMessageType, ObjectTypeId,
        PlotState,
    },
    ipc::zone::{
        ActorControlCategory, Condition, House, HouseExterior, ItemInfo, SceneFlags,
        ServerZoneIpcData, ServerZoneIpcSegment, UpdateHouse,
    },
};

/// For estate construction (a.k.a. CmnDefHousingBuildHouse_00149) events.
#[derive(Debug)]
pub struct BuildHouseEventHandler;

impl Default for BuildHouseEventHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl BuildHouseEventHandler {
    /// The only scene. It just shows the estate while the camera pans by and then displays a text banner: "ESTATE HALL COMPLETE!"
    const SCENE_HOUSE_COMPLETED: u16 = 0;
    /// The HandlerId for this entire event.
    pub const HANDLER_ID: u32 = 0x0b0095;

    pub fn new() -> Self {
        Self {}
    }
}

impl BuildHouseEventHandler {
    async fn event_cleanup(&self, player: &mut LuaPlayer, connection: &mut ZoneConnection) {
        player.finish_event(Vec::default());
        connection
            .conditions
            .remove_condition(Condition::Occupied33);
        connection.send_conditions().await;
    }
}

#[async_trait]
impl EventHandler for BuildHouseEventHandler {
    async fn on_build_house(
        &self,
        _event: &Event,
        _target_id: &ObjectTypeId,
        player: &mut LuaPlayer,
        connection: &mut ZoneConnection,
        permit_item_id: u32,
        plot_index: u32,
        estate_name_prefix: String,
    ) {
        // Retail sets this condition in addition to OccupiedInCutSceneEvent, no idea what it means, though.
        connection.conditions.set_condition(Condition::Occupied33);
        connection.send_conditions().await;

        let preset_exterior_ids;
        let plot_size;
        {
            let mut game_data = connection.game_data.lock();
            preset_exterior_ids =
                game_data.get_housingpreset_exterior_details_from_permit(permit_item_id);
            plot_size = game_data.get_plot_size(player.zone_data.zone_id, plot_index);
        }

        if let Some((roof_id, walls_id, windows_id, door_id)) = preset_exterior_ids
            && let Some(plot_size) = plot_size
        {
            // Break this off separate because we'll need it again shortly.
            let exterior = HouseExterior {
                roof_id,
                walls_id,
                windows_id,
                door_id,
                ..Default::default()
            };

            let id;
            let error_occurred;
            {
                let mut database = connection.database.lock();
                let owned_housing = database
                    .find_owned_housing(connection.player_data.character.content_id as u64, false);
                id = owned_housing.personal.id; // TODO: Logic for FCs

                // Next grab the ward number so we can set a default name for the estate and verify plot ownership.
                if let InstanceQuery::Ward { ward } = player.zone_data.query {
                    let ward_matches = ward == id.ward_index as u16;
                    let zone_id_matches = id.territory_type_id == player.zone_data.zone_id;
                    let plot_index_matches =
                        id.unit.apartment_division_plot_index == plot_index as u8;

                    // Ensure the player owns this plot.
                    if ward_matches && zone_id_matches && plot_index_matches {
                        // Persist the preset's details for the future.
                        database.modify_exterior(id, Some(exterior));
                        // Retail uses this default name form too, so it's a neat touch.
                        database.set_estate_name(
                            id,
                            format!("{estate_name_prefix}{ward}-{plot_index}"),
                        );
                        error_occurred = false;
                    } else {
                        error_occurred = true;
                        tracing::warn!(
                            "CmnDefHousingBuildHouse_00149: Player {} does not own this plot!",
                            connection.player_data.character.content_id as u64
                        );
                    }
                } else {
                    error_occurred = true;
                    tracing::warn!(
                        "CmnDefHousingBuildHouse_00149: Unable to get ward for current zone {}!?",
                        player.zone_data.zone_id
                    );
                };
            }

            // This is out here to avoid borrowing issues. If anything went wrong, tell the client an error occurred and bail.
            if error_occurred {
                connection
                    .send_eventlogmessage(None, LogMessageType::UnexpectedErrorOccurred, None)
                    .await;
                self.event_cleanup(player, connection).await;
                return;
            }

            // Remove the first matching permit found from the player's inventory.
            let mut container_type = ContainerType::Inventory0;
            let mut slot_number = None;
            'outer: for page in connection.player_data.inventory.pages.iter_mut() {
                for (slot_index, slot) in page.slots.iter_mut().enumerate() {
                    if slot.item_id == permit_item_id {
                        *slot = Item::default();
                        container_type = page.kind;
                        slot_number = Some(slot_index as u16);
                        break 'outer;
                    }
                }
            }

            if let Some(slot_number) = slot_number {
                let ipc =
                    ServerZoneIpcSegment::new(ServerZoneIpcData::UpdateInventorySlot(ItemInfo {
                        sequence: connection.player_data.item_sequence,
                        container: container_type,
                        slot: slot_number,
                        ..Default::default()
                    }));
                connection.player_data.item_sequence += 1;
                connection.send_ipc_self(ipc).await;
            } else {
                tracing::warn!("Unable to find permit in player's inventory!?");
                connection
                    .send_eventlogmessage(None, LogMessageType::UnexpectedErrorOccurred, None)
                    .await;
                self.event_cleanup(player, connection).await;
                return;
            }

            // Next send the update details to the builder and everyone in the ward.
            let update_house = UpdateHouse {
                plot_index,
                house: House {
                    plot_size,
                    status: PlotState::OwnedEstate,
                    exterior,
                    flags: HousingFlag::LOCKED, // At this stage it shouldn't be possible for the player to have unlocked their estate without building it
                    ..Default::default()
                },
            };

            connection
                .handle
                .send(ToServer::UpdateHouseExterior(
                    connection.player_data.character.actor_id,
                    update_house,
                ))
                .await;

            // These don't seem strictly necessary since the client updates its map marker when UpdateHouse arrives, but do it since retail does.
            connection
                .actor_control_self(ActorControlCategory::MapMarkerUpdateBegin { flags: 1 })
                .await;
            connection
                .actor_control_self(ActorControlCategory::MapMarkerUpdateEnd)
                .await;

            // Let the owner know about their shiny new estate...
            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::UpdateLandData {
                estate_type: EstateType::PersonalEstate,
                land_data: LandData {
                    id,                                                               // TODO: Logic for FCs
                    land_flags: LandFlag::TELEPORTABLE | LandFlag::ESTATE_HALL_BUILT, // TODO: Don't hardcode TELEPORTABLE
                    ..Default::default()
                },
            });

            connection.send_ipc_self(ipc).await;

            // Finally, play the cutscene.
            player.play_scene(
                Self::SCENE_HOUSE_COMPLETED,
                SceneFlags::SET_BASE | SceneFlags::HIDE_HOTBAR,
                vec![plot_index],
            );
        } else {
            tracing::warn!(
                "Unable to determine the plot size or exterior details for plot {plot_index}!?"
            );
            connection
                .send_eventlogmessage(None, LogMessageType::UnexpectedErrorOccurred, None)
                .await;
        }
    }

    async fn on_return(
        &self,
        _event: &Event,
        connection: &mut ZoneConnection,
        _scene: u16,
        _results: &[i32],
        player: &mut LuaPlayer,
    ) {
        self.event_cleanup(player, connection).await;
    }

    fn condition(&self) -> Condition {
        Condition::OccupiedInCutSceneEvent
    }

    fn disable_event_pos_rollback(&self) -> bool {
        true
    }
}
