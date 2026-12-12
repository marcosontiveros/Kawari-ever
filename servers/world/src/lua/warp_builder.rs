use mlua::{FromLua, Lua, LuaSerdeExt, UserData, UserDataMethods, Value};

use kawari::{
    common::{HouseId, Position, WarpType},
    config::get_config,
    ipc::zone::{PlayerVisibility, PrepareZoningFlag},
};

use crate::common::{TerritoryTypeLocation, WarpInfo, WarpTarget};

#[derive(Clone, Debug, Default)]
pub struct WarpBuilder {
    info: WarpInfo,
    housing_ward: Option<(u16, u32, u16)>,
    aetheryte: Option<u32>,
    position: Option<Position>,
    rotation: Option<f32>,
    territory_type: Option<u16>,
    pop_range: Option<u32>,
    house: Option<HouseId>,
    warp: Option<u32>,
}

impl WarpBuilder {
    pub fn build(&self) -> WarpInfo {
        let mut info = self.info.clone();
        if let Some(id) = self.aetheryte {
            info.target = WarpTarget::Aetheryte(id);
        }
        if let Some(id) = self.territory_type {
            if let Some(pop_range) = self.pop_range {
                info.target = WarpTarget::TerritoryType {
                    territory_type_id: id,
                    location: TerritoryTypeLocation::PopRange(pop_range),
                };
            } else {
                info.target = WarpTarget::TerritoryType {
                    territory_type_id: id,
                    location: TerritoryTypeLocation::PositionRotation {
                        position: self.position,
                        rotation: self.rotation,
                    },
                };
            }
        }
        if let Some(house) = self.house {
            info.target = WarpTarget::House(house);
        }
        if let Some((territory_type_id, pop_range_id, ward)) = self.housing_ward {
            info.target = WarpTarget::HousingWard {
                territory_type_id,
                pop_range_id,
                ward,
            };
        }

        info
    }
}

impl UserData for WarpBuilder {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method_mut("with_vfx", |_, this, vfx_id: u16| {
            this.info.vfx_id = vfx_id;
            Ok(())
        });
        methods.add_method_mut("with_type", |_, this, warp_type: WarpType| {
            this.info.warp_type = warp_type;
            Ok(())
        });
        methods.add_method_mut(
            "with_visibility",
            |_, this, visibility: PlayerVisibility| {
                this.info.player_visibility = visibility;
                Ok(())
            },
        );
        methods.add_method_mut("with_flags", |_, this, flags: u8| {
            this.info.flags = PrepareZoningFlag::from_bits(flags).unwrap_or_default();
            Ok(())
        });
        methods.add_method_mut(
            "to_housing_ward",
            |_, this, (territory_id, pop_range_id, ward): (u16, u32, u16)| {
                this.housing_ward = Some((territory_id, pop_range_id, ward));
                Ok(())
            },
        );
        methods.add_method_mut("to_aetheryte", |_, this, id: u32| {
            this.aetheryte = Some(id);
            Ok(())
        });
        methods.add_method_mut("with_position", |lua, this, position: Value| {
            this.position = Some(lua.from_value(position)?);
            Ok(())
        });
        methods.add_method_mut("with_rotation", |_, this, rotation: f32| {
            this.rotation = Some(rotation);
            Ok(())
        });
        methods.add_method_mut("to_territory_type", |_, this, id: u16| {
            this.territory_type = Some(id);
            Ok(())
        });
        methods.add_method_mut("with_pop_range", |_, this, id: u32| {
            this.pop_range = Some(id);
            Ok(())
        });
        methods.add_method_mut(
            "to_house",
            |_, this, (zone_id, ward_index, plot_index): (u16, u8, u8)| {
                let config = get_config();
                let house_id =
                    HouseId::from_plot_ids(zone_id, ward_index, plot_index, config.world.world_id);
                this.house = Some(house_id);
                Ok(())
            },
        );
        methods.add_method_mut(
            "to_apartment",
            |_, this, (zone_id, ward_index, room_number, in_subdivision): (u16, u8, u16, bool)| {
                let config = get_config();
                let house_id = HouseId::from_apartment_ids(
                    zone_id,
                    ward_index,
                    room_number,
                    config.world.world_id,
                    in_subdivision,
                );
                this.house = Some(house_id);
                Ok(())
            },
        );
        methods.add_method_mut("to_warp", |_, this, id: u32| {
            this.warp = Some(id);
            Ok(())
        });
    }
}

