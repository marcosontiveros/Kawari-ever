AETHERYTE_S1H1_FC = 56
AETHERYTE_S1H1_PRIVATE_APARTMENT = 59
AETHERYTE_F1H1_FC = 57
AETHERYTE_F1H1_PRIVATE_APARTMENT = 60
AETHERYTE_W1H1_FC = 58
AETHERYTE_W1H1_PRIVATE_APARTMENT = 61
AETHERYTE_E1H1_FC = 96
AETHERYTE_E1H1_PRIVATE_APARTMENT = 97
AETHERYTE_R1H1_FC = 164
AETHERYTE_R1H1_PRIVATE_APARTMENT = 165

AETHERYTE_FC_IDS = {
    AETHERYTE_S1H1_FC,
    AETHERYTE_F1H1_FC,
    AETHERYTE_W1H1_FC,
    AETHERYTE_E1H1_FC,
    AETHERYTE_R1H1_FC
}

AETHERYTE_PRIVATE_APARTMENT_IDS = {
    AETHERYTE_S1H1_PRIVATE_APARTMENT,
    AETHERYTE_F1H1_PRIVATE_APARTMENT,
    AETHERYTE_W1H1_PRIVATE_APARTMENT,
    AETHERYTE_E1H1_PRIVATE_APARTMENT,
    AETHERYTE_R1H1_PRIVATE_APARTMENT
}

-- Arbitrary internal types to differentiate the aetherytes
AETHERYTE_NORMAL    = 0 -- Typical aetheryte for towns/wards
AETHERYTE_FC        = 1 -- It's a free company aetheryte
AETHERYTE_PRIVATE   = 2 -- It's a private house aetheryte
AETHERYTE_SHARED    = 3 -- It's a shared house aetheryte (dunno if we need this yet)
AETHERYTE_APARTMENT = 4 -- It's an apartment aetheryte'

-- Log message(s) related to teleporting, add more here if needed
LOGMSG_CANT_TELE_REQUIREMENTS_NOT_MET = 1671 -- Error message: "Unable to teleport. You do not meet the required conditions."

function getApartmentIds(id, division_index)
    local is_main_division = nil

    if division_index == 0 then
        is_main_division = true
    elseif division_index == 1 then
        is_main_division = false
    end

    if is_main_division == nil then
        printf(player, "Invalid division_index (%s) for id %s", division_index, id)
    end

    local territory_id = nil
    local pop_range_id = nil

    if id == AETHERYTE_S1H1_PRIVATE_APARTMENT then
        territory_id = TERRITORY_S1H1

        if is_main_division then
            pop_range_id = 6486032
        else
            pop_range_id = 6486040
        end
    elseif id == AETHERYTE_F1H1_PRIVATE_APARTMENT then
        territory_id = TERRITORY_F1H1

        if is_main_division then
            pop_range_id = 6486042
        else
            pop_range_id = 6486043
        end
    elseif id == AETHERYTE_W1H1_PRIVATE_APARTMENT then
        territory_id = TERRITORY_W1H1

        if is_main_division then
            pop_range_id = 6486045
        else
            pop_range_id = 6486053
        end
    elseif id == AETHERYTE_E1H1_PRIVATE_APARTMENT then
        territory_id = TERRITORY_E1H1

        if is_main_division then
            pop_range_id = 6793801
        else
            pop_range_id = 6793819
        end
    elseif id == AETHERYTE_R1H1_PRIVATE_APARTMENT then
        territory_id = TERRITORY_R1H1

        if is_main_division then
            pop_range_id = 8710380
        else
            pop_range_id = 8710385
        end
    else
        printf(player, "Invalid id (%s) for Apartment PopRange lookup", id)
    end

    return territory_id, pop_range_id
end

