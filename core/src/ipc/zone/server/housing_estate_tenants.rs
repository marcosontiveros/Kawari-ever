use crate::{
    common::{SharedEstateFlag, read_string, write_string},
    ipc::zone::server::{read_bool_from, write_bool_as},
};
use binrw::binrw;

#[binrw]
#[derive(Debug, Default, Clone)]
pub struct EstateTenant {
    pub content_id: u64,
    pub shared_estate_flags: SharedEstateFlag,

    #[brw(pad_size_to = 39)]
    #[br(count = 39)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub name: String,
}

#[binrw]
#[derive(Debug, Default, Clone)]
pub struct HousingEstateTenants {
    /// If true, the client opened the "Estate Holder Rights Settings" submenu, otherwise, the "Shared Estate Settings" menu was opened.
    #[br(map = read_bool_from::<u8>)]
    #[bw(map = write_bool_as::<u8>)]
    #[brw(pad_after = 7)]
    pub estate_holder_rights_submenu: bool,

    pub tenants: [EstateTenant; 3],
}
