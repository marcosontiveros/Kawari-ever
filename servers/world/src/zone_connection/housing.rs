use crate::{EstateMenuKind, EstateModifyDetails, InstanceQuery, ToServer, ZoneConnection};

use kawari::{
    common::{
        APARTMENT_PURCHASE_COST, EstateType, HouseId, HousingFlag, LandData, LandFlag,
        LogMessageType, SharedEstateFlag,
    },
    config::get_config,
    ipc::zone::{
        ActorControlCategory, ApartmentList, EstateProfile, EstateProfileIcon,
        HousingEstateGreeting, HousingEstateName, HousingWardInfo, HousingWardSummaryItem,
        HousingWardSummaryItemFlags, LogMessageTextParameters, PlotSize, PurchaseType,
        ServerZoneIpcData, ServerZoneIpcSegment, TenantType,
    },
};

use physis::layer::WardDivision;

impl ZoneConnection {
    async fn send_estateprofile_common(&mut self, house_id: HouseId) {
        let house_info;
        let house_exterior;
        let appeal_tags;
        {
            let mut database = self.database.lock();
            house_info = database.find_house(house_id);
            house_exterior = database
                .find_house_exterior_details(house_id)
                .unwrap_or_default();
            appeal_tags = database.find_appeal_tags(house_id);
        }

        if let Some(house_info) = house_info {
            let owner_info;
            {
                let mut database = self.database.lock();
                if !house_info.is_free_company {
                    owner_info = database.find_character(Some(house_info.owner_id as u64), None);
                } else {
                    // TODO: Free companies aren't implemented yet
                    owner_info = None;
                }
            }

            let mut house_icon = if house_info.is_locked {
                EstateProfileIcon::NoVisitors
            } else {
                EstateProfileIcon::VisitorsAllowed
            };

            let estate_type;
            let house_size;
            if house_id.is_house() {
                estate_type = EstateType::PersonalEstate; // TODO: FC logic
                let mut game_data = self.game_data.lock();
                house_size = game_data
                    .get_plot_size(
                        house_id.territory_type_id,
                        house_id.unit.apartment_division_plot_index as u32,
                    )
                    .unwrap_or_default();
                if house_exterior.is_under_construction() {
                    house_icon = EstateProfileIcon::EstateNotBuilt;
                }
            } else if house_id.is_apartment() {
                estate_type = EstateType::ApartmentRoom;
                house_size = PlotSize::ApartmentBuilding;
            } else {
                tracing::warn!(
                    "send_estateprofile_common: Unimplemented EstateType requested for house id {:?}",
                    house_id
                );
                return;
            }

            let estate_profile =
                ServerZoneIpcSegment::new(ServerZoneIpcData::EstateProfile(EstateProfile {
                    id: house_id,
                    house_icon,
                    estate_name: house_info.house_name,
                    estate_greeting: house_info.house_greeting,
                    owner_name: if let Some(owner_info) = owner_info {
                        owner_info.name
                    } else {
                        "(Unable to retrieve)".to_string()
                    },
                    owner_id: house_info.owner_id as u64,
                    estate_type,
                    tags: appeal_tags,
                    house_size,
                    ..Default::default()
                }));
            self.send_ipc_self(estate_profile).await;
        } else {
            tracing::warn!(
                "send_estateprofile: Unable to retrieve house info for HouseId {:?}!",
                house_id
            );
        }
    }
    pub async fn send_apartment_profile(
        &mut self,
        zone_id: u32,
        ward_index: u8,
        ward_division: WardDivision,
        room_number: u16,
    ) {
        let in_subdivision = ward_division == WardDivision::SubDivision;
        let house_id = HouseId::from_apartment_ids(
            zone_id as u16,
            ward_index,
            room_number,
            self.config.world_id,
            in_subdivision,
        );

        self.send_estateprofile_common(house_id).await;
    }

    pub async fn send_estateprofile(&mut self, zone_id: u32, plot_index: u8, ward_index: u8) {
        let house_id =
            HouseId::from_plot_ids(zone_id as u16, ward_index, plot_index, self.config.world_id);

        self.send_estateprofile_common(house_id).await;
    }

