POTENCY = 90 -- Melee auto-attacks have a potency of 90 (confirmed for Marauder with a retail capture)

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:damage(DAMAGE_TYPE_PHYSICAL, player.parameters:calc_auto_attack_damage(POTENCY))

    return effects
end
