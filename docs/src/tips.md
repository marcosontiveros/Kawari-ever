# Tips

Here's various things possible with Kawari you might want to know!

## Moving around zones faster

With Kawari we have numerous options to aid exploration without a client-side plugin!

* You can switch to a flying camera with the `!spectator` [debug command](debug_commands.md).
* You can use the [`!nudge` debug command](debug_commands.md) to quickly teleport in a direction.
* If you know an exact spot to go, use the `//gm pos <x> <y> <z>` command to teleport there.
* You can quickly mount onto anything with [`!mount` debug command](debug_commands.md).
* You can change your speed with the [`//gm speed <factor>` GM command](gm_commands.md), which applies to the spectator camera and mounts.

## Importing your character from retail

It's possible to import an existing character from the retail server using [Auracite](https://github.com/redstrate/Auracite). You can upload the backup ZIP on the account management page.

## Legacy Mark/Tattoo

This is currently only possible by manually editing the database.

1. Open the database and find the row in the `character_data` table you want to edit.
2. Look at the `chara_make` column, this is where you'll find JSON. You can copy this to a text editor so it's easier to work with.
3. Go to the thirteenth value of the first array, that is the character's facial features. (If you have no facial features selected, this value would be zero.)
4. We need to set the left-most bit. For example: if you don't care about any other facial feature, set this value to 128.
