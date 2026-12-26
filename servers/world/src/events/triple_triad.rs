use async_trait::async_trait;
use kawari::{
    common::CharacterMode,
    ipc::zone::{ServerZoneIpcData, ServerZoneIpcSegment},
};

use crate::{Event, EventHandler, ZoneConnection, lua::LuaPlayer};

/// For triple triad matches.
#[derive(Debug)]
pub struct TripleTriadEventHandler;

impl Default for TripleTriadEventHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl TripleTriadEventHandler {
    pub fn new() -> Self {
        Self {}
    }
}

#[async_trait]
impl EventHandler for TripleTriadEventHandler {
    async fn on_yield(
        &self,
        event: &Event,
        connection: &mut ZoneConnection,
        scene: u16,
        yield_id: u8,
        _results: &[i32],
        player: &mut LuaPlayer,
    ) {
        if scene == 0 && yield_id == 0 {
            // Send match info?
            let ipc = ServerZoneIpcSegment::new(ServerZoneIpcData::UnkTripleTriad {
                handler_id: event.id,
                unk1: [
                    0, 0, 5, 0, 11, 0, 0, 0, 0, 2, 12, 4, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 22, 0, 0,
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                ],
            });
            connection.send_ipc_self(ipc).await;

            player.resume_event(scene, 0, Vec::new());
        }
    }

    fn character_mode(&self) -> CharacterMode {
        CharacterMode::TripleTriad
    }
}
