POTENCY = 100
COMBO_POTENCY = 250 -- After Heavy Swing

function doAction(player, in_combo)
    effects = EffectsBuilder()

    local potency = POTENCY
    if in_combo then
        potency = COMBO_POTENCY
    end

    effects:damage(DAMAGE_TYPE_SLASHING, player.parameters:calc_physical_damage(potency))

    return effects
end
