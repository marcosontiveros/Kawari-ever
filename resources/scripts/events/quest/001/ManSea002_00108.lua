-- Quest: Close to Home (Limsa Lominsa), for Marauders
-- NOTE: These quests are so similar, ensure changes are synced between all of them!

-- scene 0: show quest prompt
-- scene 50: introductory text, played after accepting
-- The rest follows a retail capture, all in sequence 1:
-- scene 2 + 3: at the Limsa Lominsa aetheryte, after attuning to it (cutscene)
-- scene 4 + 5: speak with the next NPC (scene 4 yields, scene 5 is a cutscene)
-- scene 6: speak with Blauthota at the Marauders' Guild, moves to sequence 255
-- scene 7: report back to complete the quest (yields the completion prompt)

QUEST_ID = 108 -- Already-adjusted quest id, as expected by has_quest()
-- This quest's Excel data has no TERRITORYTYPE0. In retail accepting it moves you to territory 181,
-- the opening version of Limsa Lominsa, where the opening event still keeps you inside the starting
-- area. Making a Name (111, SubSea001_00111.lua) is what takes you out to Limsa Lominsa Lower Decks.
FALLBACK_TERRITORY = 181

SEQ_ATTUNE_AND_TALK = 1
SEQ_FINISH = 255

-- Layout ids of the NPCs/objects involved, from a retail capture
AETHERYTE_LIMSA_PLAZA = 0x385D24
NPC_SECOND_STEP = 0x1FF08D
NPC_BLAUTHOTA = 0x198788
NPC_REPORT = 0x198779

AETHERYTE_ID = 8
AETHERYTE_HANDLER = 0x00050008 -- Aetheryte (handler type 5) number 8
-- EventAction 19: "Attuning", 5 second bar
ATTUNE_EVENT_ACTION = 19
-- UnlockLink of the Return general action, learned when attuning here (the cutscene says so)
UNLOCK_RETURN = 1

-- Scene flags retail uses for this quest's cutscenes
CUTSCENE_FLAGS = 0xF8402EFB

-- Quest variables after each step, exactly as retail sends them.
-- The high half of the first variable counts the completed steps.
VARIABLES_AFTER_AETHERYTE = { 0x10, 0x01, 0x10, 0x00, 0x00, 0x80 }
VARIABLES_AFTER_SECOND_STEP = { 0x20, 0x11, 0x00, 0x00, 0x00, 0xC0 }

local function completed_steps(player)
    local variables = player:get_quest_variables(EVENT_ID)
    if variables == nil then
        return 0
    end
    return variables[1] // 16
end

function onTalk(target, player)
    local sequence = player:get_quest_sequence(EVENT_ID)

    if sequence == SEQ_ATTUNE_AND_TALK then
        local steps = completed_steps(player)
        if target.object_id == AETHERYTE_LIMSA_PLAZA and steps == 0 then
            -- Like retail: attune inside a nested aetheryte event with the "Attuning" bar,
            -- then play the quest's scenes (see onEventActionFinished).
            -- The bar is requested first so it calls this script back, not the nested aetheryte.
            player:event_action(ATTUNE_EVENT_ACTION)
            player:start_event(AETHERYTE_HANDLER, EVENT_TYPE_NEST, 0)
            return
        elseif target.object_id == NPC_SECOND_STEP and steps == 1 then
            player:play_scene(4, HIDE_HOTBAR, {})
            return
        elseif target.object_id == NPC_BLAUTHOTA and steps == 2 then
            player:play_scene(6, HIDE_HOTBAR, {})
            return
        end
        player:finish_event()
        return
    elseif sequence == SEQ_FINISH then
        if target.object_id == NPC_REPORT then
            player:play_scene(7, CUTSCENE_FLAGS, {})
            return
        end
        player:finish_event()
        return
    end

    -- Already accepted (or completed): don't offer the prompt again
    if player:has_quest(QUEST_ID) then
        player:finish_event()
        return
    end

    -- Show the quest prompt
    player:play_scene(0, HIDE_HOTBAR, {})
end

function onEventActionFinished(player)
    -- The "Attuning" bar finished: attune, then end the nested aetheryte event (onNestedEventFinished follows)
    if not player:has_aetheryte(AETHERYTE_ID) then
        player:unlock_aetheryte(1, AETHERYTE_ID)
    end
    player:send_quest_notice(AETHERYTE_HANDLER, 0, { 0 })
    player:finish_event()
end

function onNestedEventFinished(handler, results, player)
    -- The aetheryte attunement finished, continue with the quest's scenes
    player:play_scene(2, HIDE_HOTBAR, {})
end

function onReturn(scene, results, player)
    if ANSWER_SCENES[scene] then
        onAnswer(scene, results, player)
        return
    end

    if scene == 50 then
        -- Accept the quest, this also matches up with the client-side UI
        player:accept_quest(EVENT_ID)
        -- In retail the quest starts on sequence 1
        player:quest_sequence(EVENT_ID, SEQ_ATTUNE_AND_TALK)

        local pos = player.position
        local old_position = { x = pos.x, y = pos.y, z = pos.z }
        local old_rotation = player.rotation

        -- Just like in retail, "seamlessly" transition them to the opening version of Limsa Lominsa:
        local builder = WarpBuilder()
        builder:with_position(old_position)
        builder:with_rotation(old_rotation)
        builder:with_visibility(PLAYER_VISIBILITY_HIDE)
        builder:with_flags(PREPARE_ZONING_FLAG_PRESERVE_COMPANION)
        builder:to_territory_type(TERRITORYTYPE0 or FALLBACK_TERRITORY)
        player:warp(builder)

    elseif scene == 2 then
        player:play_scene(3, CUTSCENE_FLAGS, {})
        return
    elseif scene == 3 then
        -- Like retail: Return is unlocked once the attune cutscene ends
        player:unlock(UNLOCK_RETURN)
        player:send_quest_notice(EVENT_ID, 0, {})
        player:set_quest_variables(EVENT_ID, VARIABLES_AFTER_AETHERYTE)
    elseif scene == 5 then
        player:send_quest_notice(EVENT_ID, 1, {})
        player:set_quest_variables(EVENT_ID, VARIABLES_AFTER_SECOND_STEP)
    elseif scene == 6 then
        player:send_quest_notice(EVENT_ID, 2, {})
        player:set_quest_variables(EVENT_ID, { 0, 0, 0, 0, 0, 0 })
        player:quest_sequence(EVENT_ID, SEQ_FINISH)
    end

    player:finish_event()
end

-- The client answers these scenes with what Kawari used to read as a yield (opcode 453). Upstream
-- fixed that opcode: it is the scene returning, so they come through onReturn now. Both lead here.
ANSWER_SCENES = { [0] = true, [4] = true, [7] = true }

function onAnswer(scene, results, player)
    if scene == 0 and results[1] == 1 then
        -- Play the introductory text if accepted (this has to be played from Momodi)
        player:play_scene(50, HIDE_HOTBAR, {})
        return
    end

    if scene == 4 and results[1] == 1 then
        player:play_scene(5, CUTSCENE_FLAGS, {})
        return
    end

    if scene == 7 and results[1] == 1 then
        -- results[2] is the optional reward the player picked (if the quest offers any)
        player:finish_quest(EVENT_ID, results[2])
    end

    player:finish_event()
end

function onYield(scene, id, results, player)
    onAnswer(scene, results, player)
end
