# Point of Disorder

An original two-player game for the BattleBoy. Two quarrelsome committees fly ships made of
meeting-room junk across a chalkboard and tie up their rivals in red tape.

- D-pad: fly. A: dash, which pins tape where it starts and ends. B: honk, which clears shots and
  shoves rivals back. Select: pause.
- Close a loop of tape around rivals to deal with all of them.
- In co-op, touch ships to tie your tapes in a knot. Split up, dash round some rivals and touch
  again: that closes a shared loop, for double points. Flying over a partner's pin ties on too.
- A dash is safe and pops small rivals. Filing cabinets have to be looped.
- SOLIDARITY: co-op waves, a Chair every fourth. Out of hearts? Your partner loops you to bring
  you back. Between waves each seat votes for an upgrade; agree and it counts twice.
- SCHISM: a duel. Loop the other ship to take a heart.

`game/` is the rules and drawing (no hardware), `fw/` runs it on the board through
`../../bb_common/hal`.

```
(cd game && cargo test --release)
(cd fw && cargo build --release)
../../bb_common/tools/flash.sh fw/target/thumbv8m.main-none-eabihf/release/disorder
../../bb_common/tools/web.sh               # play it in a browser
../../bb_common/tools/console.py 3 stat    # or demo: it plays itself
```

Last updated: 2026-12-29 15:46:26 EST
