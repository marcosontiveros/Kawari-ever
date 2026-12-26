use binrw::binrw;
use strum_macros::IntoStaticStr;

use crate::{
    common::{
        CharacterMode, CrestData, DirectorEvent, EquipDisplayFlag, EstateType, EventState,
        FateState, HandlerId, HouseId, ObjectId, ObjectTypeId, PlotState, SharedGroupTimelineState,
        read_bool_from, read_packed_float, write_bool_as, write_packed_float,
    },
    ipc::zone::{PlotSize, online_status::OnlineStatus, server::ContainerType},
};

#[binrw]
#[brw(repr = u32)]
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BaseStat {
    Health = 1,
    Mana = 3,
    GatheringPoints = 7,
    CraftingPoints = 8,
}

#[binrw]
#[derive(Debug, PartialEq, Clone)]
pub enum LiveEventType {
    /// "\[Item\] recorded in gathering log". Only prints the text, doesn't set the bitmask.
    #[brw(magic = 5u32)]
    RecordInGatheringLog {
        /// The actual Item ID, not the GathertingItem one.
        item_id: u32,
    },

    /// Begins a new crafting session.
    #[brw(magic = 8u32)]
    StartCraft {
        /// 0, 1, 2 plays an ActionTimeline (???) and 3, 4, 5 does something else?
        unk1: u32,
        unk2: u32,
        unk3: u32,
    },

    /// Ends the current crafting session.
    #[brw(magic = 12u32)]
    PlayAnimation {
        /// Index into the ActionTimeline Excel sheet.
        animation_start: u32,
        /// Index into the ActionTimeline Excel sheet.
        animation_end: u32,
    },

    /// Ends the current crafting session.
    #[brw(magic = 15u32)]
    EndCraft,

    /// Sets the main hand weapon model.
    #[brw(magic = 38u32)]
    SetMainHand { model_id: u32, unk1: u32, unk2: u32 },

    /// Sets the off hand weapon model.
    #[brw(magic = 39u32)]
    SetOffHand { model_id: u32, unk1: u32, unk2: u32 },

    #[doc(hidden)]
    Unknown {
        event: u32,
        param1: u32,
        param2: u32,
        param3: u32,
    },
}

#[binrw]
#[derive(Debug, PartialEq, Clone, IntoStaticStr)]
pub enum ActorControlCategory {
    #[brw(magic = 0u32)]
    ToggleWeapon {
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        shown: bool,
        /// This seems to always be set to 1. If set to another value, the animation glitches for other clients.
        unk_flag: u32,
        unk2: u32,
    },

    /// Sets auto-attack mode of this entity.
    #[brw(magic = 1u32)]
    SetAutoAttack {
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        auto_attack: bool,
    },

    /// Sets the character mode, such as for mounts.
    #[brw(magic = 2u32)]
    SetMode {
        #[brw(pad_size_to = 4)]
        mode: CharacterMode,
        mode_arg: u32,
    },

    /// Begins an event action.
    #[brw(magic = 3u32)]
    EventAction {
        /// Seems to be 1 to start it?
        unk1: u32,
        /// Index into the EventAction Excel sheet.
        id: u32,
    },

    /// Toggles whether an enemy has a red nameplate or not.
    #[brw(magic = 4u32)]
    SetBattle {
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        battle: bool,
    },

    /// Only plays the VFX and nothing else.
    #[brw(magic = 5u32)]
    ClassJobChangeVFX {
        /// Index into the ClassJob Excel sheet.
        classjob_id: u32,
    },

    /// Shows that this enemy was defeated in the log, and probably other stuff.
    #[brw(magic = 6u32)]
    Defeated { id1: ObjectId, id2: ObjectId },

    /// Only shows the floating message, it doesn't actually update your EXP!
    #[brw(magic = 7u32)]
    EXPFloatingMessage {
        /// The classjob ID to gain experience for.
        classjob_id: u32,
        /// The amount of EXP.
        amount: u32,
        /// Percentage of bonus EXP to display. Note that this *doesn't* apply it client-side, this is simply an indicator.
        bonus_percent: u32,
        /// The enemy that gave this EXP (0 for quest rewards and such). From a retail capture.
        source_actor_id: u32,
    },

    /// The kill chain message ("Chain 2"), sent before the EXP of the kill. From a retail capture.
    #[brw(magic = 12u32)]
    ExpChain {
        /// 0 for the first kill, then 1, 2...
        chain: u32,
        /// How long the next kill has to keep the chain going, in hundredths of a second
        /// (10000 for chain 0, then 2000 less for each one).
        window: u32,
    },

    /// A kill counted for a hunting log entry ("Wharf Rat 1/3"). From a retail capture.
    #[brw(magic = 542u32)]
    HuntingLogKill {
        /// The entry (MonsterNote row, like 30002).
        entry: u32,
        /// Which of its (up to 4) targets.
        target_index: u32,
        /// Kills so far.
        kills: u32,
        unk: u32,
    },

