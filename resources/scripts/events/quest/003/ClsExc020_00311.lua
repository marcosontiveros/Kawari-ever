-- Quest: Way of the Marauder (ClsExc020_00311)
-- Flow (based on Sapphire's Way of the Arcanist, which has the same structure):
--   sequence 1:   speak with Wyrnzoen
--   sequence 2:   slay 3 Wharf Rats, 3 Lost Lambs and 3 Little Ladybugs
--   sequence 255: report to Wyrnzoen to complete the quest
--
-- scene 0: Blauthota's offer; yields results[1] == 1 when accepted
-- scene 1: Blauthota talks about the axe
-- scene 2: Wyrnzoen's farewell when the player declines
-- scene 3: Wyrnzoen's full conversation; yields results[1] == 1 for yes
-- scene 4: final dialogue + completion prompt

ENPC_BLAUTHOTA = 1673096
ENPC_WYRNZOEN  = 1673098

QUEST_ID = 311 -- Already-adjusted quest id, as expected by has_quest()

SEQ_SPEAK_WITH_WYRNZOEN = 1
SEQ_SLAY_ENEMIES = 2
SEQ_FINISH = 255

KILLS_NEEDED = 3

-- ENEMY0..2 come from the quest's Excel data: Wharf Rat (347), Lost Lamb (338), Little Ladybug (49).
-- Each kill counter lives in a 4-bit half of the quest variables, like in Sapphire:
--   ENEMY0 -> UI8AL (low half of variable A)
--   ENEMY1 -> UI8BH (high half of variable B)
--   ENEMY2 -> UI8BL (low half of variable B)
-- If the journal shows the counters on the wrong enemy, this table is what needs changing.
KILL_COUNTERS = {
    [ENEMY0 or 347] = { variable = 1, high = false },
    [ENEMY1 or 338] = { variable = 2, high = true },
    [ENEMY2 or 49]  = { variable = 2, high = false },
}

local function get_counter(variables, counter)
    local value = variables[counter.variable]
    if counter.high then
        return value // 16
    end
    return value % 16
end

local function set_counter(variables, counter, count)
    local value = variables[counter.variable]
    if counter.high then
        variables[counter.variable] = (value % 16) + count * 16
    else
        variables[counter.variable] = (value // 16) * 16 + count
    end
end

function onTalk(target, player)
    local sequence = player:get_quest_sequence(EVENT_ID)

    if target.object_id == ENPC_BLAUTHOTA then
        -- Already accepted (or completed): don't offer the quest again
        if player:has_quest(QUEST_ID) then
            player:finish_event()
            return
        end
        player:play_scene(0, HIDE_HOTBAR, {})
    elseif target.object_id == ENPC_WYRNZOEN then
        if sequence == SEQ_SPEAK_WITH_WYRNZOEN then
            player:play_scene(3, HIDE_HOTBAR, {})
        elseif sequence == SEQ_FINISH then
            player:play_scene(4, HIDE_HOTBAR, {})
        else
            player:finish_event()
        end
    else
        player:finish_event()
    end
end

local function try_complete(results, player)
    if results[1] == 1 then
        -- results[2] is the optional reward the player picked (if the quest offers any)
        player:finish_quest(EVENT_ID, results[2])
    end
    player:finish_event()
end

function onYield(scene, id, results, player)
    if scene == 0 and results[1] == 1 then
        player:accept_quest(EVENT_ID)
        player:quest_sequence(EVENT_ID, SEQ_SPEAK_WITH_WYRNZOEN)
        player:play_scene(1, HIDE_HOTBAR, {})
        return
    end

    if scene == 3 then
        if results[1] == 1 then
            player:quest_sequence(EVENT_ID, SEQ_SLAY_ENEMIES)
        else
            player:play_scene(2, HIDE_HOTBAR, {})
            return
        end
    end

    if scene == 4 then
        try_complete(results, player)
        return
    end

    player:finish_event()
end

function onReturn(scene, results, player)
    if scene == 4 then
        try_complete(results, player)
        return
    end

    player:finish_event()
end

function onEnemyKilled(base_id, name_id, player)
    if player:get_quest_sequence(EVENT_ID) ~= SEQ_SLAY_ENEMIES then
        return
    end

    local counter = KILL_COUNTERS[base_id]
    if counter == nil then
        return
    end

    local variables = player:get_quest_variables(EVENT_ID)
    local count = get_counter(variables, counter)
    if count >= KILLS_NEEDED then
        return
    end

    set_counter(variables, counter, count + 1)

    -- Once every enemy has been slain enough times, clear the counters and move on
    local all_done = true
    for _, c in pairs(KILL_COUNTERS) do
        if get_counter(variables, c) < KILLS_NEEDED then
            all_done = false
        end
    end

    if all_done then
        player:set_quest_variables(EVENT_ID, { 0, 0, 0, 0, 0, 0 })
        player:quest_sequence(EVENT_ID, SEQ_FINISH)
    else
        player:set_quest_variables(EVENT_ID, variables)
    end
end