impl FromLua for WarpBuilder {
    fn from_lua(value: Value, _: &Lua) -> mlua::Result<Self> {
        match value {
            Value::UserData(ud) => Ok(ud.borrow::<Self>()?.clone()),
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        common::{TerritoryTypeLocation, WarpTarget},
        lua::KawariLua,
    };
    use glam::Vec3A;

    use super::*;

    #[test]
    fn test_build_aetheryte() {
        let lua = KawariLua::new();

        assert_eq!(
            lua.0
                .load(
                    r#"local builder = WarpBuilder()
                       builder:with_type(WARP_TYPE_TELEPORT)
                       builder:with_visibility(PLAYER_VISIBILITY_HIDE)
                       builder:with_flags(PREPARE_ZONING_FLAG_UNK2 | PREPARE_ZONING_FLAG_PRESERVE_COMPANION)
                       builder:to_aetheryte(1)
                       return builder"#
                )
                .call::<WarpBuilder>(())
                .unwrap()
                .build(),
            WarpInfo {
                target: WarpTarget::Aetheryte(1),
                vfx_id: 0,
                loading_screen_vfx_id: 0,
                warp_type: WarpType::Teleport,
                player_visibility: PlayerVisibility::Hide,
                fade_out_length: 1,
                flags: PrepareZoningFlag::UNK2 | PrepareZoningFlag::PRESERVE_COMPANION
            },
        );
    }

    #[test]
    fn test_build_position_rotation() {
        let lua = KawariLua::new();

        assert_eq!(
            lua.0
                .load(
                    r#"local builder = WarpBuilder()
                       builder:with_position({ x = 0.0, y = 40.0, z = 0.0 })
                       builder:with_rotation(5.0)
                       builder:to_territory_type(128)
                       return builder"#
                )
                .call::<WarpBuilder>(())
                .unwrap()
                .build(),
            WarpInfo {
                target: WarpTarget::TerritoryType {
                    territory_type_id: 128,
                    location: TerritoryTypeLocation::PositionRotation {
                        position: Some(Position(Vec3A::from_array([0.0, 40.0, 0.0]))),
                        rotation: Some(5.0),
                    }
                },
                vfx_id: 0,
                loading_screen_vfx_id: 0,
                warp_type: WarpType::Normal,
                player_visibility: PlayerVisibility::Keep,
                fade_out_length: 1,
                flags: PrepareZoningFlag::default()
            },
        );
    }

    #[test]
    fn test_build_pop_range() {
        let lua = KawariLua::new();

        assert_eq!(
            lua.0
                .load(
                    r#"local builder = WarpBuilder()
                       builder:with_pop_range(45)
                       builder:to_territory_type(128)
                       return builder"#
                )
                .call::<WarpBuilder>(())
                .unwrap()
                .build(),
            WarpInfo {
                target: WarpTarget::TerritoryType {
                    territory_type_id: 128,
                    location: TerritoryTypeLocation::PopRange(45),
                },
                vfx_id: 0,
                loading_screen_vfx_id: 0,
                warp_type: WarpType::Normal,
                player_visibility: PlayerVisibility::Keep,
                fade_out_length: 1,
                flags: PrepareZoningFlag::default()
            },
        );
    }

    #[test]
    fn test_build_housing_ward() {
        let lua = KawariLua::new();

        assert_eq!(
            lua.0
                .load(
                    r#"local builder = WarpBuilder()
                       builder:to_housing_ward(1, 2, 128)
                       return builder"#
                )
                .call::<WarpBuilder>(())
                .unwrap()
                .build(),
            WarpInfo {
                target: WarpTarget::HousingWard {
                    territory_type_id: 1,
                    pop_range_id: 2,
                    ward: 128,
                },
                vfx_id: 0,
                loading_screen_vfx_id: 0,
                warp_type: WarpType::Normal,
                player_visibility: PlayerVisibility::Keep,
                fade_out_length: 1,
                flags: PrepareZoningFlag::default()
            },
        );
    }

    #[test]
    fn test_build_house() {
        use kawari::config::get_config;
        let lua = KawariLua::new();
        let world_id = get_config().world.world_id;

        assert_eq!(
            lua.0
                .load(
                    r#"local builder = WarpBuilder()
                       builder:to_house(65535, 0, 0)
                       return builder"#
                )
                .call::<WarpBuilder>(())
                .unwrap()
                .build(),
            WarpInfo {
                target: WarpTarget::House(HouseId::from_plot_ids(65535, 0, 0, world_id)),
                vfx_id: 0,
                loading_screen_vfx_id: 0,
                warp_type: WarpType::Normal,
                player_visibility: PlayerVisibility::Keep,
                fade_out_length: 1,
                flags: PrepareZoningFlag::default()
            },
        );
    }

    #[test]
    fn test_build_apartment() {
        use kawari::config::get_config;
        let lua = KawariLua::new();
        let world_id = get_config().world.world_id;

        assert_eq!(
            lua.0
                .load(
                    r#"local builder = WarpBuilder()
                       builder:to_apartment(65535, 0, 0, false)
                       return builder"#
                )
                .call::<WarpBuilder>(())
                .unwrap()
                .build(),
            WarpInfo {
                target: WarpTarget::House(HouseId::from_apartment_ids(
                    65535, 0, 0, world_id, false
                )),
                vfx_id: 0,
                loading_screen_vfx_id: 0,
                warp_type: WarpType::Normal,
                player_visibility: PlayerVisibility::Keep,
                fade_out_length: 1,
                flags: PrepareZoningFlag::default()
            },
        );
    }
}
