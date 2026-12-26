-- Aethernet Shard, for housing wards, not the generic ones in cities

SCENE_SHOW_MENU = 00000 -- Displays the housing aethernet menu

function onTalk(target, player)
    -- Housing ward aethernet shards are always unlocked, no need to do anything with attunement
    player:play_scene(SCENE_SHOW_MENU, HIDE_HOTBAR | NO_DEFAULT_CAMERA, {0})
end

function onReturn(scene, results, player)
    -- If the player cancelled without warping, no results are sent.
    if #results == 1 then
        player:finish_event() -- Need to finish the event here, because warping does not return to this callback (the game will crash or softlock otherwise)

        local builder = WarpBuilder()
        builder:with_vfx(112)
        builder:with_type(WARP_TYPE_TOWN_TRANSLATE)
        builder:with_visibility(PLAYER_VISIBILITY_FADE_OUT)
        builder:with_flags(PREPARE_ZONING_FLAG_UNK2)
        builder:to_aetheryte(results[1])

        player:warp(builder)
        return
    end
    player:finish_event()
end
