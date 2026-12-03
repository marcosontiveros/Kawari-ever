-- Quest 111, done in the middle of Close to Home (Limsa Lominsa). Its internal name isn't known yet,
-- so this file is found by its id (see find_script_by_id). Rename it once the name is known.
-- Everything here follows a retail capture:
--   scene 0 + 1: accept it from the first NPC (sequence 1)
--   scene 2: the second NPC takes you out of the opening area to Limsa Lominsa Lower Decks (sequence 2)
--   scenes 3-14: speak with 6 NPCs, two scenes each (sequence 255 after the sixth)
--   scene 16 + 17: report back to complete it

NPC_GIVER = 4102073      -- 0x3E97B9
NPC_TAKES_YOU_OUT = 2367400 -- 0x241FA8
NPC_REPORT = 4093622     -- 0x3E16B6
-- The 6 NPCs to speak with, in order (0x3E4A27 to 0x3E4A2C). The Nth one plays scenes 3 + 2N and 4 + 2N.
FIRST_TOUR_NPC = 4106791
TOUR_NPC_COUNT = 6

SEQ_GO_OUTSIDE = 1
SEQ_TOUR = 2
SEQ_FINISH = 255

-- Where the second NPC takes you, like retail
LOWER_DECKS_TERRITORY = 129
LOWER_DECKS_POP_RANGE = 4161445

-- Retail uses the same flags for all of these
TOUR_SCENE_FLAGS = HIDE_HOTBAR | NO_DEFAULT_CAMERA

local function tour_index(target)
    local index = target.object_id - FIRST_TOUR_NPC
    if index >= 0 and index < TOUR_NPC_COUNT then
        return index
    end
    return nil
end

-- Variables: A = NPCs spoken to, B = A * 16, F = one bit per NPC from the top (0x80 for the first)
local function tour_bit(index)
    return 0x80 >> index
end

function onTalk(target, player)
    local sequence = player:get_quest_sequence(EVENT_ID)

    if sequence == SEQ_GO_OUTSIDE and target.object_id == NPC_TAKES_YOU_OUT then
        player:play_scene(2, HIDE_HOTBAR, {})
        return
    elseif sequence == SEQ_TOUR then
        local index = tour_index(target)
        local variables = player:get_quest_variables(EVENT_ID)
        if index ~= nil and (variables[6] & tour_bit(index)) == 0 then
            player:play_scene(3 + index * 2, TOUR_SCENE_FLAGS, {})
            return
        end
    elseif sequence == SEQ_FINISH and target.object_id == NPC_REPORT then
        player:play_scene(16, HIDE_HOTBAR, {})
        return
    elseif not player:has_quest(EVENT_ID & 0xFFFF) and target.object_id == NPC_GIVER then
        player:play_scene(0, HIDE_HOTBAR, {})
        return
    end

    player:finish_event()
end

function onYield(scene, id, results, player)
    if scene == 0 and results[1] == 1 then
        player:accept_quest(EVENT_ID)
        player:quest_sequence(EVENT_ID, SEQ_GO_OUTSIDE)
        player:play_scene(1, HIDE_HOTBAR, {})
        return
    elseif scene == 2 and results[1] == 1 then
        player:quest_sequence(EVENT_ID, SEQ_TOUR)
        player:finish_event()
        player:change_territory_pop_range(LOWER_DECKS_TERRITORY, LOWER_DECKS_POP_RANGE)
        return
    elseif scene == 16 and results[1] == 1 then
        player:play_scene(17, HIDE_HOTBAR, {})
        return
    elseif scene == 17 and results[1] == 1 then
        -- results[2] is the optional reward the player picked (if the quest offers any)
        player:finish_quest(EVENT_ID, results[2])
    end

    player:finish_event()
end

function onReturn(scene, results, player)
    -- Tour NPCs: the first scene leads into the second, and the second one counts the NPC
    if scene >= 3 and scene <= 14 then
        local index = (scene - 3) // 2
        if scene % 2 == 1 then
            player:play_scene(scene + 1, TOUR_SCENE_FLAGS, {})
            return
        end

        local variables = player:get_quest_variables(EVENT_ID)
        variables[6] = variables[6] | tour_bit(index)
        local spoken = variables[1] + 1
        if spoken >= TOUR_NPC_COUNT then
            player:set_quest_variables(EVENT_ID, { 0x00, 0x60, 0x00, 0x00, 0x00, 0x00 })
            player:quest_sequence(EVENT_ID, SEQ_FINISH)
        else
            variables[1] = spoken
            variables[2] = spoken * 16
            player:set_quest_variables(EVENT_ID, variables)
        end
    end

    player:finish_event()
end
