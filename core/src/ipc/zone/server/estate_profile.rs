use binrw::binrw;

use crate::{
    common::{
        EstateType, HouseId, LONG_COMMENT_MAX_LENGTH, SHORT_NAME_MAX_LENGTH, read_string,
        write_string,
    },
    ipc::zone::{HousingAppealTag, PlotSize},
};

/// The icon to be displayed by the EstateProfile.
#[binrw]
#[brw(repr = u8)]
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default)]
pub enum EstateProfileIcon {
    /// Yellow house icon. No visitors are allowed.
    #[default]
    NoVisitors = 0,
    /// Blue house icon. Visitors are permitted.
    VisitorsAllowed = 1,
    /// The plot is claimed, but no estate has been built yet.
    EstateNotBuilt = 2,
}

/// Represents a profile describing numerous details about an occupied plot or apartment room.
#[binrw]
#[derive(Debug, Default, Clone)]
pub struct EstateProfile {
    pub id: HouseId,

    /// Can be either a character's content ID or an FC ID.
    pub owner_id: u64,

    pub unk1: u32,

    /// This represents the icon on the ward map. For apartments, it's a yellow door when locked, and a blue door when open.
    pub house_icon: EstateProfileIcon,

    /// The size of the plot. For apartments this is set to 5 (for the apartment building?), which implies this field is casted to an EstateType when necessary.
    pub house_size: PlotSize,

    /// The type of estate.
    pub estate_type: EstateType,

    /// Contains the estate's name.
    #[brw(pad_size_to = SHORT_NAME_MAX_LENGTH)]
    #[br(count = SHORT_NAME_MAX_LENGTH)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub estate_name: String,

    pub unk2: u16,

    /// Contains the estate's short message/greeting.
    #[brw(pad_size_to = LONG_COMMENT_MAX_LENGTH)]
    #[br(count = LONG_COMMENT_MAX_LENGTH)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub estate_greeting: String,

    /// Contains the name of the owning character, or the full FC name if FC owned
    #[brw(pad_size_to = 31)]
    #[br(count = 31)] // TODO: Look at why we can't use CHAR_NAME_MAX_LENGTH here, something is likely off in this struct
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub owner_name: String,

    /// Contains the Tag of the owning FC, empty if the plot is player owned.
    #[brw(pad_size_to = 6)]
    #[br(count = 6)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub fc_tag: String,

    pub unk3: u8,

    /// The estate's housing appeal tags/points of interest.
    pub tags: [HousingAppealTag; 3],
}
