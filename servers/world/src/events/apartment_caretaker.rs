use async_trait::async_trait;

use crate::{Event, EventHandler, InstanceQuery, ZoneConnection, lua::LuaPlayer};
use kawari::{
    common::{LogMessageType, ObjectTypeId},
    ipc::zone::{ApartmentBuildingState, SceneFlags},
};

use physis::layer::WardDivision;

/// For Apartment Caretaker (a.k.a. HouFixMansionOfficer_00363) events.
#[derive(Debug)]
pub struct ApartmentCaretakerEventHandler;

impl Default for ApartmentCaretakerEventHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl ApartmentCaretakerEventHandler {
    /// The only scene. It displays a short NPC greeting, followed by the apartment purchasing and info menu.
    const SCENE_GREETING_AND_MENU: u16 = 0;

    /// Apartments can be purchased in this building.
    const CAN_PURCHASE: u32 = 0;

    /// Apartments cannot be purchased in this building.
    const CANNOT_PURCHASE: u32 = 1;

    /// The player opted to buy an apartment.
    const DECISION_BUY_ROOM: i32 = 2;

    pub fn new() -> Self {
        Self {}
    }
}

impl ApartmentCaretakerEventHandler {}

#[async_trait]
impl EventHandler for ApartmentCaretakerEventHandler {
    async fn on_talk(
        &self,
        _event: &Event,
        _target_id: ObjectTypeId,
        player: &mut LuaPlayer,
        _connection: &mut ZoneConnection,
    ) {
        // TODO: Retail sends an ACS 1038 right after EventScene2, but what is it for? It's also sent when speaking to a Delivery Moogle in the lobby.
        player.play_scene(
            Self::SCENE_GREETING_AND_MENU,
            SceneFlags::HIDE_HOTBAR,
            vec![1],
        );
    }

    async fn on_return_with_string(
        &self,
        _event: &Event,
        connection: &mut ZoneConnection,
        scene: u16,
        results: &[i32],
        string: String,
        player: &mut LuaPlayer,
    ) {
        if (scene == 0) && (results[0] == Self::DECISION_BUY_ROOM) {
            connection.apartment_purchased(string.clone()).await;
        }
        player.finish_event(Vec::default());
    }

    async fn on_yield(
        &self,
        _event: &Event,
        connection: &mut ZoneConnection,
        scene: u16,
        yield_id: u8,
        results: &[i32],
        player: &mut LuaPlayer,
    ) {
        if results[0] == 1 {
            let building_states;
            {
                let mut database = connection.database.lock();
                if let InstanceQuery::House { house_id } = player.zone_data.query {
                    building_states = database.find_apartment_building_states(
                        house_id.territory_type_id,
                        house_id.ward_index,
                    );
                } else {
                    building_states = None;
                }
            }

            if let Some((main_building_state, sub_building_state)) = building_states {
                let in_subdivision = player
                    .zone_data
                    .get_ward_division(player.player_data.volatile.position)
                    == WardDivision::SubDivision;
                let purchase_status = if (in_subdivision
                    && (sub_building_state != ApartmentBuildingState::IsFull))
                    || (!in_subdivision && (main_building_state != ApartmentBuildingState::IsFull))
                {
                    Self::CAN_PURCHASE
                } else {
                    Self::CANNOT_PURCHASE
                };

                player.resume_event(scene, yield_id, vec![90, purchase_status]);
                return;
            } else {
                tracing::warn!("Unable to obtain apartment building states!");
                connection
                    .send_eventlogmessage(None, LogMessageType::UnexpectedErrorOccurred, None)
                    .await;
            }
        }

        player.finish_event(Vec::default());
    }

    fn disable_event_pos_rollback(&self) -> bool {
        true
    }
}
