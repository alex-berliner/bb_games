# BattleBoy games

One directory a game: `game/` is its rules and drawing with tests, `fw/` runs it. All need bb_common
beside this repo: if `../bb_common` is missing, run
`git clone https://github.com/alex-berliner/bb_common ../bb_common` here.

- **Someone wants to test, try, play or see a game:** run `../bb_common/tools/web.sh <game directory>`
  here. It builds the game and opens it in their browser. Do not only tell them the command.
- **After changing a game:** run it again. The open page reloads itself. If the build fails the page
  keeps the last good build, so fix the error before saying it is updated.
- Test the rules with `cargo test --release` in the game's `game/`.
- **Someone wants it on the device:** see "Start a game" in `../bb_common/README.md`. This replaces
  the game on the board.
