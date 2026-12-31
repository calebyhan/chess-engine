# Playing on Lichess

The engine plays through [lichess-bot](https://github.com/lichess-bot-devs/lichess-bot),
which `scripts\setup-lichess.ps1` installs into `tools\` with its own Python.

    scripts\setup-lichess.ps1          once
    scripts\lichess.ps1 -SaveToken     asks for the token, stores it in lichess.token
    scripts\lichess.ps1 -Check         shows whose token it is
    scripts\lichess.ps1 -Upgrade       makes it a bot account. Cannot be undone
    scripts\lichess.ps1 -Build         builds the engine into builds\lichess.exe
    scripts\lichess.ps1                plays until Ctrl+C

The account must be new: Lichess refuses to upgrade one that has played a game. The
token needs only the permission to play with the bot API (`bot:play`). Never commit
it. Git ignores every `*.token` file. The script refuses to play through an account
that is not a bot account.

`config.yml` holds the settings: standard chess, bullet to rapid, one game at a time,
4 threads and 512 MB. It accepts challenges from anyone, and challenges another bot
to a rated game after half an hour without one. It sends no chat messages and uses no
opening book or tablebase. Ctrl+C finishes the current game first, and a second
Ctrl+C stops at once.

Games are saved in `data\lichess`. After changing the engine, build it again.

`tools\lichess-bot\venv\Scripts\python.exe lichess\test_game.py` plays a whole game
through lichess-bot without Lichess or a token, in about a minute.
