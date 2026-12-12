required_rank = GM_RANK_DEBUG

function onCommand(player, args, name)
    -- Move to Limsa
    local builder = WarpBuilder()
    builder:with_position({ x = 0.0, y = 40.0, z = 0.0 })
    builder:to_territory_type(128)

    player:warp(builder)

    -- Unlock everything
    player:unlock_all()

    -- Complete all quests
    player:finish_quest(65535)

    printf(player, "Please log back out and in again!")
end
