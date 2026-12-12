use std::time::Instant;

use kawari::{
    common::{HandlerId, ObjectId},
    ipc::zone::{ActionRequest, ServerZoneIpcSegment},
};

use crate::ClientId;

#[derive(Debug, Clone)]
pub enum QueuedTaskData {
    CastAction {
        request: ActionRequest,
        /// Currently means if it has a cast bar.
        interruptible: bool,
    },
    LoseStatusEffect {
        effect_id: u16,
        effect_param: u16,
        effect_source_actor_id: ObjectId,
    },
    /// Fade out a dead actor.
    DeadFadeOut {
        actor_id: ObjectId,
        respawn_layout_id: Option<u32>,
    },
    /// Despawn a dead actor.
    DeadDespawn {
        actor_id: ObjectId,
        respawn_layout_id: Option<u32>,
    },
    /// Complete an EventAction
    CastEventAction { target: ObjectId },
    /// Make a fish bite.
    FishBite,
    /// Retail defeats an enemy (message, EXP, quest updates) 2 seconds after it dies.
    EnemyDefeated {
        enemy_actor_id: ObjectId,
        killer_actor_id: ObjectId,
        base_id: u32,
        name_id: u32,
        level: u8,
    },
    /// A player's EventAction (interaction bar) in a quest finished.
    PlayerEventActionFinished,
    /// Seal a boss wall.
    SealBossWall { id: u32, place_name: u32 },
    /// Generically send a packet segment, only used for `do_change_zone`. Don't abuse this as a generic task, you almost certainly want to create a new variant.
    PacketSegment { segment: ServerZoneIpcSegment },
    /// Used by directors since its tough to fit this into the director logic.
    WarpToPopRange { zone_id: u16, id: u32 },
    /// Reset a player's action combo status.
    ResetCombo,
    /// Respawn a new mob.
    RespawnMob { layout_id: u32 },
    /// Ends a FATE.
    EndFate { fate_id: u32 },
    /// Terminates a director.
    TerminateDirector { handler_id: HandlerId },
}

impl QueuedTaskData {
    /// Name of this task, used by the watchdog.
    pub fn name(&self) -> &'static str {
        match self {
            Self::CastAction { .. } => "task CastAction",
            Self::LoseStatusEffect { .. } => "task LoseStatusEffect",
            Self::DeadFadeOut { .. } => "task DeadFadeOut",
            Self::DeadDespawn { .. } => "task DeadDespawn",
            Self::CastEventAction { .. } => "task CastEventAction",
            Self::FishBite { .. } => "task FishBite",
            Self::EnemyDefeated { .. } => "task EnemyDefeated",
            Self::PlayerEventActionFinished => "task PlayerEventActionFinished",
            Self::SealBossWall { .. } => "task SealBossWall",
            Self::PacketSegment { .. } => "task PacketSegment",
            Self::WarpToPopRange { .. } => "task WarpToPopRange",
            Self::ResetCombo { .. } => "task ResetCombo",
            Self::RespawnMob { .. } => "task RespawnMob",
            Self::EndFate { .. } => "task EndFate",
            Self::TerminateDirector { .. } => "task TerminateDirector",
        }
    }
}

#[derive(Debug, Clone)]
pub struct QueuedTask {
    pub point: Instant,
    pub from_id: ClientId,
    pub from_actor_id: ObjectId,
    pub data: QueuedTaskData,
}

impl PartialEq for QueuedTask {
    fn eq(&self, other: &Self) -> bool {
        self.point == other.point
            && self.from_id == other.from_id
            && self.from_actor_id == other.from_actor_id
    }
}
