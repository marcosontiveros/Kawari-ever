-- Generic warp for housing entrances

-- Scenes
SCENE_GREETING = 00000 -- "Enter the estate hall?"

function onTalk(target, player)
    -- TODO: Deny the entire action here in the first place if locked or unowned/unbuilt
    player:play_scene(SCENE_GREETING, HIDE_HOTBAR, {0})
end

function onReturn(scene, results, player)
    if results[1] == 1 then -- Enter the estate hall
        local ward_index <const> = player.zone.ward
        if ward_index ~= nil then
            local plot_index <const> = (ARGS2 >> 8) & 0xFF
            local builder = WarpBuilder()
            builder:with_type(WARP_TYPE_NORMAL)
            builder:with_visibility(PLAYER_VISIBILITY_HIDE)
            builder:with_flags(PREPARE_ZONING_FLAG_HIDE_TERRITORY_NAME | PREPARE_ZONING_FLAG_PRESERVE_COMPANION)
            builder:to_house(player.zone.id, ward_index, plot_index)
            player:warp(builder)
        end
    end
    player:finish_event()
end
