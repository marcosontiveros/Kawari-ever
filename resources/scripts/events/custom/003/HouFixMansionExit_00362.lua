-- Apartment Building Exit and Apartment Exit, the front door in every apartment lobby and every apartment proper

-- TODO
--[[ Exiting the apartment or the lobby can't work with go_to_old_location directly:
  If you enter an apartment from the lobby, the old location is the lobby. Exiting the apartment via "go out of the building" therefore puts you back in the lobby.
  If you enter the lobby from an apartment, the old location is the apartment. Exiting the lobby via its exit door therefore puts you back in the apartment.
  If you enter the lobby or apartment from a ward, then the old location is the ward, which is fine.]]

--  Make HouFixMansionEntrance_00359 share warpToApartment, or consider writing one unified script for all apartment-related doors?

SCENE_SHOW_MENU = 00000 -- Shows the main menu, which offers to display the list of apartments, or exit the building.

-- TODO: Make HouFixMansionEntrance_00359 share this, or consider writing one unified script for all apartment-related doors?
function warpToApartment(player, room_number)
    if room_number == nil then
        local owned_housing <const> = DATABASE:find_owned_housing(player.content_id)
        room_number = owned_housing.apartment.id.room_number
    end

    local builder = WarpBuilder()
    builder:with_visibility(PLAYER_VISIBILITY_HIDE)
    builder:to_apartment(player.zone.id, player.zone.ward, room_number, player.in_subdivision)
    player:warp(builder)
end

function onTalk(target, player)
    player:play_scene(SCENE_SHOW_MENU, HIDE_HOTBAR, {})
end

function onReturn(scene, results, player)
    local CANCEL_MENU <const> = -1 -- The player chose to close the menu without taking any action.
    local EXIT_BUILDING <const> = 1 -- The player chose to exit back to the housing ward.
    local ENTER_LOBBY <const> = 2 -- The player chose to exit the apartment and enter the lobby.
    local ENTER_SPECIFIC_APARTMENT <const> = 3 -- The player chose to enter a specific apartment that isn't theirs.
    local ENTER_MY_APARTMENT <const> = 4 -- This won't appear in your own apartment, but it will appear in the lobby or other apartments when you're in your own apartment building.

    local decision <const> = results[1]

    -- Finish the event here, because regardless of what the player chooses to do, it ends here.
    player:finish_event()

    -- Prepare to warp to an apartment, the lobby, or cancel the menu altogether.
    local room_number = CANCEL_MENU

    if decision == EXIT_BUILDING then
        player:go_to_old_location(WARP_TYPE_NORMAL)
    elseif decision == ENTER_LOBBY then
        room_number = 0
    elseif decision == ENTER_SPECIFIC_APARTMENT then
        room_number = results[2]
    elseif decision == ENTER_MY_APARTMENT then
        room_number = nil
    end
    
    if room_number ~= CANCEL_MENU then
        warpToApartment(player, room_number)
    end
end

function onYield(scene, yield_id, results, player)
    if results[1] == 1 then
        player:resume_event(scene, yield_id, {90, 1})
        return
    end
    player:finish_event()
end
