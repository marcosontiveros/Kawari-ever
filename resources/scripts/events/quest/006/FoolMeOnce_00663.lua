-- Quest: Fool Me Once (Limsa Lominsa side quest)
-- Everything here follows a retail capture:
--   scene 0 + 1: accept it (sequence 255 straight away)
--   scene 2:     report to the second NPC. Yields results[1] == 1 to complete it

NPC_GIVER = 0x198BCB
NPC_REPORT = 0x3B4526

SEQ_FINISH = 255

function onTalk(target, player)
    local sequence = player:get_quest_sequence(EVENT_ID)

    if not player:has_quest(EVENT_ID & 0xFFFF) and target.object_id == NPC_GIVER then
        player:play_scene(0, HIDE_HOTBAR, {})
        return
    elseif sequence == SEQ_FINISH and target.object_id == NPC_REPORT then
        player:play_scene(2, HIDE_HOTBAR, {})
        return
    end

    player:finish_event()
end

function onYield(scene, id, results, player)
    if scene == 0 and results[1] == 1 then
        player:play_scene(1, HIDE_HOTBAR, {})
        return
    elseif scene == 2 and results[1] == 1 then
        -- results[2] is the optional reward the player picked (if the quest offers any)
        player:finish_quest(EVENT_ID, results[2])
    end

    player:finish_event()
end

function onReturn(scene, results, player)
    if scene == 1 then
        player:accept_quest(EVENT_ID)
        player:quest_sequence(EVENT_ID, SEQ_FINISH)
    end

    player:finish_event()
end
