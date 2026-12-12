-- Puk Hatchling's Fireball. In a retail capture the hatchlings started casting it but died before
-- it landed, so the damage and how often it's used are a guess.
POTENCY = 150

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:damage(DAMAGE_TYPE_MAGIC, player.parameters:calc_physical_damage(POTENCY))

    return effects
end
