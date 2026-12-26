use binrw::binrw;
use bitflags::bitflags;
use strum_macros::FromRepr;

#[cfg(feature = "server")]
use serde_derive::{Deserialize, Serialize};

use crate::common::{HouseId, LONG_COMMENT_MAX_LENGTH, read_string, write_string};

#[binrw]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StrategyBoard {
    /// Apparently compressed data. Completely unknown what's in here, but it seems the server doesn't care about it, unless we want to document it someday!
    #[br(count = 1176)]
    #[brw(pad_size_to = 1176)]
    data: Vec<u8>,
}

#[binrw]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StrategyBoardUpdate {
    /// Unknown data for now. The server seems not to care about it, unless we want to document it someday!
    #[br(count = 64)]
    #[brw(pad_size_to = 64)]
    data: Vec<u8>,
}

/// Represents circle/Fellowship activity tags that players set for Fellowships they've created, or tags that can be used to search for Fellowships to join.
#[binrw]
#[brw(repr = u16)]
#[repr(u16)]
#[derive(Clone, Debug, Default)]
pub enum FellowshipActivityTag {
    #[default]
    None = 0,
    RolePlaying = 1,
    PlayerEvents = 2,
    MakingFriends = 3,
    NoviceSupport = 4,
    Casual = 5,
    Hardcore = 6,
    Leveling = 7,
    Battle = 8,
    Crafting = 9,
    Gathering = 10,
    Housing = 11,
    Hunts = 12,
    TreasureHunt = 13,
    PvP = 14,
    Fishing = 15,
    DomanMahjong = 16,
    Performance = 17,
    Glamours = 18,
    GroupPose = 19,
    TripleTriad = 20,
    Collectables = 21,
    Chatting = 22,
}

/// Represents housing appeal tags that players can set for their owned housing.
#[binrw]
#[repr(u8)]
#[brw(repr = u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, FromRepr)]
#[cfg_attr(feature = "server", derive(Deserialize, Serialize))]
pub enum HousingAppealTag {
    #[default]
    None = 0,
    Emporium = 1,
    Boutique = 2,
    DesignerHome = 3,
    MessageBook = 4,
    Tavern = 5,
    Eatery = 6,
    ImmersiveExperience = 7,
    Cafe = 8,
    Aquarium = 9,
    Sanctum = 10,
    Venue = 11,
    Florist = 12,
    Unknown = 13, // blank in the sheet...
    Library = 14,
    PhotoStudio = 15,
    HauntedHouse = 16,
    Atelier = 17,
    Bathhouse = 18,
    Garden = 19,
    FarEastern = 20,
    VisitorsWelcome = 21,
    Bakery = 22,
    UnderRenovation = 23,
    ConcertHall = 24,
}

/// Represents the size of a housing plot.
#[binrw]
#[repr(u8)]
#[brw(repr = u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, FromRepr)]
pub enum PlotSize {
    /// Small housing plot.
    #[default]
    Small = 0,
    /// Medium housing plot.
    Medium = 1,
    /// Large housing plot.
    Large = 2,
    /// An apartment building. This mainly exists for Kawari because we can't easily cast between PlotSize and EstateType (see the EstateProfile opcode).
    ApartmentBuilding = 5,
}

/// Represents the purchase system used for a plot.
/// FCFS hasn't been used since the addition of Empyreum in 6.0.
#[binrw]
#[brw(repr = u8)]
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PurchaseType {
    #[default]
    Unavailable = 0,

    /// First come, First served
    FCFS = 1,

    Lottery = 2,
}

/// Represents the allowed type of tenant for a specific plot or entire ward.
#[binrw]
#[brw(repr = u8)]
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TenantType {
    #[default]
    Any = 0,

    FreeCompany = 1,

    Personal = 2,
}

/// Represents the type of bid the player made on a specific plot during the *current* lottery cycle.
#[binrw]
#[brw(repr = u8)]
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlotLottoBidType {
    #[default]
    None = 0, // Presumed

    FreeCompany = 1,

    Personal = 2,
}

/// Represents the result of the bid the player placed on a specific plot during the *current* lottery cycle.
#[binrw]
#[brw(repr = u8)]
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlotLottoResult {
    #[default]
    None = 0, // Presumed, may not exist?
    Unknown = 1, // Presumed along with None/0, may not exist?
    /// The player won the bid on this plot.
    BidWon = 2,
    /// The player won the bid on this plot but failed to claim their victory in time, and thus has forfeited it.
    BidForfeited = 3,
    /// The player lost the bid on this plot.
    BidLost = 4,
    /// The player failed to claim their plot refund in time.
    RefundExpired = 5,
}

/// Represents the availability of a specific plot during the *current* lottery cycle.
#[binrw]
#[brw(repr = u8)]
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvailabilityType {
    /// Plot does not participate in current lottery cycle.
    #[default]
    Unavailable = 3,

    /// Plot is available for bidding.
    Available = 1,

    /// Plot participated in lottery cycle, no more bidding allowed.
    InResultsPeriod = 2,
}

/// Contains the greeting text for a specific occupied plot.
#[binrw]
#[derive(Debug, Default, Clone)]
pub struct HousingEstateGreeting {
    pub id: HouseId,

    #[brw(pad_size_to = LONG_COMMENT_MAX_LENGTH)]
    #[br(count = LONG_COMMENT_MAX_LENGTH)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    #[brw(pad_after = 7)]
    pub greeting: String,
}

#[binrw]
#[derive(Clone, Copy, Eq, PartialEq, Default)]
pub struct EstateRightsholdersEnabledFlag(u8);

bitflags! {
    impl EstateRightsholdersEnabledFlag : u8 {
        const MAIN_RIGHTSHOLDER = 0x1;
        const SECONDARY_RIGHTSHOLDER_FIRST = 0x2;
        const SECONDARY_RIGHTSHOLDER_SECOND = 0x4;
        const SECONDARY_RIGHTSHOLDER_THIRD = 0x8;
        /// Always enabled.
        const UNKOWN_RIGHTSHOLDER = 0x10;
    }
}

impl std::fmt::Debug for EstateRightsholdersEnabledFlag {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        bitflags::parser::to_writer(self, f)
    }
}

#[binrw]
#[derive(Clone, Copy, Eq, PartialEq, Default)]
pub struct OptionalExteriorFixtureFlag(u8);

bitflags! {
    impl OptionalExteriorFixtureFlag : u8 {
        const ROOF_DECORATION = 0x1;
        const EXTERIOR_WALL_DECORATION = 0x2;
        const PLACARD = 0x4;
        const FENCE = 0x8;
    }
}

impl std::fmt::Debug for OptionalExteriorFixtureFlag {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        bitflags::parser::to_writer(self, f)
    }
}
