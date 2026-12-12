-- Retainer management NPCs

-- Scenes
SCENE_MENU = 00000 -- Regular menu
SCENE_00001 = 00001 -- Hire a new retainer
SCENE_00002 = 00002 -- Release a retainer
SCENE_00003 = 00003 -- You cannot hire a retainer
SCENE_GREETINGS = 00004 -- Greetings
SCENE_TAX_RATES = 00007 -- Show tax rates

function onTalk(target, player)
    player:play_scene(SCENE_GREETINGS, HIDE_HOTBAR, {})
end

function onReturn(scene, results, player)
    if scene == SCENE_GREETINGS then
        player:play_scene(SCENE_MENU, HIDE_HOTBAR, {})
        return
    elseif scene == SCENE_MENU then
        if results[1] == 5 then
            -- market tax rates
            player:play_scene(SCENE_TAX_RATES, HIDE_HOTBAR, {})
            return
        end
    end

    player:finish_event()
end

function onYield(scene, id, results, player)
    player:resume_event(scene, id, results)
end
