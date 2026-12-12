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

-- The client answers these scenes with what Kawari used to read as a yield (opcode 453). Upstream
-- fixed that opcode: it is the scene returning, so they come through onReturn now. Both lead here.
ANSWER_SCENES = { [0] = true, [2] = true }

local function onAnswer(scene, results, player)
    if scene == 0 and results[1] == 1 then
        player:play_scene(1, HIDE_HOTBAR, {})
        return
    elseif scene == 2 and results[1] == 1 then
        -- results[2] is the optional reward the player picked (if the quest offers any)
        player:finish_quest(EVENT_ID, results[2])
    end

    player:finish_event()
end

function onYield(scene, id, results, player)
    onAnswer(scene, results, player)
end

function onReturn(scene, results, player)
    if ANSWER_SCENES[scene] then
        onAnswer(scene, results, player)
        return
    end

    if scene == 1 then
        player:accept_quest(EVENT_ID)
        player:quest_sequence(EVENT_ID, SEQ_FINISH)
    end

    player:finish_event()
end
