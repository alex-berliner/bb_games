# BattleBoy games

Original two-player games for the BattleBoy, a handheld with one screen between two people.

| Game | What it is |
|---|---|
| [Glow Burrow](glow_burrow) | co-op: two fireflies light a dark maze while blind moles hunt them by sound |
| [Point of Disorder](point_of_disorder) | co-op or a duel: dash, and tie up rivals in red tape |
| [Shelf Life](shelf_life) | turn by turn: draft jars from a market and stock your pantry |

## Play in a browser

Needs Rust (rustup) and Python 3.

```
git clone https://github.com/alex-berliner/bb_common
git clone https://github.com/alex-berliner/bb_games
cd bb_games
../bb_common/tools/web.sh glow_burrow point_of_disorder shelf_life
```

The two repos must sit side by side. Inside one game's directory, `../../bb_common/tools/web.sh`
runs just that game. Nothing leaves your computer.

MIT licensed: see [LICENSE](LICENSE).

Last updated: 2026-12-29 16:13:38 EST