function getEstateIds(id, plot_index)
    local is_main_division = nil

    if plot_index >= 0 and plot_index <= 29 then
        is_main_division = true
    elseif plot_index >= 30 and plot_index <= 59 then
        is_main_division = false
        plot_index = plot_index - 30
    end

    if is_main_division == nil then
        printf(player, "Invalid plot_index (%s) for id %s", plot_index, id)
    end

    local territory_id = nil
    local pop_range_id = nil

    if id == AETHERYTE_S1H1_FC or id == AETHERYTE_S1H1_PRIVATE_APARTMENT then
        territory_id = TERRITORY_S1H1

        if is_main_division then
            pop_range_id = 4387629 + plot_index
        else
            pop_range_id = 5347391 + plot_index
        end
    elseif id == AETHERYTE_F1H1_FC or id == AETHERYTE_F1H1_PRIVATE_APARTMENT then
        territory_id = TERRITORY_F1H1

        if is_main_division then
            pop_range_id = 4508875 + plot_index
        else
            pop_range_id = 5364207 + plot_index
        end
    elseif id == AETHERYTE_W1H1_FC or id == AETHERYTE_W1H1_PRIVATE_APARTMENT then
        territory_id = TERRITORY_W1H1

        if is_main_division then
            pop_range_id = 4508781 + plot_index
        else
            pop_range_id = 5362502 + plot_index
        end
    elseif id == AETHERYTE_E1H1_FC or id == AETHERYTE_E1H1_PRIVATE_APARTMENT then
        territory_id = TERRITORY_E1H1

        if is_main_division then
            pop_range_id = 6791358 + plot_index
        else
            pop_range_id = 6791423 + plot_index
        end
    elseif id == AETHERYTE_R1H1_FC or id == AETHERYTE_R1H1_PRIVATE_APARTMENT then
        territory_id = TERRITORY_R1H1

        if is_main_division then
            pop_range_id = 8698095 + plot_index
        else
            pop_range_id = 8698125 + plot_index
        end
    else
        printf(player, "Invalid id (%s) for Estate PopRange lookup", id)
    end

    return territory_id, pop_range_id
end

function getAetheryteType(id, unk_flags)
    local is_fc_id <const> = has_value(AETHERYTE_FC_IDS, id)
    local is_private_apartment_id <const> = has_value(AETHERYTE_PRIVATE_APARTMENT_IDS, id)

    if is_fc_id then
        return AETHERYTE_FC
    elseif is_private_apartment_id and unk_flags == 128 then
        return AETHERYTE_APARTMENT
    elseif is_private_apartment_id then
        -- TODO: expand for shared estates
        return AETHERYTE_PRIVATE
    end

    return AETHERYTE_NORMAL
end

function doHousingTeleport(player, id, which_type)
    local owned_housing <const> = DATABASE:find_owned_housing(player.content_id)

    -- If the player has at least one estate and the proper LandData isn't empty, we can teleport
    if not owned_housing:has_no_estates() then
        local selected_estate = nil
        local fetchIds = getEstateIds

        if which_type == AETHERYTE_APARTMENT then
            if not owned_housing.apartment:is_empty() then
                selected_estate = owned_housing.apartment
                fetchIds = getApartmentIds
            end
        elseif which_type == AETHERYTE_FC then
            if not owned_housing.free_company:is_empty() then
                selected_estate = owned_housing.free_company
            end
        elseif which_type == AETHERYTE_PRIVATE then
            if not owned_housing.personal:is_empty() then
                selected_estate = owned_housing.personal
            end
        else
            -- TODO: Shared estates
        end

        if selected_estate ~= nil then
            local ward <const> = selected_estate.id.ward_index
            local division_plot_index <const> = selected_estate.id.unit.apartment_division_plot_index
            local territory_id <const>, pop_range_id <const> = fetchIds(id, division_plot_index)

            local builder = WarpBuilder()
            builder:with_vfx(112)
            builder:with_type(WARP_TYPE_TOWN_TRANSLATE)
            builder:with_visibility(PLAYER_VISIBILITY_FADE_OUT)
            builder:with_flags(PREPARE_ZONING_FLAG_PRESERVE_COMPANION)
            builder:to_housing_ward(territory_id, pop_range_id, ward)

            player:warp(builder)
            return
        end
    end

    -- Otherwise show error and bail
    player:send_eventlogmessage(LOGMSG_CANT_TELE_REQUIREMENTS_NOT_MET)
end

function doAction(player, in_combo)
    -- get the aetheryte they requested
    local id <const> = player.teleport_query.aetheryte_id

    -- Figure out what kind of aetheryte it is
    local aetheryte_type <const> = getAetheryteType(id, player.teleport_query.unk_flags)

    -- Then teleport accordingly when possible: the housing route can display an error and refuse if conditions aren't met
    if aetheryte_type ~= AETHERYTE_NORMAL then
        doHousingTeleport(player, id, aetheryte_type)
    else
        local builder = WarpBuilder()
        builder:with_type(WARP_TYPE_TELEPORT)
        builder:with_visibility(PLAYER_VISIBILITY_HIDE)
        builder:with_flags(PREPARE_ZONING_FLAG_UNK2 | PREPARE_ZONING_FLAG_PRESERVE_COMPANION)
        builder:to_aetheryte(id)

        player:warp(builder)
    end

    return EffectsBuilder()
end
