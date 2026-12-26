use crate::{
    common::{HouseId, PlotState, read_string, write_string},
    ipc::zone::{HousingAppealTag, PlotSize, PurchaseType, TenantType},
};
use binrw::binrw;
use bitflags::bitflags;
use physis::layer::WardDivision;

/// Represents information on a housing ward. Seen when the client opens the housing ward menu from a city aetheryte or ferry skipper.
#[binrw]
#[derive(Clone, Debug, Default)]
pub struct HousingWardInfo {
    /// Information about this housing ward: its zone id, its world id, and which ward number.
    pub id: HouseId,

    /// Information about all 60 houses in this ward, including appeal tags, plot pricing info (if it's unowned), etc.
    #[br(count = HousingWardSummaryItem::COUNT)]
    #[brw(pad_size_to = HousingWardSummaryItem::COUNT * HousingWardSummaryItem::SIZE)]
    pub house_summaries: Vec<HousingWardSummaryItem>,
    /// Which purchase system the main division uses.
    pub main_division_purchase_type: PurchaseType,
    /// Which purchase system the sub division uses.
    pub sub_division_purchase_type: PurchaseType,
    /// Types of tenants allowed in the main division.
    pub main_division_tenant_type: TenantType,
    /// Types of tenants allowed in the sub division.
    #[brw(pad_after = 4)] // Likely empty/padding
    pub sub_division_tenant_type: TenantType,
}

/// Represents flags describe the state of a plot.
#[binrw]
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct HousingWardSummaryItemFlags(u8);

bitflags! {
    impl HousingWardSummaryItemFlags: u8 {
        const PLOT_OWNED = 1 << 0;
        const VISITORS_ALLOWED = 1 << 1;
        const HAS_SEARCH_COMMENT = 1 << 2;
        const HOUSE_BUILT = 1 << 3;
        const OWNED_BY_FC = 1 << 4;
    }
}

impl std::fmt::Debug for HousingWardSummaryItemFlags {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        bitflags::parser::to_writer(self, f)
    }
}

/// Represents brief information about an individual plot in the ward.
#[binrw]
#[derive(Clone, Debug, Default)]
pub struct HousingWardSummaryItem {
    /// How much the plot costs, in gil.
    pub plot_price: u32,
    /// Various flags describing the state of the plot & estate: if it's owned, if visitors are allowed, if it has a greeting, etc.
    pub flags: HousingWardSummaryItemFlags,
    /// Tags that describe things of interest for this house: if it's a venue, if it has a message book, and so on.
    pub tags: [HousingAppealTag; 3],
    /// The name of the estate owner's character or free company.
    #[brw(pad_size_to = 32)]
    #[br(count = 32)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub name: String,
}

impl HousingWardSummaryItem {
    pub const SIZE: usize = 40;
    pub const COUNT: usize = 60;
}

#[binrw]
#[derive(Clone, Copy, Debug, Default)]
pub struct WardMapInfoFlags(u8);

bitflags! {
    impl WardMapInfoFlags: u8 {
        /// This plot is owned (won't display the auction icon).
        const HAS_OWNER = 1;
        /// This plot belongs to a free company.
        const IS_FREE_COMPANY = 2;
    }
}

/// The actual marker/icon data an individual plot.
#[binrw]
#[derive(Clone, Copy, Debug, Default)]
pub struct WardMapInfo {
    pub state: PlotState,
    pub size: PlotSize,
    pub flags: WardMapInfoFlags,
}

/// The current state of the apartment building.
/// See <https://github.com/aers/FFXIVClientStructs/blob/main/FFXIVClientStructs/FFXIV/Client/Game/Housing/OutdoorTerritory.cs>
#[binrw]
#[brw(repr = u8)]
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ApartmentBuildingState {
    #[default]
    None = 0,
    /// The apartment building has no more units for purchase.
    IsFull = 1,
    /// The apartment building has the player's apartment.
    IsOwn = 2,
    /// The apartment building is both full and has the player's apartment.
    IsOwnAndFull = 3,
}

#[binrw]
#[derive(Clone, Copy, Debug, Default)]
pub struct WardDivisionInfo {
    pub apartment_building_state: ApartmentBuildingState,
    pub ward_division: WardDivision,
}

#[binrw]
#[derive(Clone, Copy, Debug, Default)]
pub struct UpdateMapMarkersForWardDivision {
    #[brw(pad_after = 1)]
    pub ward_division_info: WardDivisionInfo,
    #[brw(pad_after = 3)]
    pub info: [WardMapInfo; 30],
}

#[cfg(test)]
mod tests {
    use crate::common::ensure_size;

    use super::*;

    #[test]
    fn housing_ward_size() {
        ensure_size::<HousingWardSummaryItem, { HousingWardSummaryItem::SIZE }>();
    }
}
