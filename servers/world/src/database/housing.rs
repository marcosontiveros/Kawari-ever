use diesel::prelude::*;
use physis::layer::WardDivision;

use super::{WorldDatabase, models, schema};
use crate::GameData;
use crate::database::House;
use kawari::common::{
    EstateType, HouseId, HousingFlag, LandData, LandFlag, PlotState, internal_housing_row,
    internal_interior_style,
};
use kawari::ipc::zone::{
    ApartmentBuildingState, ApartmentListEntry, HousingAppealTag, OwnedHousing,
};

impl WorldDatabase {
    pub fn find_house(&mut self, the_house_id: HouseId) -> Option<House> {
        use schema::house::dsl::*;
        let the_id = i64::from(the_house_id);

        house
            .filter(house_id.eq(the_id))
            .first::<House>(&mut self.connection)
            .ok()
    }

    /// Returns all houses in the entire ward (including subdivision).
    pub fn find_houses_in_ward(
        &mut self,
        game_data: &mut GameData,
        zone_id: u16,
        ward_number: u16,
    ) -> [kawari::ipc::zone::House; 60] {
        use schema::house::dsl::*;

        let mut estates = [kawari::ipc::zone::House::default(); 60];

        if let Ok(the_houses) = house
            .select(models::House::as_select())
            .load(&mut self.connection)
        {
            for the_house in the_houses {
                // Skip plots that are being bid on
                if the_house.house_type == 0 {
                    continue;
                }

                let the_house_id: HouseId = the_house.house_id.into();

                if (the_house_id.territory_type_id == zone_id)
                    && (the_house_id.ward_index as u16 == ward_number)
                    && !the_house_id.unit.apartment_flag
                {
                    let exterior = self
                        .find_house_exterior_details(the_house_id)
                        .unwrap_or_default();
                    let plot_number = the_house_id.unit.apartment_division_plot_index as usize;

                    let Some(plot_size) = game_data.get_plot_size(zone_id, plot_number as u32)
                    else {
                        tracing::warn!(
                            "find_houses_in_ward: Unable to obtain plot size info for plot {plot_number} in zone id {zone_id}"
                        );
                        continue;
                    };

                    let mut flags = HousingFlag::LOCKED;
                    if the_house.is_free_company {
                        flags |= HousingFlag::OWNED_BY_FC;
                    }
                    if !the_house.is_locked {
                        flags |= HousingFlag::OPEN;
                    }

                    estates[plot_number] = kawari::ipc::zone::House {
                        status: if exterior.is_under_construction() {
                            PlotState::OwnedLand
                        } else {
                            PlotState::OwnedEstate
                        },
                        plot_size,
                        flags,
                        exterior,
                        ..Default::default() // TODO: free companies
                    };
                }
            }
        }

        estates
    }

    /// Returns the interior details for one house.
    pub fn find_house_interior_details(
        &mut self,
        the_house_id: HouseId,
    ) -> Option<kawari::ipc::zone::HousingInteriorDetails> {
        use schema::house_interior::dsl::*;
        let the_id = i64::from(the_house_id);

        if let Ok(the_interior) = house_interior
            .filter(house_id.eq(the_id))
            .first::<models::HouseInterior>(&mut self.connection)
        {
            let interior: kawari::ipc::zone::HousingInteriorDetails =
                serde_json::from_str(&the_interior.details).unwrap_or_default();
            return Some(interior);
        }

        None
    }

    /// Returns the exterior details for one house.
    pub fn find_house_exterior_details(
        &mut self,
        the_house_id: HouseId,
    ) -> Option<kawari::ipc::zone::HouseExterior> {
        use schema::house_exterior::dsl::*;
        let the_id = i64::from(the_house_id);
        if let Ok(the_exterior) = house_exterior
            .filter(house_id.eq(the_id))
            .first::<models::HouseExterior>(&mut self.connection)
        {
            let exterior: kawari::ipc::zone::HouseExterior =
                serde_json::from_str(&the_exterior.details).unwrap_or_default();
            return Some(exterior);
        }

        None
    }

