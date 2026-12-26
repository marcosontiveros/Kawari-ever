function doAction(player, in_combo)
    local builder = WarpBuilder()
    builder:with_type(WARP_TYPE_RETURN)
    builder:with_visibility(PLAYER_VISIBILITY_HIDE)
    builder:with_flags(PREPARE_ZONING_FLAG_UNK2 | PREPARE_ZONING_FLAG_PRESERVE_COMPANION)
    builder:to_aetheryte(player.homepoint)

    player:warp(builder)

    return EffectsBuilder()
end
