-- Quest: Making a Name (Limsa Lominsa), offered by Niniya in the middle of Close to Home.
-- Everything here follows a retail capture:
--   scene 0 + 1: accept it from the first NPC (sequence 1)
--   scene 2: the second NPC takes you out of the opening area to Limsa Lominsa Lower Decks (sequence 2)
--   scenes 3-14: pick up the 6 Peculiar Herbs (EOBJECT0-5), two scenes each (sequence 255 after the sixth).
--     Retail waits ~2.3s between the two scenes: that's the kneeling "Interacting" bar (EventAction).
--   scene 16 + 17: report back to complete it

NPC_GIVER = 0x3E97B9 -- Niniya
NPC_TAKES_YOU_OUT = 0x241FA8
NPC_REPORT = 0x3E16B6
-- The 6 Peculiar Herbs are event objects EOBJECT0 to EOBJECT5 (consecutive base ids).
-- The Nth one plays scenes 3 + 2N and 4 + 2N.
FIRST_HERB = EOBJECT0 or 2001563
HERB_COUNT = 6
-- The key item each herb gives
PECULIAR_HERB_ITEM = ITEM0 or 2000447
-- Its icon (EventItem sheet), retail shows it in the "Peculiar Herb 1/6" notice
PECULIAR_HERB_ICON = 25002
-- The objective (ToDo) text for picking them up
NOTICE_HERBS = 1

SEQ_GO_OUTSIDE = 1
SEQ_TOUR = 2
SEQ_FINISH = 255

-- Where the second NPC takes you, like retail
LOWER_DECKS_TERRITORY = 129
LOWER_DECKS_POP_RANGE = 4161445

-- Retail uses the same flags for all of these
TOUR_SCENE_FLAGS = HIDE_HOTBAR | NO_DEFAULT_CAMERA

-- EventAction 14: "Interacting", kneeling animation, 2 second bar (from the retail capture)
PICK_UP_EVENT_ACTION = 14

-- Their layout ids (0x3E4A27 to 0x3E4A2C), in the same order
FIRST_HERB_LAYOUT_ID = 0x3E4A27

-- Which herb this is, from the event object's base id, or else from its layout id
local function herb_index(target)
    if BASE_ID ~= nil then
        local index = BASE_ID - FIRST_HERB
        if index >= 0 and index < HERB_COUNT then
            return index
        end
    end
    local index = target.object_id - FIRST_HERB_LAYOUT_ID
    if index >= 0 and index < HERB_COUNT then
        return index
    end
    return nil
end

-- Variables: A = herbs picked up, B = A * 16, F = one bit per herb from the top (0x80 for the first)
local function herb_bit(index)
    return 0x80 >> index
end

function onTalk(target, player)
    local sequence = player:get_quest_sequence(EVENT_ID)

    if sequence == SEQ_GO_OUTSIDE and target.object_id == NPC_TAKES_YOU_OUT then
        player:play_scene(2, HIDE_HOTBAR, {})
        return
    elseif sequence == SEQ_TOUR then
        local index = herb_index(target)
        local variables = player:get_quest_variables(EVENT_ID)
        if index ~= nil and (variables[6] & herb_bit(index)) == 0 then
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

-- The client answers these scenes with what Kawari used to read as a yield (opcode 453). Upstream
-- fixed that opcode: it is the scene returning, so they come through onReturn now. Both lead here.
ANSWER_SCENES = { [0] = true, [2] = true, [16] = true, [17] = true }

local function onAnswer(scene, results, player)
    if scene == 0 and results[1] == 1 then
        player:accept_quest(EVENT_ID)
        player:quest_sequence(EVENT_ID, SEQ_GO_OUTSIDE)
        player:play_scene(1, HIDE_HOTBAR, {})
        return
    elseif scene == 2 and results[1] == 1 then
        player:quest_sequence(EVENT_ID, SEQ_TOUR)
        player:finish_event()
        local builder = WarpBuilder()
        builder:with_pop_range(LOWER_DECKS_POP_RANGE)
        builder:to_territory_type(LOWER_DECKS_TERRITORY)
        player:warp(builder)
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

function onYield(scene, id, results, player)
    onAnswer(scene, results, player)
end

function onReturn(scene, results, player)
    if ANSWER_SCENES[scene] then
        onAnswer(scene, results, player)
        return
    end

    -- Herbs: the first scene leads into the second, and the second one picks it up
    if scene >= 3 and scene <= 14 then
        local index = (scene - 3) // 2
        if scene % 2 == 1 then
            -- Kneel down with the interaction bar, the second scene plays once it's done
            pending_herb_scene = scene + 1
            player:event_action(PICK_UP_EVENT_ACTION)
            return
        end

        local variables = player:get_quest_variables(EVENT_ID)
        variables[6] = variables[6] | herb_bit(index)
        player:add_item(PECULIAR_HERB_ITEM, 1)
        local spoken = variables[1] + 1
        -- Like retail: the on-screen "Peculiar Herb 1/6" notice with the item's icon
        player:send_quest_notice(EVENT_ID, NOTICE_HERBS, { spoken, HERB_COUNT, PECULIAR_HERB_ICON })
        if spoken >= HERB_COUNT then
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

function onEventActionFinished(player)
    if pending_herb_scene ~= nil then
        local scene = pending_herb_scene
        pending_herb_scene = nil
        player:play_scene(scene, TOUR_SCENE_FLAGS, {})
        return
    end

    player:finish_event()
end