    /// Returns the furniture for a house's exterior or interior from its inventory or storeroom as full Items (...eventually).
    // TODO: kawari::ipc::zone::Furniture is not the correct type for this, it needs to be stored as full Items with extra position/rotation & model data. The inventory and storerooms in-game store actual Items, and the player can retrieve them back.
    pub fn find_house_furniture(
        &mut self,
        the_house_id: HouseId,
        want_interior: bool,
        want_storeroom: bool,
    ) -> Vec<kawari::ipc::zone::Furniture> {
        use schema::house_exterior::dsl::*;
        use schema::house_interior::dsl::*;

        let the_id = i64::from(the_house_id);
        let mut the_furniture: Vec<kawari::ipc::zone::Furniture> = Vec::new();

        if want_interior {
            if let Ok(the_interior) = house_interior
                .filter(schema::house_interior::dsl::house_id.eq(the_id))
                .first::<models::HouseInterior>(&mut self.connection)
            {
                let selected_inventory = if !want_storeroom {
                    the_interior.inventory
                } else {
                    the_interior.storeroom
                };
                the_furniture = serde_json::from_str(&selected_inventory).unwrap_or_default();
            }
        } else {
            if let Ok(the_exterior) = house_exterior
                .filter(schema::house_exterior::dsl::house_id.eq(the_id))
                .first::<models::HouseExterior>(&mut self.connection)
            {
                let selected_inventory = if !want_storeroom {
                    the_exterior.inventory
                } else {
                    the_exterior.storeroom
                };
                the_furniture = serde_json::from_str(&selected_inventory).unwrap_or_default();
            }
        }

        the_furniture
    }

    // Returns the furniture for every house in the ward.
    // TODO: This is dummy code temporarily. Once the Item type is decided on, this function will call `find_house_furniture` in a loop and convert the Item type to kawari::ipc::zone::Furniture.
    pub fn find_furniture_in_ward(
        &mut self,
        _zone_id: u16,
        _ward_number: u16,
        _ward_division: WardDivision,
    ) -> Vec<kawari::ipc::zone::Furniture> {
        Vec::new()
    }

    // Adds a new estate to the database.
    // TODO: Free companies' estates, later on down the road.
    pub fn add_house(
        &mut self,
        game_data: &mut GameData,
        the_house_id: HouseId,
        for_owner_id: u64,
    ) {
        use schema::house::dsl::*;
        use schema::house_exterior::dsl::*;
        use schema::house_interior::dsl::*;

        let the_id = i64::from(the_house_id);
        let the_owner = for_owner_id as i64;
        let the_appeal_tags = serde_json::to_string(&[HousingAppealTag::None; 3]).unwrap();

        let the_house = models::House {
            house_id: the_id,
            owner_id: the_owner,
            appeal_tags: the_appeal_tags,
            is_locked: true,
            ..Default::default()
        };

        diesel::insert_into(house)
            .values(the_house)
            .execute(&mut self.connection)
            .unwrap();

        let the_exterior = models::HouseExterior {
            house_id: the_id,
            ..Default::default()
        };

        diesel::insert_into(house_exterior)
            .values(the_exterior)
            .execute(&mut self.connection)
            .unwrap();

        // If this estate is an actual house, we need to pick an appropriate default region-specific interior.
        let the_house_style = if the_house_id.is_house() {
            if let Some(plot_size) = game_data.get_plot_size(
                the_house_id.territory_type_id,
                the_house_id.unit.apartment_division_plot_index as u32,
            ) && let Some(the_style) =
                internal_interior_style(the_house_id.territory_type_id, plot_size)
            {
                the_style
            } else {
                1 // Default to a small Limsa cottage interior if something goes wrong
            }
        } else {
            0 // If it's not a house, we still need to set it, so we'll set it to an invalid value which isn't checked elsewhere.
        };

        let the_interior = models::HouseInterior {
            house_id: the_id,
            house_style: the_house_style,
            ..Default::default()
        };

        diesel::insert_into(house_interior)
            .values(the_interior)
            .execute(&mut self.connection)
            .unwrap();
    }

    // Removes a house from the database.
    // TODO: Eventually, also shared tenants and the ban list
    pub fn remove_house(&mut self, the_house_id: HouseId, for_owner_id: u64) {
        use schema::house::dsl::*;
        use schema::house_exterior::dsl::*;
        use schema::house_interior::dsl::*;

        let the_id = i64::from(the_house_id);

        diesel::delete(house_exterior.filter(schema::house_exterior::house_id.eq(the_id)))
            .execute(&mut self.connection)
            .unwrap();

        diesel::delete(house_interior.filter(schema::house_interior::house_id.eq(the_id)))
            .execute(&mut self.connection)
            .unwrap();

        diesel::delete(
            house
                .filter(schema::house::house_id.eq(the_id))
                .filter(owner_id.eq(for_owner_id as i64)),
        )
        .execute(&mut self.connection)
        .unwrap();
    }

