use binrw::binrw;

use crate::common::HandlerId;

#[binrw]
#[derive(Debug, Clone, Default)]
pub struct EventYieldHandler<const MAX_PARAMS: usize> {
    pub handler_id: HandlerId,
    pub scene: u16,
    /// Seems to be a custom ID (emitted internally by an EventHandler on the client.)
    pub yield_id: u8,
    #[br(temp)]
    #[bw(calc = params.len() as u8)]
    pub num_results: u8,
    #[brw(pad_size_to = std::mem::size_of::<i32>() * MAX_PARAMS)]
    #[brw(pad_after = if MAX_PARAMS == 255 { 4 } else { 0 })]
    #[br(count = num_results)]
    pub params: Vec<i32>,
}
