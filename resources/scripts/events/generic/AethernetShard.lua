-- Generic aetheryte, use this for all of the aethernet shards

-- Scenes
SCENE_00000                 = 00000 -- does nothing
SCENE_00001                 = 00001 -- does nothing
SCENE_SHOW_MENU             = 00002 -- aetheryte menu
SCENE_HAVE_AETHERNET_ACCESS = 00003 -- "you have aethernet access" message and vfx
SCENE_00100                 = 00000 -- "According to the message engraved in the base, special permission is required to use this aetheryte." (Eulmore-specific)
SCENE_00200                 = 00200 -- "The aetheryte has ceased functioning." (Eulmore-specific)

-- EventAction 19: "Attuning", 5 second bar, retail shows it before attuning
ATTUNE_EVENT_ACTION = 19

function aetheryteId()
    return EVENT_ID & 0xFFFF
end

function onTalk(target, player)
    if not player:has_aetheryte(aetheryteId()) then
        -- Like retail: the first time only attunes (the "Attuning" bar, then "you have aethernet access"
        -- and its effect), the menu shows up from the next time on. See onEventActionFinished.
        player:event_action(ATTUNE_EVENT_ACTION)
        return
    end

    player:play_scene(SCENE_SHOW_MENU, HIDE_HOTBAR | NO_DEFAULT_CAMERA, {})
end

function onReturn(scene, results, player)
    local AETHERNET_MENU_CANCEL = 0
    local destination = results[1]

    if scene == SCENE_SHOW_MENU then
        if destination ~= AETHERNET_MENU_CANCEL then
            player:finish_event() -- Need to finish the event here, because warping does not return to this callback (the game will crash or softlock otherwise)

            local builder = WarpBuilder()
            builder:with_vfx(112)
            builder:with_type(WARP_TYPE_TOWN_TRANSLATE)
            builder:with_visibility(PLAYER_VISIBILITY_FADE_OUT)
            builder:with_flags(PREPARE_ZONING_FLAG_UNK2)
            builder:to_aetheryte(destination)

            player:warp(builder)
            return
        end
    --elseif scene == HAVE_AETHERNET_ACCESS then
        -- TODO: attunement logic
    end

    player:finish_event()
end

function onEventActionFinished(player)
    -- TODO: retail sends 0 for the first shard and 1 for the second one, the meaning is unknown.
    player:unlock_aetheryte(1, aetheryteId())
    player:play_scene(SCENE_HAVE_AETHERNET_ACCESS, HIDE_HOTBAR | NO_DEFAULT_CAMERA, {0})
end
