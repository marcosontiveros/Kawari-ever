-- Apartment Building Entrance, in front of the apartments of every housing ward, and in apartment lobbies, the two doors in the back next to the shop NPCs

-- TODO
-- Change param 0 in OnYield's resume_event as necessary once we support apartment creation and deletion.

-- Scenes
SCENE_SHOW_OUTDOOR_MENU = 00000 -- Shows the main menu, which offers to display the list of apartments, or to enter the lobby.
SCENE_SHOW_INDOOR_MENU  = 00001 -- Shows same menu as scene 0, except it omits the "enter the lobby" option, because it makes no sense to enter the lobby when you're already in the lobby.

function onTalk(target, player)
    local which_scene = SCENE_SHOW_OUTDOOR_MENU
    if player.zone.in_apartment_lobby then
        which_scene = SCENE_SHOW_INDOOR_MENU
    end
    player:play_scene(which_scene, HIDE_HOTBAR, {})
end

-- TODO: Make HouFixMansionExit_00362 share this, or consider writing one unified script for all apartment-related doors?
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

function onReturn(scene, results, player)
    local CANCEL_MENU <const> = -1 -- -- The player chose to close the menu without taking any action.
    local ENTER_LOBBY <const> = 1 -- The player chose to enter the apartment building lobby.
    local ENTER_MY_APARTMENT <const> = 2 -- The player chose to enter their own apartment.
    local ENTER_SPECIFIC_APARTMENT <const> = 3 -- The player chose to enter an apartment from the apartment list.

    local decision <const> = results[1]

    -- The apartment list menu isn't handled here, as the client sends a CT to ask for it to be populated.
    -- Finish the event here because regardless of the outcome, the event is over.
    player:finish_event()

    -- Prepare to warp to an apartment, the lobby, or cancel the menu altogether.
    local room_number = CANCEL_MENU

    if decision == ENTER_LOBBY then
        room_number = 0
    elseif decision == ENTER_MY_APARTMENT then
        room_number = nil
    elseif decision == ENTER_SPECIFIC_APARTMENT then
        room_number = results[2]
    end

    if room_number ~= CANCEL_MENU then
        warpToApartment(player, room_number)
    end
end

function onYield(scene, yield_id, results, player)
    if results[1] == 1 then
        -- Param 0 to this scene indicates how many apartments are in this building, so the client knows which tabs to make available. We'll set it to 90 here as a sane default.
        -- Param 1 seems to always be 1, unless param is 0, in which case param 1 will also be set to 0.
        player:resume_event(scene, yield_id, {90, 0})
        return
    end
    player:finish_event()
end
