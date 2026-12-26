required_rank = GM_RANK_DEBUG
command_sender = "[teri] "

function onCommand(player, args, name)
    local id = args[1]

    local builder = WarpBuilder()
    builder:to_territory_type(id)

    player:warp(builder)

    printf(player, "Changing territory to %s.", id)
end
