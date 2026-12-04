use binrw::binrw;

/// Layout confirmed from a retail capture (patch 7.58) of Way of the Marauder's kill counters.
/// Note that it doesn't match the client's in-memory `QuestWork` from FFXIVClientStructs.
#[binrw]
#[derive(Debug, Clone, Copy, Default)]
pub struct ActiveQuest {
    pub id: u16,
    pub sequence: u8,
    pub flags: u8,
    /// The ClassJob the quest was accepted with (3 for Marauder in the capture), set from acceptance onwards.
    pub accept_classjob: u8,
    /// Always zero in the capture.
    pub unk: [u8; 5],
    /// Quest-specific variables (UI8A to UI8F), used for things like kill counters.
    pub variables: [u8; 6],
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

    /// From a retail capture of Way of the Marauder (quest 311) after killing a Lost Lamb:
    /// Wharf Rats 3/3, Little Ladybugs 3/3, Lost Lambs 1/3, accepted as a Marauder.
    #[test]
    fn active_quest_retail_layout() {
        use binrw::BinRead;

        let bytes = [
            0x37, 0x01, 0x02, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x23, 0x13, 0x00, 0x00,
            0x00, 0x00,
        ];
        let quest = ActiveQuest::read_le(&mut std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(quest.id, 311);
        assert_eq!(quest.sequence, 2);
        assert_eq!(quest.accept_classjob, 3);
        assert_eq!(quest.variables, [0x23, 0x13, 0, 0, 0, 0]);
    }
}
