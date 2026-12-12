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

-- Retail plays Wyrnzoen's conversation (scene 3) as a cutscene with these flags
CUTSCENE_FLAGS = 0xF8482EFB

-- ENEMY0..2 come from the quest's Excel data: Wharf Rat (347), Lost Lamb (338), Little Ladybug (49).
-- Each kill counter lives in a 4-bit half of the quest variables, like in Sapphire:
--   ENEMY0 -> UI8AL (low half of variable A)
--   ENEMY1 -> UI8BH (high half of variable B)
--   ENEMY2 -> UI8BL (low half of variable B)
-- Confirmed against a retail capture. Retail also keeps the number of enemy types that reached
-- KILLS_NEEDED in UI8AH (the high half of variable A).
-- notice is the on-screen message to show ("Wharf Rat 1/3"). It's the index of the quest's objective
-- (ToDo) text, and 0 is "Speak with the axe master" from sequence 1, so the kills start at 1.
KILL_COUNTERS = {
    [ENEMY0 or 347] = { variable = 1, high = false, notice = 1 },
    [ENEMY1 or 338] = { variable = 2, high = true, notice = 2 },
    [ENEMY2 or 49]  = { variable = 2, high = false, notice = 3 },
}

COMPLETED_TYPES_COUNTER = { variable = 1, high = true }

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
            player:play_scene(3, CUTSCENE_FLAGS, {})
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

-- The client answers these scenes with what Kawari used to read as a yield (opcode 453). Upstream
-- fixed that opcode: it is the scene returning, so they come through onReturn now. Both lead here.
ANSWER_SCENES = { [0] = true, [3] = true, [4] = true }

local function onAnswer(scene, results, player)
    if scene == 0 and results[1] == 1 then
        player:accept_quest(EVENT_ID)
        player:quest_sequence(EVENT_ID, SEQ_SPEAK_WITH_WYRNZOEN)
        player:play_scene(1, HIDE_HOTBAR, {})
        return
    end

    if scene == 3 then
        if results[1] == 1 then
            -- Like retail: the "Speak with the axe master" objective is done, then the kills start
            player:send_quest_notice(EVENT_ID, 0, {})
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

function onYield(scene, id, results, player)
    onAnswer(scene, results, player)
end

function onReturn(scene, results, player)
    if ANSWER_SCENES[scene] then
        onAnswer(scene, results, player)
        return
    end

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

    -- Retail shows the progress message first, then updates the quest
    player:send_quest_notice(EVENT_ID, counter.notice, { count + 1, KILLS_NEEDED })

    -- Count how many enemy types are done, which retail stores in UI8AH
    local done_types = 0
    local total_types = 0
    for _, c in pairs(KILL_COUNTERS) do
        total_types = total_types + 1
        if get_counter(variables, c) >= KILLS_NEEDED then
            done_types = done_types + 1
        end
    end
    set_counter(variables, COMPLETED_TYPES_COUNTER, done_types)

    -- Once every enemy has been slain enough times, clear the counters and move on
    local all_done = done_types == total_types

    if all_done then
        player:set_quest_variables(EVENT_ID, { 0, 0, 0, 0, 0, 0 })
        player:quest_sequence(EVENT_ID, SEQ_FINISH)
    else
        player:set_quest_variables(EVENT_ID, variables)
    end
end
