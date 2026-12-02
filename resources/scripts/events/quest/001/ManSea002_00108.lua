-- Quest: Close to Home (Limsa Lominsa), for Marauders
-- NOTE: These quests are so similar, ensure changes are synced between all of them!

-- scene 0: show quest prompt
-- scene 50: introductory text, played after accepting

QUEST_ID = 108 -- Already-adjusted quest id, as expected by has_quest()
-- This quest's Excel data has no TERRITORYTYPE0, so fall back to the real zone.
-- 128 = Limsa Lominsa Upper Decks (s1t1)
FALLBACK_TERRITORY = 128
function onTalk(target, player)
    -- Already accepted (or completed): don't offer the prompt again
    if player:has_quest(QUEST_ID) then
        player:finish_event()
        return
    end

    -- Show the quest prompt
    player:play_scene(0, HIDE_HOTBAR, {})
end

function onReturn(scene, results, player)
    if scene == 50 then
        -- Accept the quest, this also matches up with the client-side UI
        player:accept_quest(EVENT_ID)

        local old_position = player.position
        local old_rotation = player.rotation

        -- Just like in retail, "seamlessly" transition them to the real zone:
        local destination = TERRITORYTYPE0 or FALLBACK_TERRITORY
        player:change_territory(destination, { x = old_position.x, y = old_position.y, z = old_position.z }, old_rotation)
		
        -- Send a message to remind the player that the rest of the quest won't function
        player:send_message("Quest accepted. The next steps of this quest are not implemented yet.")
    end

    player:finish_event()
end

function onYield(scene, id, results, player)
    if scene == 0 and results[1] == 1 then
        -- Play the introductory text if accepted (this has to be played from Momodi)
        player:play_scene(50, HIDE_HOTBAR, {})
        return
    end

    player:finish_event()
end
