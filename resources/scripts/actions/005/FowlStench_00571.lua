-- Wild Dodo's Fowl Stench. In a retail capture a level 4 wild dodo hit a level 7 Marauder for 12
-- (magic) and gave Accuracy Down. Its auto-attacks did 4.
-- TODO: the capture doesn't show how long Accuracy Down lasts.
POTENCY = 300
EFFECT_ACCURACY_DOWN = 28

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:damage(DAMAGE_TYPE_MAGIC, player.parameters:calc_physical_damage(POTENCY))
    effects:gain_effect(EFFECT_ACCURACY_DOWN, 0, 15.0)

    return effects
end