    // Modifies a house interior's information, such as its inventories (TODO!), orchestrion song, or details.
    pub fn modify_interior(
        &mut self,
        the_house_id: HouseId,
        the_details: Option<kawari::ipc::zone::HousingInteriorDetails>,
        song_id: Option<u32>,
    ) {
        use schema::house_interior::dsl::*;

        let the_id = i64::from(the_house_id);

        if let Some(the_details) = the_details {
            diesel::update(house_interior)
                .filter(house_id.eq(the_id))
                .set(details.eq(serde_json::to_string(&the_details).unwrap()))
                .execute(&mut self.connection)
                .unwrap();
        }

        if let Some(song_id) = song_id {
            diesel::update(house_interior)
                .filter(house_id.eq(the_id))
                .set(orchestrion_song.eq(song_id as i32))
                .execute(&mut self.connection)
                .unwrap();
        }
    }

    // Modifies a house exterior's information, such as its inventories (TODO!) or details.
    pub fn modify_exterior(
        &mut self,
        the_house_id: HouseId,
        the_details: Option<kawari::ipc::zone::HouseExterior>,
    ) {
        use schema::house_exterior::dsl::*;

        let the_id = i64::from(the_house_id);

        if let Some(the_details) = the_details {
            diesel::update(house_exterior)
                .filter(house_id.eq(the_id))
                .set(details.eq(serde_json::to_string(&the_details).unwrap()))
                .execute(&mut self.connection)
                .unwrap();
        }
    }

    /// Sets the estate's name, displayed in EstateProfile and in the ward selection menu.
    pub fn set_estate_name(&mut self, the_house_id: HouseId, the_name: String) {
        use schema::house::dsl::*;
        let the_id = i64::from(the_house_id);

        diesel::update(house)
            .filter(house_id.eq(the_id))
            .set(house_name.eq(the_name))
            .execute(&mut self.connection)
            .unwrap();
    }

    /// Sets the estate's greeting message, displayed in EstateProfile.
    pub fn set_estate_greeting(&mut self, the_house_id: HouseId, the_greeting: String) {
        use schema::house::dsl::*;
        let the_id = i64::from(the_house_id);

        diesel::update(house)
            .filter(house_id.eq(the_id))
            .set(house_greeting.eq(the_greeting))
            .execute(&mut self.connection)
            .unwrap();
    }

    /// Sets the estate's HousingAppealTags, displayed in EstateProfile.
    pub fn set_estate_appealtags(
        &mut self,
        the_house_id: HouseId,
        the_tags: [HousingAppealTag; 3],
    ) {
        use schema::house::dsl::*;
        let the_id = i64::from(the_house_id);

        let tags_string = serde_json::to_string(&the_tags).unwrap_or_default();
        diesel::update(house)
            .filter(house_id.eq(the_id))
            .set(appeal_tags.eq(tags_string))
            .execute(&mut self.connection)
            .unwrap();
    }

    /// Sets the estate's locked status.
    pub fn set_estate_guest_access(&mut self, the_house_id: HouseId, locked: bool) {
        use schema::house::dsl::*;
        let the_id = i64::from(the_house_id);

        diesel::update(house)
            .filter(house_id.eq(the_id))
            .set(is_locked.eq(locked))
            .execute(&mut self.connection)
            .unwrap();
    }

    /// Sets the estate's friend teleportable status. This is different from simply having a mini-aetheryte on the premesis.
    pub fn set_estate_friend_teleportable(
        &mut self,
        the_house_id: HouseId,
        friends_can_teleport: bool,
    ) {
        use schema::house::dsl::*;
        let the_id = i64::from(the_house_id);

        diesel::update(house)
            .filter(house_id.eq(the_id))
            .set(friend_teleportable.eq(friends_can_teleport))
            .execute(&mut self.connection)
            .unwrap();
    }

