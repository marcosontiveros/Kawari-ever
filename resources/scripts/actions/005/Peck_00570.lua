-- Wild Dodo's Peck. In a retail capture a level 4 wild dodo hit a level 7 Marauder for 5-6,
-- its auto-attacks did 4. Used about every 8 seconds.
POTENCY = 140

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:damage(DAMAGE_TYPE_PIERCING, player.parameters:calc_physical_damage(POTENCY))

    return effects
end
