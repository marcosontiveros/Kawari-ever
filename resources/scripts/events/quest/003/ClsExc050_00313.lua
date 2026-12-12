-- Quest: The Axe in the Stone? (Marauder class quest, level 5, quest 313), from a retail capture.
--   (not accepted) Wyrnzoen:   scene 0 offers it (yields results[1] == 1), scene 1, then sequence 1
--   sequence 1:  0x3D7B34 (Breoenbhar)          scene 2  -> notice 0, sequence 2
--   sequence 2:  Rhotgeim                        scene 3  -> notice 1, sequence 3
--   sequence 3:  three rocks: talking to one plays its hint scene (8, 10, 12), and using Heavy Swing
--                on it plays 9, 11 or 13 -> notice 2 ("x/3"); the third one -> sequence 4
--   sequence 4:  Rhotgeim                        scene 17 -> notice 3, sequence 5
--   sequence 5:  three more rocks, the same way (talk 21, 23, 25; Heavy Swing 22, 24, 26) -> notice 4,
--                the third one -> sequence 6
--   sequence 6:  Rhotgeim                        scene 28 -> notice 5, sequence 7
--   sequence 7:  Wyrnzoen                        scene 29 -> notice 6, sequence 8
--   sequence 8:  0x3D7B33                        scene 30 -> notice 7, sequence 9
--   sequence 9:  0x376202 (an object)            scene 31, the 5s "Interacting" bar (EventAction 16),
--                then scene 32 as a cutscene      -> notice 8, sequence 10
--   sequence 10: walking into the duty's spot    scene 33 (WalkIn event), which yields results[1] == 1
--                to enter the duty (quest battle 25, territory 262). Kawari can't run quest battles yet,
--                so it skips the fight and goes straight to sequence 255, like after winning it.
--   sequence 255: Wyrnzoen                       scene 42 yields results[1] == 1 (results[2] = the reward
--                the player picked) to complete it
-- Retail uses scene flags 0x2000 (HIDE_HOTBAR) for NPCs and 0x2001 (HIDE_HOTBAR | NO_DEFAULT_CAMERA)
-- for the rocks and objects.

NPC_WYRNZOEN = 0x19878A
NPC_BREOENBHAR = 0x3D7B34
NPC_RHOTGEIM = 0x376FEC
NPC_SEQ8 = 0x3D7B33
OBJECT_SEQ9 = 0x376202

SEQ_SPEAK_BREOENBHAR = 1
SEQ_SPEAK_RHOTGEIM = 2
SEQ_FIRST_ROCKS = 3
SEQ_REPORT_ROCKS = 4
SEQ_SECOND_ROCKS = 5
SEQ_REPORT_SECOND_ROCKS = 6
SEQ_SPEAK_WYRNZOEN = 7
SEQ_SPEAK_SEQ8 = 8
SEQ_EXAMINE_OBJECT = 9
SEQ_DUTY = 10
SEQ_FINISH = 255

HEAVY_SWING = 31

OBJECT_FLAGS = HIDE_HOTBAR | NO_DEFAULT_CAMERA
SCENE_32_CUTSCENE_FLAGS = 0xF8406EFB

-- EventAction 16: the 5 second bar retail shows between scenes 31 and 32
EXAMINE_EVENT_ACTION = 16

-- The rocks for each sequence, in the order of their bit in variable F (0x80, 0x40, 0x20).
-- talk = the hint scene, hit = the scene after Heavy Swing. notice = the objective (ToDo) index.
ROCK_SETS = {
    [SEQ_FIRST_ROCKS] = {
        notice = 2,
        next_sequence = SEQ_REPORT_ROCKS,
        rocks = {
            { id = 0x3D3DB8, talk = 8, hit = 9 },
            { id = 0x3D3DB9, talk = 10, hit = 11 },
            { id = 0x3D3DBA, talk = 12, hit = 13 },
        },
    },
    [SEQ_SECOND_ROCKS] = {
        notice = 4,
        next_sequence = SEQ_REPORT_SECOND_ROCKS,
        rocks = {
            { id = 0x3D3DBF, talk = 21, hit = 22 },
            { id = 0x3D3DC1, talk = 23, hit = 24 },
            { id = 0x3D3DC2, talk = 25, hit = 26 },
        },
    },
}
ROCKS_NEEDED = 3

-- Simple "talk to this NPC in this sequence" steps: scene to play and the notice/sequence after it
TALK_STEPS = {
    [SEQ_SPEAK_BREOENBHAR] = { npc = NPC_BREOENBHAR, scene = 2, notice = 0, next = SEQ_SPEAK_RHOTGEIM },
    [SEQ_SPEAK_RHOTGEIM] = { npc = NPC_RHOTGEIM, scene = 3, notice = 1, next = SEQ_FIRST_ROCKS },
    [SEQ_REPORT_ROCKS] = { npc = NPC_RHOTGEIM, scene = 17, notice = 3, next = SEQ_SECOND_ROCKS },
    [SEQ_REPORT_SECOND_ROCKS] = { npc = NPC_RHOTGEIM, scene = 28, notice = 5, next = SEQ_SPEAK_WYRNZOEN },
    [SEQ_SPEAK_WYRNZOEN] = { npc = NPC_WYRNZOEN, scene = 29, notice = 6, next = SEQ_SPEAK_SEQ8 },
    [SEQ_SPEAK_SEQ8] = { npc = NPC_SEQ8, scene = 30, notice = 7, next = SEQ_EXAMINE_OBJECT },
}