    // Returns an OwnedHousing containing properties the given content id owns or has estates shared with.
    pub fn find_owned_housing(&mut self, for_content_id: u64, force_all: bool) -> OwnedHousing {
        use schema::house::dsl::*;

        let mut owned_housing = OwnedHousing::default();

        if let Ok(the_houses) = house
            .filter(owner_id.eq(for_content_id as i64))
            .select(models::House::as_select())
            .load(&mut self.connection)
        {
            for estate in the_houses {
                let the_house_id = HouseId::from(estate.house_id);

                // If we're not forcing returning them all, skip estates that are owned but not claimed for purposes of the fake lotto
                if !force_all && estate.house_type == 0 && !the_house_id.unit.apartment_flag {
                    continue;
                }

                // TODO: Don't hardcode the LandFlags
                if the_house_id.unit.apartment_flag {
                    owned_housing.apartment = LandData {
                        id: the_house_id,
                        land_flags: LandFlag::ESTATE_HALL_BUILT | LandFlag::TELEPORTABLE,
                        ..Default::default()
                    };
                } else {
                    owned_housing.personal = LandData {
                        id: the_house_id,
                        land_flags: LandFlag::ESTATE_HALL_BUILT | LandFlag::TELEPORTABLE,
                        ..Default::default()
                    };
                    // TODO: Free company estate, shared estates
                }
            }
        }

        owned_housing
    }

    /// Sets the housing sequence for this estate. Used to advance the lottery state.
    pub fn set_housing_sequence(&mut self, for_house_id: HouseId, sequence: i32) {
        let the_id = i64::from(for_house_id);
        use schema::house::dsl::*;
        diesel::update(house)
            .filter(house_id.eq(the_id))
            .set(house_type.eq(sequence))
            .execute(&mut self.connection)
            .unwrap();
    }

    /// Returns the appeal tags for this estate.
    pub fn find_appeal_tags(&mut self, for_house_id: HouseId) -> [HousingAppealTag; 3] {
        let house_details = self.find_house(for_house_id).unwrap_or_default();
        let tags: [HousingAppealTag; 3] =
            serde_json::from_str(&house_details.appeal_tags).unwrap_or_default();

        tags
    }

    /// Returns the estate's interior style. This helps determine which zone id the server should spawn when entering a house.
    pub fn find_estate_style(&mut self, the_house_id: HouseId) -> Option<i32> {
        use schema::house_interior::dsl::*;
        let the_id = i64::from(the_house_id);

        if let Ok(the_style) = house_interior
            .filter(house_id.eq(the_id))
            .select(house_style)
            .first::<i32>(&mut self.connection)
        {
            return Some(the_style);
        }

        None
    }

    pub fn find_estate_type(&mut self, the_house_id: HouseId) -> EstateType {
        use schema::house::dsl::*;
        let the_id = i64::from(the_house_id);

        if let Ok(house_info) = house
            .filter(house_id.eq(the_id))
            .first::<House>(&mut self.connection)
        {
            if the_house_id.is_house() {
                if house_info.is_free_company {
                    EstateType::FreeCompanyEstate
                } else {
                    EstateType::PersonalEstate
                }
            } else if the_house_id.is_apartment() {
                EstateType::ApartmentRoom
            } else {
                EstateType::PersonalChambers
            }
        } else if the_house_id.is_apartment_lobby() {
            EstateType::ApartmentBuilding
        } else {
            EstateType::Unknown
        }
    }

    /// Returns the first open apartment room number in a given ward & division, or None if the building is full.
    pub fn find_first_vacant_apartment(
        &mut self,
        ward_zone_id: u16,
        ward_index: u8,
        want_subdivision: bool,
    ) -> Option<u16> {
        use schema::house::dsl::*;

        // Basic sanity check to ensure this zone is a housing zone and this ward is in range (0-29 since there are 30 wards)
        if internal_housing_row(ward_zone_id).is_none() || (ward_index > 29) {
            return None;
        }

        let mut found_apartments = Vec::new();

        if let Ok(the_estates) = house
            .select(models::House::as_select())
            .load(&mut self.connection)
        {
            // First, find all of the apartments in this division.
            for estate in the_estates {
                let the_house_id = HouseId::from(estate.house_id);
                let in_subdivision = the_house_id.unit.apartment_division_plot_index == 1;

                if !the_house_id.is_apartment()
                    || (the_house_id.ward_index != ward_index)
                    || (the_house_id.territory_type_id != ward_zone_id)
                    || (in_subdivision && !want_subdivision)
                {
                    continue;
                }
                found_apartments.push(the_house_id.room_number);
            }

            // Finally, if possible, report the first open room. If every room is taken/found, `.find` will return None.
            let room_numbers: [u16; 90] = std::array::from_fn(|i| (i + 1) as u16); // Room numbers always start from 1, room 0 is the lobby.
            return room_numbers
                .iter()
                .find(|number| !found_apartments.contains(number))
                .copied();
        }

        None
    }

