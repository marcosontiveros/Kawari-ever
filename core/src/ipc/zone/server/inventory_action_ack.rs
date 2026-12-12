use binrw::binrw;
use strum_macros::FromRepr;

use crate::common::ContainerType;

#[binrw]
#[brw(repr = u8)]
#[repr(u8)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TradingAction {
    #[default]
    Unknown0 = 0,
    /// Some ack to tell the client that the target can't trade at this time
    Cancel = 2,
    /// Literally does nothing.
    Unknown8 = 8,
    Unknown21 = 21,
    /// Some ack to let the client proceed with the trade sequence
    Proceed = 22,
    Unknown38 = 38,
    /// Does the same thing as `Unknown38`.
    Unknown39 = 39,
}

#[binrw]
#[derive(Debug, Clone, Default, Copy, PartialEq, FromRepr)]
#[brw(repr = u8)]
#[repr(u8)]
pub enum InventoryActionAckAction {
    /// Sets InventoryManager.EquippedItemsInventoryType on the client.
    SetEquippedItemsInventoryType = 3,
    /// Seen right after purchasing something with currency.
    Discard = 6,
    /// The operation opcode/type when moving an item to an emtpy slot in the inventory.
    #[default]
    General = 7,
    /// Seen during a trade.
    Trading = 10,
}

#[binrw]
#[derive(Clone, Debug)]
pub struct InventoryActionAck {
    /// Only used when `action` is `Trading`. Retail seems to fill this in some other cases anyway.
    pub context_id: u32,
    /// What kind of action this is.
    pub action: InventoryActionAckAction,
    /// Only used when `action` is `Trading`.
    #[brw(pad_after = 2)] // not read
    pub trading_action: TradingAction,
    /// Only used when `action` is `SetEquippedItemsInventoryType`.
    #[brw(pad_after = 6)] // not read
    pub equipped_items_inventory_type: ContainerType,
}

impl Default for InventoryActionAck {
    fn default() -> Self {
        Self {
            context_id: 0xFFFF,
            action: Default::default(),
            trading_action: Default::default(),
            equipped_items_inventory_type: Default::default(),
        }
    }
}
