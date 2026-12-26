use crate::ipc::zone::House;
use binrw::binrw;

#[binrw]
#[derive(Clone, Copy, Debug, Default)]
pub struct UpdateHouse {
    #[brw(pad_after = 4)]
    pub plot_index: u32,
    pub house: House,
}

impl UpdateHouse {
    pub const SIZE: usize = 48;
}

#[cfg(test)]
mod tests {
    use crate::common::ensure_size;

    use super::*;

    #[test]
    fn chara_info_size() {
        ensure_size::<UpdateHouse, { UpdateHouse::SIZE }>();
    }
}
