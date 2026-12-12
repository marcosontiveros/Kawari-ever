use crate::{EstateMenuKind, EstateModifyDetails, InstanceQuery, ZoneConnection};

use kawari::{
    common::{EstateType, HouseId, HouseUnit, HousingFlag, LogMessageType},
    config::get_config,
    ipc::zone::{
        ActorControlCategory, ApartmentList, ApartmentListEntry, EstateProfile, EstateProfileIcon,
        HousingEstateGreeting, HousingEstateName, HousingWardInfo, HousingWardSummaryItem,
        HousingWardSummaryItemFlags, LogMessageTextParameters, PurchaseType, ServerZoneIpcData,
        ServerZoneIpcSegment, TenantType,
    },
};

impl ZoneConnection {
    pub async fn send_estateprofile(&mut self, zone_id: u32, plot_index: u8, ward_index: u8) {
        let house_id = HouseId {
            unit: HouseUnit {
                apartment_flag: false,
                apartment_division_plot_index: plot_index,
            },
            unk1: 0,
            ward_index,
            territory_type_id: zone_id as u16,
            room_number: 0,
            world_id: self.config.world_id,
        };

        // See if this house is owned or not.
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

            let house_icon = if house_exterior.is_under_construction() {
                EstateProfileIcon::EstateNotBuilt
            } else if house_info.is_locked {
                EstateProfileIcon::NoVisitors
            } else {
                EstateProfileIcon::VisitorsAllowed
            };

            let estate_profile =
                ServerZoneIpcSegment::new(ServerZoneIpcData::EstateProfile(EstateProfile {
                    house_icon,
                    estate_name: house_info.house_name,
                    estate_greeting: house_info.house_greeting,
                    owner_name: if let Some(owner_info) = owner_info {
                        owner_info.name
                    } else {
                        "(Unable to retrieve)".to_string()
                    },
                    owner_id: house_info.owner_id as u64,
                    estate_type: EstateType::PersonalEstate, // TODO: Don't hardcode this
                    tags: appeal_tags,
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

    pub async fn send_apartment_list(&mut self, starting_index: u32) {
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

        // TODO: Don't hardcode this, we can easily populate it now. But not until we implement buying apartments and work out the other issues of entering and exiting them first.
        let mut apartments = vec![ApartmentListEntry::default(); ApartmentListEntry::COUNT];
        apartments[0] = ApartmentListEntry {
            resident_online_status_mask: self.get_online_status_mask(),
            resident_zone_id: self.player_data.volatile.zone_id as u16,
            resident_name: self.player_data.character.name.clone(),
            apartment_description: "A test apartment provided to you by Kawari!".to_string(),
            ..Default::default()
        };

        let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::ApartmentList(ApartmentList {
            content_id: self.player_data.character.content_id as u64,
            flags: 128,
            ward_id,
            zone_id,
            world_id: self.config.world_id,
            list_index: starting_index,
            apartments,
        }));
        self.send_ipc_self(ipc).await;
    }
}
