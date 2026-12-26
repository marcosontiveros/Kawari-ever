use crate::{
    common::{CHAR_NAME_MAX_LENGTH, HouseId, read_string, write_string},
    ipc::zone::EstateRightsholdersEnabledFlag,
};

use binrw::binrw;

#[binrw]
#[derive(Debug, Default, Clone)]
pub struct HousingEstateRightsholders {
    pub id: HouseId,

    #[brw(pad_after = 3)]
    pub flags: EstateRightsholdersEnabledFlag,

    #[brw(pad_size_to = CHAR_NAME_MAX_LENGTH)]
    #[br(count = CHAR_NAME_MAX_LENGTH)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub main_rightsholder_name: String,

    #[brw(pad_size_to = CHAR_NAME_MAX_LENGTH)]
    #[br(count = CHAR_NAME_MAX_LENGTH)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub secondary_rightsholder_first_name: String,

    #[brw(pad_size_to = CHAR_NAME_MAX_LENGTH)]
    #[br(count = CHAR_NAME_MAX_LENGTH)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub secondary_rightsholder_second_name: String,

    #[brw(pad_size_to = CHAR_NAME_MAX_LENGTH)]
    #[br(count = CHAR_NAME_MAX_LENGTH)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub secondary_rightsholder_third_name: String,

    /// Technically read by the client, but it's not fully valid. Should always be 0
    #[brw(pad_size_to = CHAR_NAME_MAX_LENGTH)]
    #[br(count = CHAR_NAME_MAX_LENGTH)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    #[brw(pad_after = 4)]
    pub unknown_rightsholder_name: String,

    pub main_rightsholder_content_id: u64,
    pub secondary_rightsholder_first_content_id: u64,
    pub secondary_rightsholder_second_content_id: u64,
    pub secondary_rightsholder_third_content_id: u64,
    /// Technically read by the client, but it's not fully valid. Should always be 0
    pub unknown_rightsholder_content_id: u64,
}
