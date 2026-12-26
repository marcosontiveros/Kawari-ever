-- Aurelia's Numbing Tendrils. In a retail capture a level 4 aurelia hit a level 8 Marauder for 9
-- and gave Paralysis. Its auto-attacks did 4. Used about every 7 seconds.
-- TODO: the capture doesn't show how long Paralysis lasts.
POTENCY = 210
EFFECT_PARALYSIS = 17

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:damage(DAMAGE_TYPE_PIERCING, player.parameters:calc_physical_damage(POTENCY))
    effects:gain_effect(EFFECT_PARALYSIS, 0, 15.0)

    return effects
end
