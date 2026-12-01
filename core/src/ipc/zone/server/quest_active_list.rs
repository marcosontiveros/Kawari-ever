use binrw::binrw;

/// Matches the client's `QuestWork` (minus its 8 byte header), see FFXIVClientStructs.
#[binrw]
#[derive(Debug, Clone, Copy, Default)]
pub struct ActiveQuest {
    pub id: u16,
    pub sequence: u8,
    /// Bit 0 is "is priority", bits 1-2 the reward item index and bit 3 "is hidden".
    pub flags: u8,
    /// Quest-specific variables (UI8A to UI8F), used for things like kill counters.
    pub variables: [u8; 6],
    #[brw(pad_after = 5)] // padding
    pub accept_classjob: u8,
}

impl ActiveQuest {
    pub const SIZE: usize = 16;
}

#[binrw]
#[derive(Debug, Clone, Default)]
pub struct QuestActiveList {
    #[br(count = 30)]
    #[brw(pad_size_to = 30 * ActiveQuest::SIZE)]
    pub quests: Vec<ActiveQuest>,
}

#[cfg(test)]
mod tests {
    use crate::common::ensure_size;

    use super::*;

    #[test]
    fn active_quest_size() {
        ensure_size::<ActiveQuest, { ActiveQuest::SIZE }>();
    }
}
