-- Quest: Way of the Marauder (ClsExc020_00311)
-- WORK IN PROGRESS. Sequences: 1 = speak with Wyrnzoen, 2 = slay creatures (verify in journal)
-- scene 0: Blauthota's offer; yields results[1] == 1 when accepted
-- scene 1: Blauthota talks about the axe
-- scene 2: Wyrnzoen's farewell when the player declines
-- scene 3: Wyrnzoen's full conversation; yields results[1] == 1 for yes
-- scene 4: final dialogue + completion prompt (not used yet)

ENPC_BLAUTHOTA = 1673096
ENPC_WYRNZOEN  = 1673098

function onTalk(target, player)
    if target.object_id == ENPC_BLAUTHOTA then
        player:play_scene(0, HIDE_HOTBAR, {})
    elseif target.object_id == ENPC_WYRNZOEN then
        player:play_scene(3, HIDE_HOTBAR, {})
    else
        player:finish_event()
    end
end

function onYield(scene, id, results, player)
    if scene == 0 and results[1] == 1 then
        player:accept_quest(EVENT_ID)
        player:quest_sequence(EVENT_ID, 1)
        player:play_scene(1, HIDE_HOTBAR, {})
        return
    end

    if scene == 3 then
        if results[1] == 1 then
            player:quest_sequence(EVENT_ID, 2)
        else
            player:play_scene(2, HIDE_HOTBAR, {})
            return
        end
    end

    player:finish_event()
end

function onReturn(scene, results, player)
    player:finish_event()
end