# Glow Burrow

An original two-player co-op maze chase for the BattleBoy. Two fireflies light a dark burrow
while blind moles hunt them by sound.

- D-pad: fly. A: flare (stuns nearby moles). Select: pause.
- Light 95% of the tunnels to go deeper. Every level is a new burrow.
- Moles hear movement: hold still for a moment and trackers lose you. They can still bump into you.
- Caught? Your partner revives you by touch. Both caught costs one of three shared hearts.
- 30 newly lit tiles earn a flare. Both flaring within a second sends every mole home.
- Blue moles, from level 2, put lights out.

`game/` is the rules and drawing (no hardware), `fw/` runs it on the board through
`../../bb_common/hal`.

```
(cd game && cargo test --release)
(cd fw && cargo build --release)
../../bb_common/tools/flash.sh fw/target/thumbv8m.main-none-eabihf/release/glow-burrow
../../bb_common/tools/web.sh               # play it in a browser
../../bb_common/tools/console.py 3 stat    # or demo: it plays itself; wash: fade a retained image
```

Last updated: 2026-12-29 15:46:26 EST