    /// Returns `ApartmentBuildingState`s for both of a ward's divisions.
    pub fn find_apartment_building_states(
        &mut self,
        ward_zone_id: u16,
        ward_index: u8,
    ) -> Option<(ApartmentBuildingState, ApartmentBuildingState)> {
        use schema::house::dsl::*;

        // Basic sanity check to ensure this zone is a housing zone and this ward is in range (0-29 since there are 30 wards)
        if internal_housing_row(ward_zone_id).is_none() || (ward_index > 29) {
            return None;
        }

        let mut main_apt_count = 0;
        let mut sub_apt_count = 0;

        if let Ok(the_estates) = house
            .select(models::House::as_select())
            .load(&mut self.connection)
        {
            for estate in the_estates {
                let the_house_id = HouseId::from(estate.house_id);

                // Only interested in relevant apartments here
                if !the_house_id.is_apartment()
                    || (the_house_id.ward_index != ward_index)
                    || (the_house_id.territory_type_id != ward_zone_id)
                {
                    continue;
                }

                let in_subdivision = the_house_id.unit.apartment_division_plot_index == 1;

                if in_subdivision {
                    main_apt_count += 1;
                } else {
                    sub_apt_count += 1;
                }
            }

            // Finally, set the states based on what we found.
            // For now, we intentionally only send Isfull and None and not the full suite of `ApartmentBuildingState`s due to a client quirk:
            // If the player DOES NOT own an apartment in this division -> the ApartmentBuildingState is treated as the enum as usual and will accept any value sent. However, due to this, it's pointless to send anything but IsFull because the client automatically changes to the IsOwn or IsOwnAndFull icon.
            // if the player DOES own an apartment in this division -> the ApartmentBuildingState is casted to a bool and is used to determine if the apartment building is full.
            // In the future, if a client update addresses this, then we can easily update accordingly.
            let mut states = (ApartmentBuildingState::None, ApartmentBuildingState::None);
            let max_apartments_per_division = 90; // Retail caps it at 90 currently, but the client understands up to 512.
            let main_division_full = main_apt_count == max_apartments_per_division;
            let sub_division_full = sub_apt_count == max_apartments_per_division;

            states.0 = if main_division_full {
                ApartmentBuildingState::IsFull
            } else {
                ApartmentBuildingState::None
            };

            states.1 = if sub_division_full {
                ApartmentBuildingState::IsFull
            } else {
                ApartmentBuildingState::None
            };

            return Some(states);
        }

        None
    }

    /// Returns a Vec of `ApartmentListEntry` for a given ward and division. Used to build an ApartmentList.
    pub fn find_apartments_in_ward(
        &mut self,
        game_data: &mut GameData,
        ward_zone_id: u16,
        ward_index: u8,
        starting_room_index: u16,
        want_subdivision: bool,
    ) -> Vec<ApartmentListEntry> {
        use schema::house::dsl::*;

        let mut division_apartments = vec![ApartmentListEntry::default(); 90];

        if let Ok(the_estates) = house
            .select(models::House::as_select())
            .load(&mut self.connection)
        {
            for estate in the_estates {
                let the_house_id = HouseId::from(estate.house_id);

                let in_subdivision = the_house_id.unit.apartment_division_plot_index == 1;

                if !the_house_id.is_apartment()
                    || (the_house_id.ward_index != ward_index)
                    || (the_house_id.territory_type_id != ward_zone_id)
                    || (want_subdivision && !in_subdivision)
                {
                    continue;
                }

                let resident_online_status_mask =
                    self.determine_online_status_mask(estate.owner_id);
                let player_info = self.get_player_entry(game_data, estate.owner_id);
                let housing_appeal = self.find_appeal_tags(the_house_id);

                let room_index = (the_house_id.room_number as usize).saturating_sub(1); // Room number minus 1 since they start at 1
                division_apartments[room_index] = ApartmentListEntry {
                    resident_online_status_mask,
                    resident_zone_id: player_info.zone_id,
                    visitors_permitted: !estate.is_locked,
                    housing_appeal,
                    resident_name: player_info.name.clone(),
                    apartment_description: estate.house_greeting,
                    ..Default::default()
                };
            }
        }

        let starting_index = (starting_room_index as usize).saturating_sub(1);
        if starting_index < division_apartments.len() {
            return division_apartments[starting_index..]
                .iter()
                .take(ApartmentListEntry::COUNT)
                .cloned()
                .collect();
        }

        vec![ApartmentListEntry::default(); ApartmentListEntry::COUNT]
    }
}
