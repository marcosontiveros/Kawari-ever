use binrw::binrw;

use crate::{
    common::{EstateType, HouseId, read_string, write_string},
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

/// Represents an occupied housing plot.
#[binrw]
#[derive(Debug, Default, Clone)]
pub struct EstateProfile {
    pub id: HouseId,

    /// Can be either a character ID or an FC ID
    pub owner_id: u64,

    pub unk1: u32,

    /// This represents the icon on the ward map.
    pub house_icon: EstateProfileIcon,

    /// The size of the plot.
    pub house_size: PlotSize,

    /// The type of estate.
    pub estate_type: EstateType,

    #[brw(pad_size_to = 21)]
    #[br(count = 21)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub estate_name: String,

    pub unk3: u16,

    /// Contains the estate's short message/greeting.
    #[brw(pad_size_to = 193)]
    #[br(count = 193)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub estate_greeting: String,

    /// Contains the name of the owning character, or the full FC name if FC owned
    #[brw(pad_size_to = 31)]
    #[br(count = 31)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub owner_name: String,

    /// Contains the Tag of the owning FC, empty if the plot is player owned.
    #[brw(pad_size_to = 6)]
    #[br(count = 6)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub fc_tag: String,

    pub unk4: u8,

    /// The estate's housing appeal tags/points of interest.
    pub tags: [HousingAppealTag; 3],
}
