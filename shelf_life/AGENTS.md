# A BattleBoy game

It runs on the BattleBoy, a two-player handheld, and in a browser. Both need bb_common beside this
directory: if `../bb_common` is missing, `git clone https://github.com/alex-berliner/bb_common ../bb_common`.

- **Someone wants to test, try, play or see the game:** run `../bb_common/tools/web.sh` here. It
  builds the game and opens it in their browser. Do not only tell them the command.
- **After changing the game:** run it again. The open page reloads itself. If the build fails the
  page keeps the last good build, so fix the error before saying it is updated.
- **Someone wants it on the device:** see "Start a game" in `../bb_common/README.md`. This replaces
  the game on the board.
