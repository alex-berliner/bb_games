# Shelf Life

An original two-player drafting game for the BattleBoy. Two cooks take jars from a shared market
and race to stock their pantries.

- On your turn take every jar of one kind from a crate (the rest slide onto the counter) or from
  the counter, and queue them in one of your five rows.
- When the market is empty, each full row shelves one jar. It scores 1 alone, or the length of
  each line it joins across and down.
- Jars that do not fit break and cost points. The first to take from the counter also gets the
  spoon: it costs a place on the floor, and starts the next round.
- A finished shelf ends the game. Bonuses: 2 a shelf, 7 a column, 10 for all five of a kind.
- D-pad: choose. A: take, then place. B: back.

`game/` is the rules and drawing (no hardware), `fw/` runs it on the board through
`../../bb_common/hal`.

```
(cd game && cargo test --release)
(cd fw && cargo build --release)
../../bb_common/tools/flash.sh fw/target/thumbv8m.main-none-eabihf/release/shelflife
../../bb_common/tools/web.sh               # play it in a browser
../../bb_common/tools/console.py 3 stat    # or demo: it plays itself
```

Last updated: 2026-12-29 15:46:26 EST
