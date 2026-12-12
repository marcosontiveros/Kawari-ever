-- Lost Lamb's skill. In a retail capture it hit a level 5 Marauder for 4 (its auto-attacks did 2-3),
-- about every 6 seconds. Lost Lambs also hit softer than other enemies of their level, which their
-- timeline handles with "damage_percent".
POTENCY = 160

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:damage(DAMAGE_TYPE_BLUNT, player.parameters:calc_physical_damage(POTENCY))

    return effects
end
