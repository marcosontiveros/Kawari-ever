use crate::common::{read_string, write_string};

use binrw::binrw;

#[binrw]
#[derive(Debug, Default, Clone)]
pub struct LogMessageTextParameters {
    /// Index into the LogMessage Excel sheet.
    pub log_message: u32,

    /// First integer parameter.
    pub param1: u32,

    /// Second integer parameter.
    pub param2: u32,

    /// Text parameter.
    #[brw(pad_size_to = 28)]
    #[br(count = 28)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub text: String,
}
