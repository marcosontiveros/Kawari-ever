use crate::{
    common::HouseId,
    ipc::zone::server::{read_bool_from, write_bool_as},
};
use binrw::binrw;

#[binrw]
#[derive(Debug, Default, Clone)]
pub struct HousingEstateGuestAccessSettings {
    #[br(map = read_bool_from::<u8>)]
    #[bw(map = write_bool_as::<u8>)]
    pub entrance_access: bool,

    #[br(map = read_bool_from::<u8>)]
    #[bw(map = write_bool_as::<u8>)]
    #[brw(pad_after = 6)]
    pub teleportation: bool,

    pub id: HouseId,
}
