-- Quest: On to Summerford (Limsa Lominsa main scenario)
-- Everything here follows a retail capture:
--   scene 0 + 1: accept it (AcceptQuest, then sequence 255 straight away)
--   scene 2:     report at Summerford Farms, a cutscene. Yields results[1] == 1 to complete it

NPC_GIVER = 0x198779
NPC_REPORT = 0x3B9D4A

SEQ_FINISH = 255

-- Retail plays the report as a cutscene with these flags
REPORT_CUTSCENE_FLAGS = 0xF8402EFB

function onTalk(target, player)
    local sequence = player:get_quest_sequence(EVENT_ID)

    if not player:has_quest(EVENT_ID & 0xFFFF) and target.object_id == NPC_GIVER then
        player:play_scene(0, HIDE_HOTBAR, {})
        return
    elseif sequence == SEQ_FINISH and target.object_id == NPC_REPORT then
        player:play_scene(2, REPORT_CUTSCENE_FLAGS, {})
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
        -- Like retail: the quest is accepted once scene 1 is over
        player:accept_quest(EVENT_ID)
        player:quest_sequence(EVENT_ID, SEQ_FINISH)
    end

    player:finish_event()
end
