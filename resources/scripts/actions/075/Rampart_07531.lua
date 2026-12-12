-- Rampart (tank role action, level 8). Retail: status 1191 on yourself, 90s recast.
-- TODO: its effect (20% less damage taken) isn't applied to the damage yet.
EFFECT_RAMPART = 1191

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:gain_effect_self(EFFECT_RAMPART, 0, 20.0)

    return effects
end