local function find_rock(sequence, target_id)
    local set = ROCK_SETS[sequence]
    if set == nil then
        return nil, nil
    end
    for index, rock in ipairs(set.rocks) do
        if rock.id == target_id then
            return set, index
        end
    end
    return set, nil
end

local function rock_bit(index)
    return 0x80 >> (index - 1)
end

local function rock_done(player, index)
    local variables = player:get_quest_variables(EVENT_ID)
    return (variables[6] & rock_bit(index)) ~= 0
end

function onTalk(target, player)
    local sequence = player:get_quest_sequence(EVENT_ID)

    if not player:has_quest(EVENT_ID & 0xFFFF) then
        if target.object_id == NPC_WYRNZOEN then
            player:play_scene(0, HIDE_HOTBAR, {})
            return
        end
    elseif TALK_STEPS[sequence] ~= nil and TALK_STEPS[sequence].npc == target.object_id then
        player:play_scene(TALK_STEPS[sequence].scene, HIDE_HOTBAR, {})
        return
    elseif sequence == SEQ_EXAMINE_OBJECT and target.object_id == OBJECT_SEQ9 then
        player:play_scene(31, OBJECT_FLAGS, {})
        return
    elseif sequence == SEQ_FINISH and target.object_id == NPC_WYRNZOEN then
        player:play_scene(42, HIDE_HOTBAR, {})
        return
    else
        local set, index = find_rock(sequence, target.object_id)
        if index ~= nil then
            -- The rock's hint (use Heavy Swing on it)
            player:play_scene(set.rocks[index].talk, OBJECT_FLAGS, {})
            return
        end
    end

    player:finish_event()
end

-- Heavy Swing on a rock that still needs it starts an ActionResult event (like retail)
function wantsActionResult(target, action_id, player)
    if action_id ~= HEAVY_SWING then
        return false
    end
    local sequence = player:get_quest_sequence(EVENT_ID)
    local _, index = find_rock(sequence, target.object_id)
    return index ~= nil and not rock_done(player, index)
end

function onActionResult(target, action_id, player)
    local sequence = player:get_quest_sequence(EVENT_ID)
    local set, index = find_rock(sequence, target.object_id)
    if index == nil then
        player:finish_event()
        return
    end
    pending_rock = { sequence = sequence, index = index }
    player:play_scene(set.rocks[index].hit, OBJECT_FLAGS, {})
end

local function rock_hit(player)
    local set = ROCK_SETS[pending_rock.sequence]
    local index = pending_rock.index
    pending_rock = nil

    local variables = player:get_quest_variables(EVENT_ID)
    variables[6] = variables[6] | rock_bit(index)
    local count = variables[1] + 1

    -- Like retail: the "x/3" notice first, then the quest update
    player:send_quest_notice(EVENT_ID, set.notice, { count, ROCKS_NEEDED })
    if count >= ROCKS_NEEDED then
        player:set_quest_variables(EVENT_ID, { 0, 0, 0, 0, 0, 0 })
        player:quest_sequence(EVENT_ID, set.next_sequence)
    else
        variables[1] = count
        player:set_quest_variables(EVENT_ID, variables)
    end
end

-- Walking into the duty's spot (StartWalkInEvent)
function onEnterTrigger(player, arg)
    if player:get_quest_sequence(EVENT_ID) == SEQ_DUTY then
        player:play_scene(33, OBJECT_FLAGS, {})
        return
    end
    player:finish_event()
end

local function try_complete(results, player)
    if results[1] == 1 then
        -- results[2] is the optional reward the player picked
        player:finish_quest(EVENT_ID, results[2])
    end
    player:finish_event()
end

-- The client answers these scenes with what Kawari used to read as a yield (opcode 453). Upstream
-- fixed that opcode: it is the scene returning, so they come through onReturn now. Both lead here.
ANSWER_SCENES = { [0] = true, [33] = true, [42] = true }

local function onAnswer(scene, results, player)
    if scene == 0 and results[1] == 1 then
        player:play_scene(1, HIDE_HOTBAR, {})
        return
    elseif scene == 33 then
        if results[1] == 1 then
            -- TODO: quest battle 25 (territory 262). Skipped for now, as if the player won it.
            player:send_message("The duty for this quest isn't implemented yet, so it counts as won.")
            player:quest_sequence(EVENT_ID, SEQ_FINISH)
        end
    elseif scene == 42 then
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

    local sequence = player:get_quest_sequence(EVENT_ID)

    if scene == 1 then
        player:accept_quest(EVENT_ID)
        player:quest_sequence(EVENT_ID, SEQ_SPEAK_BREOENBHAR)
    elseif TALK_STEPS[sequence] ~= nil and TALK_STEPS[sequence].scene == scene then
        local step = TALK_STEPS[sequence]
        player:send_quest_notice(EVENT_ID, step.notice, {})
        player:quest_sequence(EVENT_ID, step.next)
    elseif scene == 31 then
        -- The interaction bar, then scene 32 (onEventActionFinished)
        player:event_action(EXAMINE_EVENT_ACTION)
        return
    elseif scene == 32 then
        player:send_quest_notice(EVENT_ID, 8, {})
        player:quest_sequence(EVENT_ID, SEQ_DUTY)
    elseif scene == 42 then
        try_complete(results, player)
        return
    elseif pending_rock ~= nil then
        rock_hit(player)
    end

    player:finish_event()
end

function onEventActionFinished(player)
    player:play_scene(32, SCENE_32_CUTSCENE_FLAGS, {})
end
