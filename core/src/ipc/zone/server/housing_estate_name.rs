use binrw::binrw;

use crate::common::{HouseId, SHORT_NAME_MAX_LENGTH, read_string, write_string};

#[binrw]
#[derive(Debug, Default, Clone)]
pub struct HousingEstateName {
    pub id: HouseId,

    #[brw(pad_size_to = SHORT_NAME_MAX_LENGTH)]
    #[br(count = SHORT_NAME_MAX_LENGTH)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    #[brw(pad_after = 3)]
    pub name: String,
}
