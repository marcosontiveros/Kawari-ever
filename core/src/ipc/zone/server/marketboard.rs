use binrw::binrw;

use crate::common::{CHAR_NAME_MAX_LENGTH, read_string, write_string};

// TODO: what about favorites and wishlists?
#[binrw]
#[derive(Debug, Clone, Default)]
pub struct MarketBoardItem {
    /// Index into the Item Excel sheet.
    pub item_id: u32,
    /// How many offers of this item are available.
    pub count: u32,
}

impl MarketBoardItem {
    pub const SIZE: usize = 8;
}

#[binrw]
#[derive(Debug, Clone, Default)]
pub struct MarketBoardItems {
    /// The items contained in this search result.
    #[br(count = Self::COUNT)]
    #[brw(pad_size_to = Self::COUNT * MarketBoardItem::SIZE)]
    pub items: Vec<MarketBoardItem>,
    /// Sequence number for this search result.
    pub sequence1: u32,
    #[brw(pad_after = 2)] // empty
    pub sequence2: u16,
}

impl MarketBoardItems {
    pub const COUNT: usize = 21;
}

#[binrw]
#[derive(Debug, Clone, Default)]
pub struct MarketBoardHistoryEntry {
    /// Always seems to be zero?
    pub unk1: u16,
    /// In Gil.
    pub price: u32,
    /// UNIX timestamp in seconds.
    pub timestamp: u32,
    /// How many items were sold.
    pub quantity: u32,
    /// Indicates whether the item is high quality.
    pub high_quality: u16,
    /// Name of the retainer.
    #[brw(pad_size_to = CHAR_NAME_MAX_LENGTH)]
    #[br(count = CHAR_NAME_MAX_LENGTH)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub name: String,
}

impl MarketBoardHistoryEntry {
    pub const SIZE: usize = 48;
}

#[binrw]
#[derive(Debug, Clone, Default)]
pub struct MarketBoardHistory {
    /// Index into the Item Excel sheet.
    pub item_id: u16,
    #[brw(pad_after = 6)] // padding
    #[br(count = Self::COUNT)]
    #[brw(pad_size_to = MarketBoardHistoryEntry::SIZE * Self::COUNT)]
    pub entries: Vec<MarketBoardHistoryEntry>,
}

impl MarketBoardHistory {
    pub const COUNT: usize = 20;
}

#[binrw]
#[derive(Debug, Clone, Default)]
pub struct MarketBoardOfferingEntry {
    pub listing_id: u64,
    pub retainer_id: u64,
    pub content_id: u64,
    pub artisan_id: u64,
    pub unit_price: u32,
    pub total_tax: u32,
    pub quantity: u32,
    pub item_id: u32,
    pub container_index: u16,
    pub durability: u16,
    pub unk2: [u8; 18],
    /// Name of the retainer.
    #[brw(pad_size_to = CHAR_NAME_MAX_LENGTH)]
    #[br(count = CHAR_NAME_MAX_LENGTH)]
    #[br(map = read_string)]
    #[bw(map = write_string)]
    pub name: String,
    // Empty?
    #[br(count = 32)]
    #[brw(pad_size_to = 32)]
    pub unk3: Vec<u8>,
    /// If the item is high quality.
    pub high_quality: u8,
    pub unk4: [u8; 2],
    /// Index into the Town Excel sheet.
    pub town: u8,
    pub unk5: [u8; 6],
}

impl MarketBoardOfferingEntry {
    pub const SIZE: usize = 144;
}

#[binrw]
#[derive(Debug, Clone, Default)]
pub struct MarketBoardOfferings {
    /// Offers for this item.
    #[br(count = Self::COUNT)]
    #[brw(pad_size_to = MarketBoardOfferingEntry::SIZE * Self::COUNT)]
    pub entries: Vec<MarketBoardOfferingEntry>,
    /// When >0, the client sends another RequestMarketBoardOffers..
    pub remaining_count: u8,
    /// The start index of this page of offers.
    pub start_index: u8,
    /// The request ID.
    #[brw(pad_after = 5)] // not used, padding
    pub request_id: u8,
}

impl MarketBoardOfferings {
    pub const COUNT: usize = 10;
}

#[binrw]
#[derive(Debug, Clone, Default)]
pub struct BoughtMarketBoardItem {
    pub item_id: u32,
    pub unk1: u32,
    pub unk2: u32,
    pub unk3: u32,
}

#[cfg(test)]
mod tests {
    use crate::common::ensure_size;

    use super::*;

    #[test]
    fn marketboard_item_size() {
        ensure_size::<MarketBoardItem, { MarketBoardItem::SIZE }>();
    }

    #[test]
    fn marketboard_history_size() {
        ensure_size::<MarketBoardHistoryEntry, { MarketBoardHistoryEntry::SIZE }>();
    }

    #[test]
    fn marketboard_offering_size() {
        ensure_size::<MarketBoardOfferingEntry, { MarketBoardOfferingEntry::SIZE }>();
    }
}