    pub async fn send_plotpriceinfo(&mut self, zone_id: u32, plot_index: u8) {
        let plot_price;
        {
            let mut game_data = self.game_data.lock();
            plot_price = game_data.get_plot_price(zone_id as u16, plot_index);
        }

        if let Some(plot_price) = plot_price {
            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::PlotPriceInfo {
                plot_price,
                next_devaluation_timestamp: 0,
            });

            self.send_ipc_self(ipc).await;
        } else {
            tracing::warn!(
                "send_plotpriceinfo: Unable to find plot price for plot {plot_index} in zone {zone_id}"
            );
        }
    }

    pub async fn send_estate_greeting(&mut self, zone_id: u32, plot_index: u8, ward_index: u8) {
        let world_id = get_config().world.world_id;
        let house_id = HouseId::from_plot_ids(zone_id as u16, ward_index, plot_index, world_id);
        let house_details;
        {
            let mut database = self.database.lock();
            house_details = database.find_house(house_id);
        }

        if let Some(house_details) = house_details {
            let greeting = house_details.house_greeting.clone();
            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::HousingEstateGreeting(
                HousingEstateGreeting {
                    id: house_id,
                    greeting,
                },
            ));
            self.send_ipc_self(ipc).await;
        } else {
            tracing::warn!(
                "send_estate_greeting: Unable to find house details for house id {}",
                i64::from(house_id)
            );
            self.send_eventlogmessage(None, LogMessageType::UnexpectedErrorOccurred, None)
                .await;
        }
    }

    pub async fn send_housing_ward_info(&mut self, zone_id: u32, ward_index: u32) {
        type SummaryFlags = HousingWardSummaryItemFlags;

        let world_id = get_config().world.world_id;

        let mut info = HousingWardInfo {
            id: HouseId::from_plot_ids(zone_id as u16, ward_index as u8, 0, world_id),
            house_summaries: vec![HousingWardSummaryItem::default(); HousingWardSummaryItem::COUNT],
            // TODO: Don't hardcode these purchase and tenant types someday?
            main_division_tenant_type: TenantType::Personal,
            main_division_purchase_type: PurchaseType::Lottery,
            sub_division_tenant_type: TenantType::Personal,
            sub_division_purchase_type: PurchaseType::Lottery,
        };

        {
            let mut database = self.database.lock();
            let mut game_data = self.game_data.lock();
            let houses =
                database.find_houses_in_ward(&mut game_data, zone_id as u16, ward_index as u16);
            for (index, plot) in info.house_summaries.iter_mut().enumerate() {
                plot.plot_price = game_data
                    .get_plot_price(zone_id as u16, index as u8)
                    .unwrap_or_default();

                let house_id =
                    HouseId::from_plot_ids(zone_id as u16, ward_index as u8, index as u8, world_id);
                let house_details = database.find_house(house_id);
                if let Some(house_details) = house_details {
                    plot.tags = database.find_appeal_tags(house_id);

                    let house_flags = houses[index].flags;
                    if house_flags & HousingFlag::OPEN == HousingFlag::OPEN {
                        plot.flags |= SummaryFlags::VISITORS_ALLOWED;
                    }

                    if house_flags & HousingFlag::OWNED_BY_FC == HousingFlag::OWNED_BY_FC {
                        plot.flags |= SummaryFlags::OWNED_BY_FC;
                    }

                    if !house_details.house_greeting.is_empty() {
                        plot.flags |= SummaryFlags::HAS_SEARCH_COMMENT;
                    }

                    let house_exterior = database
                        .find_house_exterior_details(house_id)
                        .unwrap_or_default();
                    if !house_exterior.is_under_construction() {
                        plot.flags |= SummaryFlags::HOUSE_BUILT;
                    }
                    // TODO: Fetch FC name instead if the plot is owned by an FC
                    let chara_details = database
                        .find_character(Some(house_details.owner_id as u64), None)
                        .unwrap_or_default();
                    plot.name = if !chara_details.name.is_empty() {
                        chara_details.name
                    } else {
                        "(Unable to retrieve)".to_string()
                    };
                }
            }
        }
        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::HousingWardInfo(info));
        self.send_ipc_self(ipc).await;
    }

    pub async fn modify_estate(&mut self, house_id: HouseId, details: EstateModifyDetails) {
        let house_details;
        {
            let mut database = self.database.lock();
            house_details = database.find_house(house_id)
        }
        let Some(house_details) = house_details else {
            tracing::warn!(
                "modify_estate: Unable to find house details for house {:?}",
                house_id
            );
            self.send_eventlogmessage(None, LogMessageType::UnexpectedErrorOccurred, None)
                .await;
            return;
        };

        // TODO: Logic for FCs
        if self.player_data.character.content_id != house_details.owner_id {
            tracing::warn!(
                "modify_estate: Player {} does not own this estate! Rejecting modifications!",
                self.player_data.character.content_id
            );
            self.send_eventlogmessage(None, LogMessageType::UnexpectedErrorOccurred, None)
                .await;
            return;
        }

        if let Some(name) = details.name {
            {
                let mut database = self.database.lock();
                database.set_estate_name(house_id, name.clone());
            }

            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::LogMessageTextParameters(
                LogMessageTextParameters {
                    log_message: LogMessageType::EstateNameChanged as u32,
                    text: name,
                    ..Default::default()
                },
            ));
            self.send_ipc_self(ipc).await;
            return;
        } else if let Some(greeting) = details.greeting {
            {
                let mut database = self.database.lock();
                database.set_estate_greeting(house_id, greeting);
            }

            self.actor_control_self(ActorControlCategory::LogMessagePlayer {
                log_message: LogMessageType::GreetingUpdated as u32,
                param1: 0,
                param2: 0,
                param3: 0,
                param4: 0,
                param5: 0,
            })
            .await;
            return;
        } else if let Some((new_light_level, enable_ssao)) = details.light_level {
            let updated_successfully;
            let old_light_level;
            {
                let mut database = self.database.lock();
                if let Some(mut estate_interior) = database.find_house_interior_details(house_id) {
                    old_light_level = estate_interior.light_level;
                    estate_interior.light_level = new_light_level as u8;
                    estate_interior.enable_ssao = enable_ssao;
                    database.modify_interior(house_id, Some(estate_interior), None);
                    updated_successfully = true;
                } else {
                    tracing::warn!(
                        "modify_estate: Unable to find interior details for estate {:?}",
                        house_id
                    );
                    updated_successfully = false;
                    old_light_level = 0;
                };
            }

            if updated_successfully {
                self.actor_control_self(ActorControlCategory::InteriorSettings {
                    skip_light_level_message: old_light_level == (new_light_level as u8),
                    light_level: new_light_level,
                    enable_ssao,
                })
                .await;

                self.broadcast_actor_control(ActorControlCategory::InteriorSettingsForObserver {
                    light_level: new_light_level,
                    enable_ssao,
                })
                .await;
                return;
            }
        } else if let Some(_lock_status) = details.lock_status {
            tracing::warn!("modify_estate: Changing the estate's locked status is unimplemented");
        } else {
            tracing::warn!("modify_estate: No parameters to modify were given!?");
        }

        self.send_eventlogmessage(None, LogMessageType::UnexpectedErrorOccurred, None)
            .await;
    }

    /// Sends responses for estate editing menus that require server-side intervention to open.
    pub async fn send_estate_editor_menu(&mut self, house_id: HouseId, which: EstateMenuKind) {
        let house_details;
        {
            let mut database = self.database.lock();
            house_details = database.find_house(house_id)
        }
        let Some(house_details) = house_details else {
            tracing::warn!(
                "modify_estate: Unable to find house details for house {:?}",
                house_id
            );
            self.send_eventlogmessage(None, LogMessageType::UnexpectedErrorOccurred, None)
                .await;
            return;
        };

        // Don't need to do owner checks because modify_estate handles that: it doesn't really matter if the client can see public info
        match which {
            EstateMenuKind::Name => {
                let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::HousingEstateName(
                    HousingEstateName {
                        id: house_id,
                        name: house_details.house_name.clone(),
                    },
                ));
                self.send_ipc_self(ipc).await;
            }
            EstateMenuKind::Greeting => {
                let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::HousingEstateGreeting(
                    HousingEstateGreeting {
                        id: house_id,
                        greeting: house_details.house_greeting.clone(),
                    },
                ));
                self.send_ipc_self(ipc).await;
            }
        }
    }

    pub async fn send_apartment_list(&mut self, starting_index: u32, division: WardDivision) {
        let ward_id;
        let zone_id;
        if let InstanceQuery::Ward { ward } = self.player_data.volatile.query {
            ward_id = ward;
            zone_id = self.player_data.volatile.zone_id as u16;
        } else if let InstanceQuery::House { house_id } = self.player_data.volatile.query
            && (house_id.is_apartment() || house_id.is_apartment_lobby())
        {
            ward_id = house_id.ward_index as u16;
            zone_id = house_id.territory_type_id;
        } else {
            tracing::warn!(
                "Can't send apartment list in areas that aren't wards or apartments/apartment lobbies"
            );
            return;
        }

        let in_subdivision = division == WardDivision::SubDivision;

        let apartments;
        {
            let mut database = self.database.lock();
            let mut game_data = self.game_data.lock();
            apartments = database.find_apartments_in_ward(
                &mut game_data,
                zone_id,
                ward_id as u8,
                starting_index as u16,
                in_subdivision,
            );
        }

        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::ApartmentList(ApartmentList {
            content_id: self.player_data.character.content_id as u64,
            flags: if in_subdivision { 129 } else { 128 },
            ward_id,
            zone_id,
            world_id: self.config.world_id,
            list_index: starting_index,
            apartments,
        }));
        self.send_ipc_self(ipc).await;
    }

    pub async fn begin_apartment_removal(&mut self) {
        let owned_housing;
        {
            let mut database = self.database.lock();
            owned_housing =
                database.find_owned_housing(self.player_data.character.content_id as u64, false);
        }

        if owned_housing.apartment.id != HouseId::default() {
            self.handle
                .send(ToServer::IsOkToVacateApartment(
                    self.id,
                    InstanceQuery::House {
                        house_id: owned_housing.apartment.id,
                    },
                ))
                .await;
        } else {
            tracing::warn!(
                "Client {} attempted to delete their apartment when they don't own one!?",
                self.player_data.character.content_id
            );
        }
    }

    pub async fn continue_apartment_removal(&mut self, can_proceed: bool) {
        if can_proceed {
            let apartment_id;
            {
                let mut database = self.database.lock();
                let owned_housing = database
                    .find_owned_housing(self.player_data.character.content_id as u64, false);
                apartment_id = owned_housing.apartment.id;
                database.remove_house(apartment_id, self.player_data.character.content_id as u64);
            }

            self.actor_control_self(ActorControlCategory::UnkHousingRelated2)
                .await;

            self.actor_control_self(ActorControlCategory::LogMessagePlayer {
                log_message: LogMessageType::RoomVacated as u32,
                param1: apartment_id.room_number as u32,
                param2: 0,
                param3: 0,
                param4: 0,
                param5: 0,
            })
            .await;

            self.actor_control_self(ActorControlCategory::UnkHousingRelated1)
                .await;

            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::UpdateLandData {
                estate_type: EstateType::ApartmentRoom,
                land_data: LandData::default(),
            });
            self.send_ipc_self(ipc).await;

            self.actor_control_self(ActorControlCategory::MapMarkerUpdateBegin { flags: 1 })
                .await;
            self.actor_control_self(ActorControlCategory::MapMarkerUpdateEnd)
                .await;

            let is_subdivision = apartment_id.unit.apartment_division_plot_index == 1;
            self.handle
                .send(ToServer::ApartmentBuildingUpdated(
                    self.player_data.character.actor_id,
                    InstanceQuery::Ward {
                        ward: apartment_id.ward_index as u16,
                    },
                    apartment_id.territory_type_id,
                    false,
                    is_subdivision,
                ))
                .await;
        } else {
            self.send_eventlogmessage(None, LogMessageType::AnotherPlayerStillInRoom, None)
                .await;
        }
    }

    pub async fn apartment_purchased(&mut self, estate_name_prefix: String) {
        let owned_housing;
        let lobby_house_id;
        let first_open;
        {
            let mut database = self.database.lock();
            owned_housing =
                database.find_owned_housing(self.player_data.character.content_id as u64, false);

            if let InstanceQuery::House { house_id } = self.player_data.volatile.query {
                lobby_house_id = house_id;
                let is_subdivision = lobby_house_id.unit.apartment_division_plot_index == 1;
                first_open = database.find_first_vacant_apartment(
                    house_id.territory_type_id,
                    house_id.ward_index,
                    is_subdivision,
                );
            } else {
                lobby_house_id = HouseId::default();
                first_open = None;
            }
        }

        // If the player already has an apartment somehow or they're not in an apartment lobby, they're doing something fishy.
        if owned_housing.apartment.id != HouseId::default() {
            tracing::warn!(
                "Player {} already owns an apartment with id {:?}!?",
                self.player_data.character.content_id,
                owned_housing.apartment.id
            );
            self.send_eventlogmessage(None, LogMessageType::NotAuthorizedToPurchasePlot, None)
                .await;
            return;
        }

        if !lobby_house_id.is_apartment_lobby() {
            tracing::warn!(
                "Player {} attempted to purchase an apartment from outside a lobby?!",
                self.player_data.character.content_id
            );
            self.send_eventlogmessage(None, LogMessageType::CannotExecuteOutsideAptLobby, None)
                .await;
            return;
        }

        // Otherwise, if a room's open, go ahead and start the process.
        if let Some(first_open) = first_open {
            if !self.gil_spent_on_purchase(APARTMENT_PURCHASE_COST).await {
                return;
            }

            // Send this currently unknown ACS
            self.actor_control_self(ActorControlCategory::UnkHousingRelated2)
                .await;

            // Now repurpose the lobby's HouseId.
            let mut new_apartment = lobby_house_id;
            new_apartment.room_number = first_open;

            self.actor_control_self(ActorControlCategory::LogMessagePlayer {
                log_message: LogMessageType::RoomPurchased as u32,
                param1: new_apartment.room_number as u32,
                param2: 0,
                param3: 0,
                param4: 0,
                param5: 0,
            })
            .await;

            // Display the "APARTMENT ACQUIRED!" banner
            let apartment_acquired_banner = 459; // TODO: Probably start an enum of useful ScreenImages like we have for LogMessageType
            self.actor_control_self(ActorControlCategory::ShowScreenImage {
                screen_image: apartment_acquired_banner,
                target_actor_id: Default::default(),
            })
            .await;

            let mut land_flags = LandFlag::ESTATE_HALL_BUILT | LandFlag::TELEPORTABLE;
            let is_subdivision = lobby_house_id.unit.apartment_division_plot_index == 1;

            if is_subdivision {
                land_flags |= LandFlag::IS_IN_SUBDIVISION;
            }

            {
                let mut database = self.database.lock();
                let mut game_data = self.game_data.lock();
                database.add_house(
                    &mut game_data,
                    new_apartment,
                    self.player_data.character.content_id as u64,
                );
                let estate_name = format!("{}{}", estate_name_prefix, new_apartment.room_number);
                database.set_estate_name(new_apartment, estate_name);
            }

            // If needed, tell the global server the apartment building is full, so it can update the map icons for people in the ward.
            if (new_apartment.room_number + 1) >= 90 {
                self.handle
                    .send(ToServer::ApartmentBuildingUpdated(
                        self.player_data.character.actor_id,
                        InstanceQuery::Ward {
                            ward: new_apartment.ward_index as u16,
                        },
                        new_apartment.territory_type_id,
                        true,
                        is_subdivision,
                    ))
                    .await;
            }

            // Finally, tell the client about their shiny new apartment.
            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::UpdateLandData {
                estate_type: EstateType::ApartmentRoom,
                land_data: LandData {
                    id: new_apartment,
                    land_flags,
                    shared_estate_flags: SharedEstateFlag::default(),
                },
            });

            self.send_ipc_self(ipc).await;
        } else {
            tracing::warn!(
                "Player {} attempted to purchase an apartment, but the building was full!",
                self.player_data.character.content_id
            );
            self.send_eventlogmessage(None, LogMessageType::NotAuthorizedToPurchasePlot, None)
                .await;
        }
    }
}
