use binrw::binrw;
use bitflags::bitflags;
use serde_derive::{Deserialize, Serialize};
use strum_macros::{Display, EnumIter, FromRepr};

use crate::common::WarpType;

#[binrw]
#[derive(Clone, Copy, Eq, PartialEq, Default)]
pub struct PrepareZoningFlag(u8);

bitflags! {
    impl PrepareZoningFlag: u8 {
        /// If set, the text that usually indicates the territory name is not shown.
        const HIDE_TERRITORY_NAME = 0x1;
        /// Unknown effect.
        const UNK2 = 0x2;
        /// Unknown effect.
        const UNK4 = 0x4;
        /// If set, the companion does not play a visible and loud despawn animation. May have additional undocumented effects.
        const PRESERVE_COMPANION = 0x8;
        /// Unknown effect.
        const UNK16 = 0x10;
    }
}

impl std::fmt::Debug for PrepareZoningFlag {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        bitflags::parser::to_writer(self, f)
    }
}

#[binrw]
#[brw(repr = u8)]
#[repr(u8)]
#[derive(
    Debug, Eq, PartialEq, Clone, Copy, Default, Display, Deserialize, Serialize, FromRepr, EnumIter,
)]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE")]
pub enum PlayerVisibility {
    /// The player character is untouched.
    #[default]
    Keep = 0,
    /// The player character is hidden, but actual behavior may vary.
    Hide = 1,
    /// Unknown, does something to the player's mount.
    FadeOut = 2,
}

#[cfg(feature = "server")]
impl mlua::IntoLua for PlayerVisibility {
    fn into_lua(self, _: &mlua::Lua) -> mlua::Result<mlua::Value> {
        Ok(mlua::Value::Integer(self as i64))
    }
}

#[cfg(feature = "server")]
impl mlua::FromLua for PlayerVisibility {
    fn from_lua(value: mlua::Value, _: &mlua::Lua) -> mlua::Result<Self> {
        match value {
            mlua::Value::Integer(integer) => Ok(Self::from_repr(integer as u8).unwrap()),
            _ => Err(mlua::Error::UserDataTypeMismatch),
        }
    }
}

#[derive(Debug, Clone, Default)]
#[binrw]
pub struct PrepareZoning {
    /// If non-zero, prints this log message to the chat. Index into the LogMessage Excel sheet.
    pub log_message: u32,
    /// Affects what's displayed on the loading screen. Index into the TerritoryType Excel sheet.
    pub territory_type_id: u16,
    /// If non-zero, begins playing this VFX. Index into the VFX Excel sheet.
    pub vfx_id: u16,
    /// If non-zero, uses this VFX as the loading screen background. Index into the VFX Excel sheet.
    pub loading_screen_vfx_id: u16,
    /// The kind of warp.
    ///
    /// Must match what's sent in ActorSetPos (if applicable) otherwise stuff like EnterTerritoryEvent fails and the client is confused.
    pub warp_type: WarpType,
    /// If and how the player character should be hidden.
    pub player_visibility: PlayerVisibility,
    /// How long it takes for the fade out animation to complete. The time scale is unknown, but it's shorter than seconds.
    ///
    /// If set to 0xFF (255) then the screen never fades out.
    pub fade_out_length: u8,
    /// Miscellaneous flags.
    #[brw(pad_after = 2)] // not read
    pub flags: PrepareZoningFlag,
}
