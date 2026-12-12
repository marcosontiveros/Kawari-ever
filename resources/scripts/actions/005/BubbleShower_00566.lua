-- Megalocrab's Bubble Shower. In a retail capture a level 10 megalocrab hit a level 8 Marauder
-- for 21-28 (magic), its auto-attacks did 8. Used about every 11 seconds.
POTENCY = 300

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:damage(DAMAGE_TYPE_MAGIC, player.parameters:calc_physical_damage(POTENCY))

    return effects
end
