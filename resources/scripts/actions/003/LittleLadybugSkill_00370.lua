-- Little Ladybug's skill. In a retail capture it hit a level 3 Marauder for 4 (auto-attacks did 1),
-- about every 6.5 seconds.
POTENCY = 220

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:damage(DAMAGE_TYPE_BLUNT, player.parameters:calc_physical_damage(POTENCY))

    return effects
end
