-- Grand Company's Entrance to the Barracks

-- Scenes
SCENE_PROMPT = 00000 -- Enter the barracks?

function onTalk(target, player)
    player:play_scene(SCENE_PROMPT, HIDE_HOTBAR, {})
end

function onReturn(scene, results, player)
    if scene == SCENE_PROMPT then
        local builder = WarpBuilder()

        if BASE_ID == EOBJ_1 then
            builder:with_pop_range(POP_RANGE_1)
            builder:to_territory_type(TERRITORY_LIM)
        elseif BASE_ID == EOBJ_2 then
            builder:with_pop_range(POP_RANGE_2)
            builder:to_territory_type(TERRITORY_GRD)
        elseif BASE_ID == EOBJ_3 then
            builder:with_pop_range(POP_RANGE_3)
            builder:to_territory_type(TERRITORY_ULD)
        else
            printf(player, "Unknown barracks eobj "..BASE_ID)
        end

        player:warp(builder)
    end
    player:finish_event()
end
