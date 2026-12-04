-- Berserk (Marauder, level 6). Retail: status 86 on yourself, 60s recast.
-- TODO: its effect (the next weaponskills always crit and direct hit) isn't applied to the damage yet.
EFFECT_BERSERK = 86

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:gain_effect_self(EFFECT_BERSERK, 0, 15.0)

    return effects
end
