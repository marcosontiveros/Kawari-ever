-- Quest: Dressed to Call (Limsa Lominsa main scenario), offered right after On to Summerford.
-- From a retail capture: scene 0 offers it, and accepting it (results[1] == 1) sends AcceptQuest and
-- sequence 255 without another scene.
-- TODO: the rest isn't captured yet (who to report to, and the completion scene).

NPC_GIVER = 0x3B9D4A

SEQ_FINISH = 255

function onTalk(target, player)
    if not player:has_quest(EVENT_ID & 0xFFFF) and target.object_id == NPC_GIVER then
        player:play_scene(0, HIDE_HOTBAR, {})
        return
    end

    player:finish_event()
end

function onYield(scene, id, results, player)
    if scene == 0 and results[1] == 1 then
        player:accept_quest(EVENT_ID)
        player:quest_sequence(EVENT_ID, SEQ_FINISH)
    end

    player:finish_event()
end

function onReturn(scene, results, player)
    player:finish_event()
end
