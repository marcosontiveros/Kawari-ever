-- Pugil's Screwdriver. In a retail capture a level 2 pugil hit a level 8 Marauder for 12,
-- its auto-attacks did 4. Used about every 12 seconds.
POTENCY = 300

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:damage(DAMAGE_TYPE_SLASHING, player.parameters:calc_physical_damage(POTENCY))

    return effects
end
