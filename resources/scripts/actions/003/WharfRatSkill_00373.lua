-- Wharf Rat's skill. In a retail capture it was used about 5 seconds into the fight, but it missed,
-- so the potency is a guess based on Little Ladybug's skill (370).
-- TODO: confirm the potency with a capture where it hits.
POTENCY = 200

function doAction(player, in_combo)
    effects = EffectsBuilder()
    effects:damage(DAMAGE_TYPE_PIERCING, player.parameters:calc_physical_damage(POTENCY))

    return effects
end