    /// A hunting log entry is complete. Its EXP reward comes right after. From a retail capture.
    #[brw(magic = 543u32)]
    HuntingLogEntryComplete {
        /// The entry (MonsterNote row, like 30002).
        entry: u32,
        /// The kills it needed (3 in every captured entry).
        needed: u32,
    },

    /// Only updates the UI, it's wiped on the next ClassInfo update.
    #[brw(magic = 8u32)]
    UnlockClass { classjob_id: u32 },

    /// Only updates the UI, it's wiped on the next ClassInfo update.
    #[brw(magic = 9u32)]
    SetLevel { classjob_id: u32, level: u32 },

    /// Shows the message and also updates some character data.
    /// It's also interesting in that it handles the in-between levels. So you can give it a level of 99 and it'll go through *each* level.
    #[brw(magic = 10u32)]
    LevelUpMessage {
        classjob_id: u32,
        level: u32,
        unk2: u32,
        unk3: u32,
    },

    #[brw(magic = 11u32)]
    Unk11 { unk1: ObjectId, unk2: u32 },

    /// Does what it says!
    #[brw(magic = 13u32)]
    SetBaseStat { base_stat: BaseStat, amount: u32 },

    /// Kills this actor, including playing an animation and setting HP/MP to zero.
    /// Does *not* change the state of the actor.
    #[brw(magic = 14u32)]
    Kill {
        /// Index into the ActionTimeline sheet. If 0, plays the default death animation.
        animation_id: u32,
    },

    #[brw(magic = 15u32)]
    CancelCast {
        unk1: u32,
        unk2: u32,
        /// Action ID of the cast being cancelled.
        action_id: u32,
    },

    /// Sets the current value of the cooldown timer.
    #[brw(magic = 16u32)]
    SetCooldownTimer {
        /// This corresponds to (CooldownGroup - 1) from the Action sheet.
        cooldown_group: u32,
        unk1: u32,
        unk2: u32,
    },

    /// Sets the upper bound of the cooldown timer. *Only* has an effect if the cooldown timer is actually running.
    #[brw(magic = 17u32)]
    SetCooldownTimerMax {
        /// This corresponds to (CooldownGroup - 1) from the Action sheet.
        cooldown_group: u32,
        /// Index in the Action Excel sheet.
        action_id: u32,
        /// 10 * milliseconds value.
        milliseconds: u32,
    },

    #[brw(magic = 20u32)]
    GainEffect {
        effect_id: u32,
        param: u32,
        source_actor_id: ObjectId,
    },

    #[brw(magic = 21u32)]
    LoseEffect {
        effect_id: u32,
        unk2: u32,
        source_actor_id: ObjectId,
    },

    #[brw(magic = 23u32)]
    FloatingNumberVFX {
        unk1: u32,
        /// See TargetEffectKind.
        kind: u32,
        amount: u32,
        object_id: ObjectId,
    },

    /// Updates the rested EXP bonus shown in the EXP bar.
    #[brw(magic = 24u32)]
    UpdateRestedExp { exp: u32 },

    #[brw(magic = 27u32)]
    Flee { speed: u16 },

    #[brw(magic = 34u32)]
    ShowLockonVfx {
        /// Index into the Lockon Excel sheet.
        id: u32,
        /// Who to show the lockon VFX on.
        target: ObjectId,
    },

    #[brw(magic = 38u32)]
    SetInvisibility {
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        invisible: bool,
    },

    /// Seen while dead actors fade away.
    #[brw(magic = 39u32)]
    DeadFadeOut,

    #[brw(magic = 41u32)]
    ToggleUnlock {
        /// Corresponds to an UnlockLink. Could be a spell, action, emote, etc.
        // See https://github.com/Haselnussbomber/HaselDebug/blob/main/HaselDebug/Tabs/UnlocksTabs/UnlockLinks/UnlockLinksTable.cs
        id: u32,
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
    },

    /// Unknown, retail sends it (with no values) right before an enemy's loot (`LootMessage`).
    #[brw(magic = 42u32)]
    LootIncoming,

    /// Sets the EXP, but doesn't display anything visually.
    #[brw(magic = 43u32)]
    SetEXP {
        classjob_id: u32,
        amount: u32,
        rested_exp: u32,
    },

    #[brw(magic = 50u32)]
    SetTarget,

    #[brw(magic = 58u32)]
    SetSoftTarget,

    /// Plays this character's idle animation, I guess?
    #[brw(magic = 60u32)]
    PlayIdleAnimation,

    // Sets the player's HP and seems to deal unique damage(?) Seen while falling off an Eden arena.
    #[brw(magic = 80u32)]
    DamageEffect {
        /// How much damage you take.
        amount: u32,
    },

