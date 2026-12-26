use crate::{common::HouseId, ipc::zone::HousingAppealTag};
use binrw::binrw;

#[binrw]
#[derive(Debug, Default, Clone)]
pub struct HousingEstateTags {
    pub id: HouseId,

    #[brw(pad_after = 5)]
    pub tags: [HousingAppealTag; 3],
}
