use crate::ZoneConnection;

use kawari::{
    common::{EstateType, HouseId, HouseUnit},
    ipc::zone::{EstateProfile, HousingAppealTag, ServerZoneIpcData, ServerZoneIpcSegment},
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
        {
            let mut database = self.database.lock();
            house_info = database.find_house(house_id);
        }

        let estate_profile;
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

            // TODO: Might be better to do this deserialization in the housing database code, but at the moment this is literally the only spot it's used...
            let tags_as_u8s: [u8; 3] = serde_json::from_str(&house_info.appeal_tags).unwrap();
            let appeal_tags = [
                HousingAppealTag::from_repr(tags_as_u8s[0] as usize).unwrap_or_default(),
                HousingAppealTag::from_repr(tags_as_u8s[1] as usize).unwrap_or_default(),
                HousingAppealTag::from_repr(tags_as_u8s[2] as usize).unwrap_or_default(),
            ];

            estate_profile =
                ServerZoneIpcSegment::new(ServerZoneIpcData::EstateProfile(EstateProfile {
                    house_icon: 1, // TODO: Don't hardcode this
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
}