    // Calls into many inventory-related functions, haven't looked too far yet.
    #[brw(magic = 84u32)]
    UnkInventoryRelated {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// Set the actor into a state of riding pillion.
    #[brw(magic = 89u32)]
    RidePillion {
        /// The target actor to bind to.
        target_actor_id: ObjectId,
        /// The target seat to ride on the mount.
        target_seat_index: u32,
    },

    #[brw(magic = 100u32)]
    InitDirector {
        /// The director to intiailize.
        handler_id: HandlerId,
        /// Content ID for this director. Can be 0xFFFF to indicate there should be an associated content ID.
        #[brw(pad_after = 2)] // padding
        content_id: u16,
        /// If set to 1, enables explorer mode. Probably does a lot more too!
        flags: u32,
    },

    #[brw(magic = 101u32)]
    TerminateDirector {
        /// The director to terminate.
        handler_id: HandlerId,
    },

    /// Updates the state for an event object.
    #[brw(magic = 106u32)]
    SetEventState { state: EventState },

    #[brw(magic = 109u32)]
    DirectorEvent {
        handler_id: HandlerId,
        #[br(args(handler_id))]
        event: DirectorEvent,
    },

    #[brw(magic = 123u32)]
    ShowScreenImage {
        /// Index into the ScreenImage Excel sheet.
        screen_image: u32,
        /// If INVALID_OBJECT_ID, the client will always show the ScreenImage. If not, it will only show if the client is targeting this actor.
        target_actor_id: ObjectId,
    },

    #[brw(magic = 131u32)]
    UnlockInstanceContent {
        /// Index into InstanceContent Excel sheet
        id: u32,
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
    },

    /// Calls into some GCSupply function, unsure what it does yet.
    #[brw(magic = 137u32)]
    UnkGCSupplyRelated {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// Unknown purpose, maybe positioning related?
    #[brw(magic = 138u32)]
    DisableEventPosRollback { handler_id: HandlerId },

    /// If enabled, the client sends UpdatePositionHandlerInstance. When disabled (the default) then regular UpdatePositionHandler packets instead.
    #[brw(magic = 142u32)]
    EnableInstancePositionHandler {
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        enabled: bool,
    },

    #[brw(magic = 142u32)]
    SetImmediateAction { unk1: u32 },

    #[brw(magic = 156u32)]
    ToggleAdventureUnlock {
        id: u32, // Index to Adventure sheet
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        all_vistas_recorded: bool,
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
    },

    #[brw(magic = 164u32)]
    ToggleAetherCurrentUnlock {
        id: u32, // Index to AetherCurrent sheet
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        attunement_complete: bool, // If true, then "Attunement Complete" will show in the Aether Currents menu, and screen_image_id will show on screen
        // padding, screen_image_id and zone_id are technically a single u32 in the client, but this is more readable
        padding: u8,
        screen_image_id: u16, // Index to ScreenImage sheet. Will only show if attunement_complete is true.
        zone_id: u8,          // Index to AetherCurrentCompFlgSet sheet.
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unk1: bool, // Same value as attunement_complete
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        show_flying_mounts_help: bool, // Will only be used if attunement_complete is true.
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        remove_aether_current: bool, // If true, attunement_complete, screen_image_id and show_flying_mounts_help will be ignored.
    },

    // Calls into some EventFramework function, haven't looked too far yet.
    #[brw(magic = 199u32)]
    UnkEventRelated {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    #[brw(magic = 200u32)]
    ZoneIn {
        /// When set to 1, it slowly fades the character in.
        warp_finish_anim: u32,
        /// When set to 1, it plays the effects *and* animation for raising.
        raise_anim: u32,
        /// If set to 110, then it plays the "we teleported here" animation.
        #[brw(pad_before = 4)] // empty
        unk1: u32,
    },

    #[brw(magic = 203u32)]
    TeleportStart {
        insufficient_gil: u32,
        aetheryte_id: u32,
    },

    /// The player is offered a teleport by someone in their party.
    #[brw(magic = 204u32)]
    TeleportOffered {
        /// If the player is ineligible for this teleport, it'll be set to true.
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        ineligible_for_teleport: bool,
        /// The destination aetheryte.
        aetheryte_id: u32,
        /// The party member who offered the teleport. It only affects the name of the offerer, getting it wrong shows either the wrong name or no name at all.
        party_member_index: u32,
    },

    /// Used for things like the water pads in Gold Saucer.
    #[brw(magic = 220u32)]
    ExecuteGimmickJump {
        /// Y position to land on.
        #[br(map = read_packed_float)]
        #[bw(map = write_packed_float)]
        landing_position_y: f32,
        /// X position to land on.
        #[br(map = read_packed_float)]
        #[bw(map = write_packed_float)]
        landing_position_x: f32,
        /// Z position to land on.
        #[br(map = read_packed_float)]
        #[bw(map = write_packed_float)]
        #[brw(pad_after = 2)] // empty
        landing_position_z: f32,
        /// Index into the GimmickJump Excel sheet.
        gimmick_jump_type: u32,
        unk1: u32,
    },

    /// Changes something in UpdatePositionHandler?
    #[brw(magic = 236u32)]
    MovementRelatedUnk { unk1: u32 },

    /// Updates the summoned status and time remaining of your chocobo companion.
    #[brw(magic = 253u32)]
    CompanionUpdate {
        /// When true, the chocobo is marked as "Summoned" in the Companion UI.
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        summoned: bool,
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        set_time_remaining: bool,
        /// In centiseconds. Only used if `set_time_remaining` is true, for some reason.
        time_remaining: u32,
        unk4: u32,
        unk5: u32,
        unk6: u32,
    },

    #[brw(magic = 254u32)]
    BuddyEquipUnlock {
        id: u32, // Index to BuddyEquip sheet
    },

    /// Also seen during Carbuncle spawning.
    #[brw(magic = 257u32)]
    SetupPet {
        /// The owner's actor ID.
        owner_id: ObjectId,
        /// Index into the Pet Excel sheet. If set to 0, hides the pet hotbar.
        pet_id: u32,
        /// The object ID of the pet.
        pet_actor_id: ObjectId,
        unk2: u32,
        unk3: u32,
    },

    /// Seen while dismissing your chocobo companion.
    #[brw(magic = 258u32)]
    DismissCompanion { unk1: u32 },

    /// Sets up "pets" like carbuncles.
    #[brw(magic = 260u32)]
    SetPetParameters {
        /// Index into the Pet Excel sheet. If set to 0, hides the pet hotbar.
        pet_id: u32,
        unk2: u32,
        unk3: u32,
        /// Usually 7?
        unk4: u32,
    },

    /// Seen while summoning your chocobo companion.
    #[brw(magic = 264u32)]
    UnkCompanionRelated {
        unk1: ObjectId,
        unk2: u32, // TODO: maybe object type?
    },

    #[brw(magic = 270u32)]
    MinionSpawnControl {
        /// When set to 0, the player's minion is despawned.
        minion_id: u32,
    },

    #[brw(magic = 271u32)]
    ToggleMinionUnlock {
        minion_id: u32,
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
    },

    #[brw(magic = 274u32)]
    UpdateHater { unk1: u32 },

    #[brw(magic = 295u32)]
    Pose { unk1: u32, pose: u32 },

    #[brw(magic = 263u32)]
    SetPetEntityId { unk1: u32 },

    #[brw(magic = 290u32)]
    Emote {
        /// The id of the emote.
        emote: u32,
        /// 0/false = text shown, 1/true = text hidden
        #[brw(pad_before = 4)] // blank
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        hide_text: bool,
    },

    /// Interrupts the currently playing emote.
    #[brw(magic = 291u32)]
    InterruptEmote,

    /// Generic catch-all for crafting/gathering actions.
    #[brw(magic = 300u32)]
    LiveEvent {
        #[brw(pad_size_to = 16)] // pad for LiveEvents that don't use all params
        event: LiveEventType,
    },

    #[brw(magic = 324u32)]
    SetCaughtFishBitmask { index: u32, value: u32 },

    #[brw(magic = 343u32)]
    SetCaughtSpearfishBitmask { index: u32, value: u32 },

    #[brw(magic = 378u32)]
    PlayerCurrency {
        unk1: u32,
        /// Index into the Item Excel sheet.
        item_id: u32,
        /// Max number of held currency.
        max_count: u32,
    },

    #[brw(magic = 384u32)]
    SetupGatheringPoint {
        /// Index into the GatheringPoint Excel sheet.
        id: u32,
        /// Index into the GatheringPointBase Excel sheet.
        base_id: u32,
        /// The level of this gathering node. This can be read from the GatheringPointBase Excel sheet.
        level: u32,
        /// Count column from the GatheringPoint Excel sheet.
        count: u32,
        /// The remaining count of this GatheringPoint.
        remaining_count: u32,
        /// Unknown purpose, only seen zero so far.
        unk1: u16,
        /// The gathering bonuses for this GatheringPoint.
        gathering_point_bonus: [u16; 2],
    },

    // Unsure what the purpose of this is, it's sent when someone else rides pillion on the player's mount
    #[brw(magic = 400u32)]
    PillionDriverRelatedUnk {
        target_seat_index: u32,
        from_actor_id: ObjectId,
    },

    /// Plays an animation for a NPC or player.
    #[brw(magic = 407u32)]
    PlayActionTimeline {
        /// See the ActionTimeline Excel sheet.
        timeline_id: u32,
    },

    /// Seen for giant clams.
    #[brw(magic = 409u32)]
    SetSharedGroupTimelineState {
        state: SharedGroupTimelineState,
        arg2: u32,        // unsued?
        object_type: u32, // If 0, then search for an EventObject using the ActorControl Entity ID
        layout_id: u32, // If arg3 is not 0, then search in g_Client::Game::Object::StandObjectManager_Instance using this layoutId
    },

    /// Plays an animation for a SharedGroup object.
    #[brw(magic = 410u32)]
    PlaySharedGroupTimeline { timeline_id: u32 },

    /// Sets the `companion_owner_id` for a this object.
    #[brw(magic = 417u32)]
    SetCompanionOwnerId { new_id: ObjectId },

    #[brw(magic = 500u32)]
    SetTitle { title_id: u32 },

    #[brw(magic = 501u32)]
    UnlockTitle { title_id: u32 },

    /// Sets or removes a marker on a given target (Ignore Target, Bind Target, etc.).
    #[brw(magic = 502u32)]
    ToggleSign {
        /// The ID of the sign to apply.
        sign_id: u32,
        /// The actor id of the player who marked the target.
        from_actor_id: ObjectId,
    },

    #[brw(magic = 503u32)]
    Unk503 { unk1: u32, unk2: ObjectId },

    #[brw(magic = 504u32)]
    SetStatusIcon { icon: OnlineStatus },

    #[brw(magic = 504u32)]
    SetLimitBreak {
        level: u32,
        amount: u32,
        limit_type: u32,
    },

    /// Controls *something* about limit breaks.
    #[brw(magic = 505u32)]
    UnkLimitBreakController {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    #[brw(magic = 507u32)]
    SetHomepoint { id: u32 },

    #[brw(magic = 509u32)]
    LearnTeleport {
        id: u32,
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
    },

    #[brw(magic = 510u32)]
    ToggleChocoboTaxiStandUnlock {
        id: u32, // id + 1179648 = Index to ChocoboTaxiStand sheet
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
    },

    #[brw(magic = 511u32)]
    MapMarkerUpdateBegin { flags: u32 },

    #[brw(magic = 512u32)]
    MapMarkerUpdateEnd,

    #[brw(magic = 516u32)]
    ToggleCutsceneSeen {
        id: u32, // Index to Cutscene sheet
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
    },

    /// Works like LogMessage, but internally it fills out some extra data using the player.
    /// TODO: Find out how can we trigger this in a way it works differently than LogMessage
    #[brw(magic = 517u32)]
    LogMessagePlayer {
        /// Index into the LogMessage Excel sheet.
        log_message: u32,
        param1: u32,
        param2: u32,
        param3: u32,
        param4: u32,
        param5: u32,
    },

    #[brw(magic = 519u32)]
    SetPartyMemberCutsceneFlags { actor_id: ObjectId, unk2: u32 },

    #[brw(magic = 521u32)]
    SetItemLevel { level: u32 },

    #[brw(magic = 533u32)]
    LogMessage {
        /// Index into the LogMessage Excel sheet.
        log_message: u32,
        /// All parameters are integers
        param1: u32,
        param2: u32,
        param3: u32,
        param4: u32,
        param5: u32,
    },

    /// Calls into some Achievement method, unsure what this does yet.
    #[brw(magic = 538u32)]
    UnkAchievementRelated {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// Calls into some MobHunt method, not sure what it does yet.
    #[brw(magic = 583u32)]
    UnkMobHuntRelated {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    #[brw(magic = 600u32)]
    AchievementProgress {
        id: u32,
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    #[brw(magic = 608u32)]
    SetEquipDisplayFlags { display_flag: EquipDisplayFlag },

    #[brw(magic = 609u32)]
    ToggleWireframeRendering(),

    #[brw(magic = 801u32)]
    GearSetEquipped { gearset_index: u32 },

    /// Multiple festivals can be set at the same time.
    #[brw(magic = 902u32)]
    SetFestival {
        festival1: u32,
        festival2: u32,
        festival3: u32,
        festival4: u32,
    },

    #[brw(magic = 903u32)]
    ToggleMountUnlock {
        /// From the Order column from the Excel row.
        order: u32,
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
        /// Row ID of the Mount Excel sheet.
        id: u32,
    },

    /// Sets some variable in QuestManager, unsure which yet.
    #[brw(magic = 907u32)]
    UnkQuestManagerRelated {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// For the Gold Saucer.
    #[brw(magic = 911u32)]
    UnkGoldSaucerRelated { unk1: u32 },

    /// For the Gold Saucer.
    #[brw(magic = 912u32)]
    SetWeeklyLotOffsetTime { offset_time: u32 },

    /// For the Gold Saucer.
    #[brw(magic = 914u32)]
    SetGoldSaucerFlags { flags: u32 },

    /// Forces the player off their current mount.
    #[brw(magic = 915u32)]
    Dismount { sequence: u32 },

    #[brw(magic = 919u32)]
    ToggleOrchestrionUnlock {
        song_id: u32, // Index to Orchestrion sheet
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
        item_id: u32, // Index to Item sheet
    },

    /// Calls some method in PlayerState, unsure what it does currently.
    #[brw(magic = 924u32)]
    UnkPlayerStateRelated {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// Unsure what this is for, but it's sent when riding as a passenger.
    #[brw(magic = 928u32)]
    PillionPassengerRelatedUnk { unk: u32 },

    // TODO: rename this again if it's apparent that it's not purely for the dismount animation, but it's what actually plays the animation when networked...
    // TODO: What do those 3 unks represent? They don't seem to matter to the client (dismounting still works even if they're all zero).
    #[brw(magic = 930u32)]
    PlayDismountAnimation { unk1: u32, unk2: u32, unk3: u32 },

    #[brw(magic = 931u32)]
    BeginContentsReplay {
        unk1: u32, // Always 1
    },

    #[brw(magic = 932u32)]
    EndContentsReplay {
        unk1: u32, // Always 1
    },

    #[brw(magic = 938u32)]
    ToggleOrnamentUnlock {
        id: u32, // Index to Ornament sheet
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
    },

    #[brw(magic = 940u32)]
    SetOrnament {
        /// Index into the Ornament Excel sheet.
        id: u32,
    },

    #[brw(magic = 944u32)]
    SetGlasses {
        // Guessed
        index: u32,
        /// Index into the Glasses Excel sheet.
        id: u32,
    },

    #[brw(magic = 945u32)]
    ToggleGlassesStyleUnlock {
        /// Index to GlassesStyle Excel sheet.
        id: u32,
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
    },

    /// The server instructs the client to open the estate construction permit selection menu, so the client can proceed with estate construction.
    #[brw(magic = 1001u32)]
    ShowConstructionPermitSelectionMenu { plot_index: u32 },

    /// The server responds to CT PlotEditingNotification. This is apparently used to acknowledge when the client is editing their plot.
    #[brw(magic = 1005u32)]
    PlotEditingNotificationResponse { plot_index: i8 },

    /// The server updates a map icon for the current ward. Seen when plot-or-apartment-building related events occur (buying plot).
    // TODO: Look through more captures of this, it likely also happens for locking/unlocking, demolishing, relinquishing, etc. It may also do more than just update some map icons.
    #[brw(magic = 1006u32)]
    UpdateWardMapIcon {
        /// Which plot to update. If an apartment building needs to be updated, the server uses 128 for the main division, and 129 for the sub division.
        plot_index: u8,
        /// The new state of the plot. For apartments, only None or UnownedLandOrApartmentsFull are used, with the latter indicating the building is full.
        plot_state: PlotState,
        /// The type of estate being updated. This also includes apartment buildings.
        estate_type: EstateType,
    },

    /// The server acknowledges the client's request to remove an item from the world and put it back into their inventory. Doesn't seem to have any values, but we should keep unknowns for now, just in case...
    #[brw(magic = 1009u32)]
    FurnitureRemovedToInventoryAck {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// The server sends the CrestData of a specified estate.
    /// Used when a plot is acquired, NOT relocated (in that case, UpdateHouse is used instead).
    /// And, when entering any housing interior (estate/workshop/apartment/lobby).
    #[brw(magic = 1010u32)]
    SetPlotCrest {
        #[bw(map = |x: &HouseId| i64::from(*x).rotate_left(32))]
        #[br(map = |x: i64| HouseId::from(x.rotate_left(32)))]
        house_id: HouseId,
        /// If an FC estate, then the crest will be the FC's. If not, then this will be the district's crest.
        #[bw(map = |x: &CrestData| i64::from(*x).rotate_left(32))]
        #[br(map = |x: i64| CrestData::from(x.rotate_left(32)))]
        crest_data: CrestData,
    },

    /// The server acknowledges the client's request to place an item. Doesn't seem to have any values, but we should keep unknowns for now, just in case...
    #[brw(magic = 1011u32)]
    FurniturePlacedAck {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// The server sends this after updating "Guest Access Settings" at the client's request.
    #[brw(magic = 1014u32)]
    UpdateEstateGuestAccessSettings {
        #[bw(map = |x: &HouseId| i64::from(*x).rotate_left(32))]
        #[br(map = |x: i64| HouseId::from(x.rotate_left(32)))]
        house_id: HouseId,
        /// This updates the house icon on the minimap accordingly
        #[br(map = read_bool_from::<u8>)]
        #[bw(map = write_bool_as::<u8>)]
        is_open: bool,
    },

    /// The server displays the Interior Furnishings menu for the client.
    #[brw(magic = 1015u32)]
    FurnitureMenu,

    /// The server acknowledges the client's request to translate (move or rotate) an item. The purpose of sending the item's container is unclear.
    #[brw(magic = 1017u32)]
    FurnitureTranslatedAck {
        /// What the furniture was stored in.
        storage_id: ContainerType,
        /// Seems to be the plot number of the interior being modified, or zero if in an apartment. Unknown purpose.
        plot_number: u16,
        /// The slot the furniture occupied.
        slot: u32,
    },

    /// Unknown purpose. Seen when vacating/destroying an apartment.
    #[brw(magic = 1023u32)]
    UnkHousingRelated1,

    /// Unknown purpose. Seen when both buying and destroying an apartment.
    #[brw(magic = 1024u32)]
    UnkHousingRelated2,

    /// The server sets the interior settings for an observing client.
    #[brw(magic = 1034u32)]
    InteriorSettingsForObserver {
        /// The light level set by the resident.
        light_level: u32,
        /// If SSAO should be enabled in this interior for furniture.
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        enable_ssao: bool,
    },

    /// The server sets the interior settings for the client who submitted them.
    #[brw(magic = 1035u32)]
    InteriorSettings {
        /// If the client should skip showing the "Room brightness set to {x}" text. The client also does its own check for this, so the server's version is largely redundant. It's set to true if the light level wasn't changed by the client.
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        skip_light_level_message: bool,
        /// The light level set by the client.
        light_level: u32,
        /// If SSAO should be enabled in this interior for furniture.
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        enable_ssao: bool,
    },

    /// The server informs the client what type of interior they're in. Seems to only be sent when in an apartment lobby.
    #[brw(magic = 1048u32)]
    SetHousingInteriorKind {
        #[bw(map = |x: &HouseId| i64::from(*x).rotate_left(32))]
        #[br(map = |x: i64| HouseId::from(x.rotate_left(32)))]
        house_id: HouseId,
        estate_type: EstateType,
    },

    #[brw(magic = 1049u32)]
    HousingEstateStoreroomStatus {
        placed_outdoor_maximum: u8,
        stored_outdoor: u8,
        placed_outdoor: u8,

        /// If false, the Outdoor number of the "Relocation Status" line in the UI will be red, alongside the "Unable to renovate." text showing.
        #[br(map = read_bool_from::<u8>)]
        #[bw(map = write_bool_as::<u8>)]
        relocation_status_outdoor_valid: bool,

        placed_indoor: u16,

        /// If false, the Indoor number of the "Relocation Status" line in the UI will be red, alongside the "Unable to renovate." text showing.
        #[br(map = read_bool_from::<u8>)]
        #[bw(map = write_bool_as::<u8>)]
        relocation_status_indoor_valid: bool,

        /// If false, the Indoor number of the "Design Status" line in the UI will be red, alongside the "Unable to renovate." text showing.
        #[br(map = read_bool_from::<u8>)]
        #[bw(map = write_bool_as::<u8>)]
        design_status_indoor_valid: bool,

        placed_indoor_maximum: u16,
        stored_indoor: u16,
        stored_indoor_maximum: u16,
    },

    #[brw(magic = 1059u32)]
    HousingInteriorDesign {
        /// If false, the client will send CT OpenInteriorDesignMenu again.
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        client_load_ui: bool,

        /// Index into the HousingRenovation sheet. Sets the current Interior Design in the client UI, and determines the plot size to show.
        #[brw(pad_after = 2)]
        current_style_id: u16,

        /// Technically not required, as the size is determined by current_style_id. This is part of a scrapped (future?) feature in the client.
        #[brw(pad_after = 3)]
        plot_size: PlotSize,

        #[brw(pad_after = 3)]
        plot_index: u8,

        /// Unused, always 0 in retail. Linked to the same feature mentioned in plot_size.
        unk5: u32,
    },

    /// Sent when the interior design of a plot was changed successfully. This closes the client UI window.
    #[brw(magic = 1060u32)]
    UpdateEstateInteriorDesign {
        /// Always true in retail, doesn't behave any different when false. Probably part of the scrapped/future feature of this window.
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        always_true: bool,
    },

    #[brw(magic = 1204u32)]
    ToggleTripleTriadCardUnlock {
        id: u32, // Index to TripleTriadCard sheet
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
    },

    /// Called during dueling.
    #[brw(magic = 1504u32)]
    SetPvPState { state: u32 },

    /// Called during dueling.
    #[brw(magic = 1506u32)]
    StartDuelCountdown { opponent_id: ObjectId },

    /// Needed for EnableDutyActions/SetDutyActions to function.
    #[brw(magic = 1512u32)]
    UnkDutyActions { unk1: u32 },

    /// Sets up duty-specific actions like the ones seen in Occult Crescent.
    #[brw(magic = 1514u32)]
    SetDutyActions {
        /// Index into the Action Excel sheet.
        action_ids: [u32; 5],
    },

    /// Unsure, but needed for SetDutyActions to work?
    #[brw(magic = 1515u32)]
    EnableDutyActions {
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        enabled: bool,
    },

    /// Calls into animation-related functions I think?
    #[brw(magic = 1529u32)]
    UnkAnimationRelated,

    /// That's the name of the function in FFXIVClientStructs: ProcessHotDot
    #[brw(magic = 1540u32)]
    HotDot {
        /// The source status of this HoT(?)
        status_id: u32,
        /// Amount of damage to display.
        amount: u32,
        /// Who did the damage?
        source_actor_id: ObjectId,
    },

    /// Shows the flying text and some VFX on the target, but doesn't display in the log or change anything else.
    #[brw(magic = 1541u32)]
    DamageFlyingText {
        unk1: u32,
        /// Amount of damage to display.
        amount: u32,
        /// Who did the damage?
        source_actor_id: ObjectId,
        unk4: u32,
    },

    #[brw(magic = 1545u32)]
    UnkCooldownsRelated {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// Initializes the SpectatorManager on the client.
    #[brw(magic = 1600u32)]
    InitializeSpectatorManager { row_id: u32, unk2: u32, unk3: u32 },

    /// This hides the spectator UI (including the uninitialized one.)
    #[brw(magic = 1601u32)]
    HideSpectatorUI,

    /// This actually shows the Spectator UI.
    #[brw(magic = 1607u32)]
    ShowSpectatorUI,

    /// Calls some method in PvPProfile, unsure what it does yet.
    #[brw(magic = 1610u32)]
    UnkPvPProfileRelated {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// Collection UI stuff.
    #[brw(magic = 2251u32)]
    UpdateMcGuffin {
        /// Data specific to this McBuffin.
        data: u32,
        /// Index into the McGuffin Excel sheet.
        id: u32,
        /// If this McGuffin is unlocked or not.
        #[br(map = read_bool_from::<u32>)]
        #[bw(map = write_bool_as::<u32>)]
        unlocked: bool,
    },

    /// Adds this to the FateStartNPCs list and sets the type to what's specified in `ObjectTypeId`.
    #[brw(magic = 2351u32)]
    FateStartNpc { actor_id: ObjectTypeId },

    #[brw(magic = 2352u32)]
    UnkFate2 {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    #[brw(magic = 2353u32)]
    FateInit {
        /// Index into the FATE Excel sheet.
        fate_id: u32,
        /// What state this FATE is in.
        fate_state: FateState,
    },

    #[brw(magic = 2354u32)]
    UnkFate4 {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    #[brw(magic = 2355u32)]
    UnkFate5 {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// Creates the FateContext on the client.
    #[brw(magic = 2356u32)]
    CreateFateContext {
        fate_id: u32,
        /// Controls the IsBonus field in some way.
        is_bonus: u32,
    },

    /// Associates an NPC with a preparing FATE. You need to talk to this NPC to begin, and also to return items to (if applicable?)
    #[brw(magic = 2359u32)]
    SetupMotivationNpc {
        /// Index into the FATE Excel sheet.
        fate_id: u32,
        /// The NPC to be used.
        motivation_npc: ObjectId,
        unk1: u32,
        /// Only used if the BNpc is not spawned yet.
        #[bw(map = |x: &f32| (*x * 1000.0) as i32)]
        #[br(map = |x: i32| (x as f32) / 1000.0)]
        x: f32,
        #[bw(map = |x: &f32| (*x * 1000.0) as i32)]
        #[br(map = |x: i32| (x as f32) / 1000.0)]
        y: f32,
        #[bw(map = |x: &f32| (*x * 1000.0) as i32)]
        #[br(map = |x: i32| (x as f32) / 1000.0)]
        z: f32,
    },

    /// Puts the collection point icon on top of their head.
    #[brw(magic = 2360u32)]
    SetCollectionPointNpc {
        /// Index into the FATE Excel sheet.
        fate_id: u32,
        /// The NPC to be used.
        motivation_npc: ObjectId,
    },

    /// Needs to be sent otherwise the Level Sync button disappears.
    #[brw(magic = 2362u32)]
    FateLevelSynced { fate_id: u32 },

    #[brw(magic = 2363u32)]
    UnkFate7 {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// Sets progress and other fields too. Unsure why this is used sometimes instead of FateProgress?
    #[brw(magic = 2364u32)]
    FateUpdate {
        /// Index into the FATE Excel sheet.
        fate_id: u32,
        progress: u32,
        param: u32,
    },

    #[brw(magic = 2365u32)]
    UnkFate8 {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    #[brw(magic = 2366u32)]
    FateProgress {
        /// Index into the FATE Excel sheet.
        fate_id: u32,
        /// From 0-100 assumedly?
        progress: u32,
    },

    #[brw(magic = 2367u32)]
    UnkFate10 {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    #[brw(magic = 2369u32)]
    UnkFate11 {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    /// Sets something for all objects bound to this FATE...
    #[brw(magic = 2370u32)]
    FateUpdateTargetableStatus {
        /// Index into the FATE Excel sheet.
        fate_id: u32,
    },

    #[brw(magic = 2500u32)]
    FauxHollowsData {
        unk1: u32,
        unk2: u32,
        unk3: u32,
        unk4: u32,
    },

    #[doc(hidden)]
    Unknown {
        category: u32,
        param1: u32,
        param2: u32,
        param3: u32,
        param4: u32,
        param5: u32,
    },
}

impl Default for ActorControlCategory {
    fn default() -> Self {
        Self::Unknown {
            category: 0,
            param1: 0,
            param2: 0,
            param3: 0,
            param4: 0,
            param5: 0,
        }
    }
}

#[binrw]
#[derive(Debug, Clone, Default)]
pub struct ActorControl {
    #[brw(pad_size_to = 24)] // take into account categories without params
    pub category: ActorControlCategory,
}

#[binrw]
#[derive(Debug, Clone, Default)]
pub struct ActorControlSelf {
    #[brw(pad_size_to = 40)] // take into account categories without params
    pub category: ActorControlCategory,
}

#[binrw]
#[derive(Debug, Clone, Default)]
pub struct ActorControlTarget {
    #[brw(pad_size_to = 24)] // take into account categories without params
    pub category: ActorControlCategory,
    pub target: ObjectTypeId,
}
