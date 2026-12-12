use crate::common::{read_string, write_string};

use binrw::binrw;

#[binrw]
#[derive(Debug, Default, Clone)]
pub struct LogMessageTargetTextParameters {
    /// First integer parameter.
    #[brw(pad_before = 8)]
    pub param1: u32,

    /// Second integer parameter.
    pub param2: u32,

    /// TODO: Document possible values.
    /// Values 1 and 2 do something else afterwards in code, didn't see a packet with these values yet.
    /// Value 4 is seen when updating an estate's rightsholders.
    pub log_type: u32,

    /// Index into the LogMessage Excel sheet.
    pub log_message: u32,

    /// Only used when target_name is not null.
    /// Unused (0) when adding someone as a tenant to an estate.
    pub target_sex: u8,

    /// If null, then the log_message will be displayed normally without any parameters.
    /// If not null, then this, target_sex, and the parameters will be used.
    #[brw(pad_size_to = 39)]
    #[br(count = 39)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub target_name: String,
}
