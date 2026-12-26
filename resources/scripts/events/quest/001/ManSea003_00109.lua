-- Quest: Close to Home (Limsa Lominsa), for Arcanists
-- NOTE: These quests are so similar, ensure changes are synced between all of them!

-- scene 0: show quest prompt

-- TODO: Hardcoded id because the scripted one is located in the "next" quest (Making a Name)
TERRITORY_S1T1 = 128 -- Limsa Lominsa Upper Decks

function onTalk(target, player)
    -- Show the quest prompt
    player:play_scene(0, HIDE_HOTBAR, {})
end

function onReturn(scene, results, player)
    if scene == 0 then
        if results[1] == 1 then
            -- Play the introductory text if accepted (this has to be played from Baderon)
            player:play_scene(1, SET_BASE | HIDE_HOTBAR, {})
            return
        end
    elseif scene == 1 then
        -- Accept the quest, this also matches up with the client-side UI
        player:accept_quest(EVENT_ID)

        -- TODO: This logic should happen in the "Making a Name" quest.
        local pos = player.position
        local old_position = { x = pos.x, y = pos.y, z = pos.z }
        local old_rotation = player.rotation

        -- Just like in retail, "seamlessly" transition them to the real zone:
        local builder = WarpBuilder()
        builder:with_position(old_position)
        builder:with_rotation(old_rotation)
        builder:with_visibility(PLAYER_VISIBILITY_HIDE)
        builder:with_flags(PREPARE_ZONING_FLAG_PRESERVE_COMPANION)
        builder:to_territory_type(TERRITORY_S1T1)

        player:warp(builder)

        -- Send a message to remind the player that the rest of the quest won't function
        player:send_message("You reached the end of this quest! Interacting with the quest giver will not advance it any further.")
    end

    player:finish_event()
end

function onYield(scene, id, results, player)
    player:finish_event()
end
