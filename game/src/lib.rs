//! Point of Disorder: two committees, one ship each, and a lot of red tape.
//!
//! A dash pins tape to the board where it starts and ends; the tape runs on from the last pin to
//! the ship. Whatever a closed loop of tape surrounds is dealt with, and the two ships' tapes
//! can close a loop together: in co-op, ships that touch tie their tapes in a knot, and touching
//! again closes the loop between the two knots. SOLIDARITY is co-op against waves of rivals, SCHISM is a duel.
#![no_std]

pub mod draw;
pub mod loops;

use loops::Loops;

pub const TICKS_PER_S: u32 = 60;
/// Position units in one pixel.
pub const Q: i32 = 256;
pub const FIELD_W: i32 = 320;
pub const FIELD_H: i32 = 432;
const MARGIN: i32 = 14;
const MAX_PINS: usize = 24;
const MAX_RIVALS: usize = 24;
const MAX_SHOTS: usize = 48;
const BOSS_EVERY: u32 = 4;
pub const HORN_FX: u16 = 18;
pub const LOOP_FX: u16 = 24;
pub const KNOT_FX: u16 = 20;
/// Pixels between ships that ties their tapes, and that they must part by to tie again.
const TIE: i32 = 26;
const PART: i32 = 44;
/// Pixels from a partner's pin that ties on to it.
const TIE_PIN: i32 = 12;

/// One seat's buttons as that seat sees them; `dirs` is up, right, down, left from bit 0.
#[derive(Clone, Copy, Default)]
pub struct Buttons {
    pub dirs: u8,
    pub a: bool,
    pub b: bool,
    pub pause: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct V {
    pub x: i32,
    pub y: i32,
}

impl V {
    pub const fn px(x: i32, y: i32) -> V {
        V { x: x * Q, y: y * Q }
    }
    pub fn to_px(self) -> (i32, i32) {
        (self.x >> 8, self.y >> 8)
    }
    /// Squared distance in pixels.
    pub fn dist2(self, o: V) -> i32 {
        let (dx, dy) = ((self.x - o.x) >> 8, (self.y - o.y) >> 8);
        dx * dx + dy * dy
    }
    /// A step of `speed` units towards `to`.
    fn towards(self, to: V, speed: i32) -> V {
        let (dx, dy) = ((to.x - self.x) >> 4, (to.y - self.y) >> 4);
        let len = ((dx * dx + dy * dy) as u32).isqrt().max(1) as i32;
        V { x: dx * speed / len, y: dy * speed / len }
    }
    fn add(self, o: V) -> V {
        V { x: self.x + o.x, y: self.y + o.y }
    }
    fn kept_in(self) -> V {
        V {
            x: self.x.clamp(MARGIN * Q, (FIELD_W - MARGIN) * Q),
            y: self.y.clamp(MARGIN * Q, (FIELD_H - MARGIN) * Q),
        }
    }
}

/// Eight headings, clockwise from up, in 1/256.
pub const HEADINGS: [(i32, i32); 8] =
    [(0, -256), (181, -181), (256, 0), (181, 181), (0, 256), (-181, 181), (-256, 0), (-181, -181)];

fn heading(dirs: u8) -> Option<usize> {
    let bit = |n: u8| (dirs >> n & 1) as i32;
    let (x, y) = (bit(1) - bit(3), bit(2) - bit(0));
    HEADINGS.iter().position(|h| (x, y) != (0, 0) && (h.0.signum(), h.1.signum()) == (x, y))
}

pub struct Faction {
    pub name: &'static str,
    pub motto: &'static str,
    pub perk: &'static str,
}

pub const FACTIONS: [Faction; 6] = [
    Faction { name: "BREAD BLOC", motto: "CRUSTS FOR ALL", perk: "+1 HEART" },
    Faction { name: "NIGHT SHIFT", motto: "WE MEET AT 3 AM", perk: "QUICK DASHES" },
    Faction { name: "READING GROUP", motto: "CHAPTER 1, AGAIN", perk: "TAPE LASTS LONGER" },
    Faction { name: "BIKE COLLECTIVE", motto: "NO BRAKES", perk: "FASTER SHIP" },
    Faction { name: "BRASS BAND", motto: "LOUDER IS RIGHTER", perk: "+1 HORN" },
    Faction { name: "SUBCOMMITTEE", motto: "PENDING APPROVAL", perk: "LONGER DASHES" },
];

pub struct Motion {
    pub name: &'static str,
    pub what: &'static str,
}

pub const MOTIONS: [Motion; 6] = [
    Motion { name: "SOUP BREAK", what: "HEAL TWO HEARTS" },
    Motion { name: "MORE COFFEE", what: "QUICKER DASHES" },
    Motion { name: "MORE TAPE", what: "TAPE LASTS LONGER" },
    Motion { name: "OILED WHEELS", what: "FASTER SHIP" },
    Motion { name: "SPARE HORN", what: "+1 HORN, REFILLED" },
    Motion { name: "BIG STRIDES", what: "LONGER DASHES" },
];

pub const QUIPS: [&str; 8] = [
    "THE SNACKS HAVE SPLIT",
    "MINUTES: DISPUTED",
    "QUORUM WAS A TRAP",
    "THE AGENDA RESIGNED",
    "WHO INVITED THEM?",
    "ALL AGREED. ALAS.",
    "THE KETTLE ABSTAINS",
    "A NEW PAPER IS OUT",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Solidarity,
    Schism,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Title { mode: Mode, ready: [bool; 2] },
    Pick { ready: [bool; 2] },
    Play,
    Paused,
    /// Between waves: each seat picks one of three motions.
    Vote { options: [u8; 3], cursor: [u8; 2], voted: [bool; 2] },
    /// Ticks before it can be left, and who won a duel.
    Over { wait: u16, winner: Option<usize> },
}

#[derive(Clone, Copy, Default)]
pub struct Pin {
    pub at: V,
    /// Shared with the partner's tape.
    pub tied: bool,
    born: u32,
}

#[derive(Clone, Copy)]
pub struct Ship {
    pub pos: V,
    pub face: usize,
    pub faction: usize,
    pub hearts: u8,
    pub max_hearts: u8,
    pub horns: u8,
    max_horns: u8,
    /// Ticks of the dash left, and until the next one.
    pub dash: u16,
    pub cool: u16,
    /// Ticks it cannot be hurt.
    pub safe: u16,
    pub horn_age: u16,
    pub score: u32,
    pins: [Pin; MAX_PINS],
    n_pins: usize,
    speed: i32,
    dash_len: u16,
    cool_len: u16,
    tape_life: u32,
}

impl Ship {
    fn new(seat: usize, faction: usize) -> Ship {
        let mut s = Ship {
            pos: V::default(),
            face: 0,
            faction,
            hearts: 3,
            max_hearts: 3,
            horns: 2,
            max_horns: 2,
            dash: 0,
            cool: 0,
            safe: 0,
            horn_age: u16::MAX,
            score: 0,
            pins: [Pin::default(); MAX_PINS],
            n_pins: 0,
            speed: 400,
            dash_len: 13,
            cool_len: 20,
            tape_life: 240,
        };
        match faction {
            0 => (s.hearts, s.max_hearts) = (4, 4),
            1 => s.cool_len = 12,
            2 => s.tape_life = 330,
            3 => s.speed = 500,
            4 => (s.horns, s.max_horns) = (3, 3),
            _ => s.dash_len = 16,
        }
        s.place(seat);
        s
    }

    fn place(&mut self, seat: usize) {
        self.pos = V::px(FIELD_W / 2, if seat == 0 { FIELD_H - 50 } else { 50 });
        self.face = if seat == 0 { 0 } else { 4 };
        self.n_pins = 0;
        self.dash = 0;
        self.cool = 0;
        self.safe = 90;
        self.horn_age = u16::MAX;
    }

    pub fn down(&self) -> bool {
        self.hearts == 0
    }
    pub fn pins(&self) -> &[Pin] {
        &self.pins[..self.n_pins]
    }
    /// Every stretch of tape, the last one running to the ship.
    pub fn tape(&self) -> impl Iterator<Item = (V, V)> + '_ {
        let ends = self.pins().iter().skip(1).map(|p| p.at).chain(core::iter::once(self.pos));
        self.pins().iter().map(|p| p.at).zip(ends)
    }

    fn pin(&mut self, tick: u32) {
        self.pin_at(self.pos, tick, false);
    }

    fn pin_at(&mut self, at: V, tick: u32, tied: bool) {
        if self.n_pins == MAX_PINS {
            self.pins.copy_within(1.., 0);
            self.n_pins -= 1;
        }
        self.pins[self.n_pins] = Pin { at, tied, born: tick };
        self.n_pins += 1;
    }

    fn hurt(&mut self) {
        if self.safe == 0 && self.dash == 0 && self.hearts > 0 {
            self.hearts -= 1;
            self.safe = 90;
            if self.hearts == 0 {
                self.n_pins = 0;
            }
        }
    }

    fn adopt(&mut self, motion: u8) {
        match motion {
            0 => self.hearts = (self.hearts + 2).min(self.max_hearts),
            1 => self.cool_len = (self.cool_len - self.cool_len / 4).max(6),
            2 => self.tape_life = (self.tape_life + 60).min(600),
            3 => self.speed = (self.speed + 50).min(700),
            4 => {
                self.max_horns = (self.max_horns + 1).min(5);
                self.horns = self.max_horns;
            }
            _ => self.dash_len = (self.dash_len + 2).min(22),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Drifts at the nearest ship.
    Leaflet,
    /// Keeps its distance and shouts.
    Megaphone,
    /// Slow, and a dash only bounces off: it has to be taped.
    Cabinet,
    /// Dashed, it splits into two leaflets that disagree; taped, it goes quietly.
    Caucus,
    /// Every fourth wave.
    Chair,
}

#[derive(Clone, Copy)]
pub struct Rival {
    pub kind: Kind,
    /// Which of two factions: their shots hit each other's.
    pub side: usize,
    pub pos: V,
    pub hp: u8,
    /// Ticks since it was last hit.
    pub hit: u16,
    timer: u16,
    push: V,
}

#[derive(Clone, Copy)]
pub struct Shot {
    pub pos: V,
    vel: V,
    pub side: usize,
}

/// A fixed-size list that ignores what does not fit.
pub struct List<T, const N: usize> {
    items: [T; N],
    n: usize,
}

impl<T: Copy, const N: usize> List<T, N> {
    fn new(fill: T) -> Self {
        Self { items: [fill; N], n: 0 }
    }
    fn push(&mut self, t: T) {
        if self.n < N {
            self.items[self.n] = t;
            self.n += 1;
        }
    }
    fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        let mut n = 0;
        for i in 0..self.n {
            if keep(&self.items[i]) {
                self.items[n] = self.items[i];
                n += 1;
            }
        }
        self.n = n;
    }
    pub fn all(&self) -> &[T] {
        &self.items[..self.n]
    }
    fn all_mut(&mut self) -> &mut [T] {
        &mut self.items[..self.n]
    }
}

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn below(&mut self, n: u32) -> u32 {
        (self.next() >> 8) % n
    }
}

pub struct Game {
    pub phase: Phase,
    pub mode: Mode,
    pub wave: u32,
    pub tick: u32,
    pub ships: [Ship; 2],
    pub rivals: List<Rival, MAX_RIVALS>,
    pub shots: List<Shot, MAX_SHOTS>,
    pub loops: Loops,
    pub quip: usize,
    /// The last knot tied, for drawing.
    pub knot_at: V,
    pub knot_age: u16,
    /// The ships have not parted since their last knot.
    together: bool,
    on_pin: [bool; 2],
    to_spawn: u32,
    spawn_in: u16,
    prev: [Buttons; 2],
    rng: Rng,
}

impl Game {
    pub fn new(seed: u32) -> Self {
        let rival = Rival { kind: Kind::Leaflet, side: 0, pos: V::default(), hp: 0, hit: 0, timer: 0, push: V::default() };
        Game {
            phase: Phase::Title { mode: Mode::Solidarity, ready: [false; 2] },
            mode: Mode::Solidarity,
            wave: 1,
            tick: 0,
            ships: [Ship::new(0, 0), Ship::new(1, 1)],
            rivals: List::new(rival),
            shots: List::new(Shot { pos: V::default(), vel: V::default(), side: 0 }),
            loops: Loops::new(),
            quip: 0,
            knot_at: V::default(),
            knot_age: u16::MAX,
            together: false,
            on_pin: [false; 2],
            to_spawn: 0,
            spawn_in: 0,
            prev: [Buttons::default(); 2],
            rng: Rng(seed | 1),
        }
    }

    pub fn boss_wave(&self) -> bool {
        self.wave % BOSS_EVERY == 0
    }

    fn start_wave(&mut self) {
        self.rivals.n = 0;
        self.shots.n = 0;
        self.loops.age = u16::MAX;
        self.knot_age = u16::MAX;
        for (seat, s) in self.ships.iter_mut().enumerate() {
            s.hearts = s.hearts.max(1); // a downed ship rejoins
            s.place(seat);
        }
        self.to_spawn = (3 + self.wave * 3 / 2).min(18);
        self.spawn_in = 60;
        if self.mode == Mode::Solidarity && self.boss_wave() {
            self.to_spawn /= 2;
            let hp = (8 + self.wave).min(30) as u8;
            self.add_rival(Kind::Chair, 0, V::px(FIELD_W / 2, FIELD_H / 2), hp);
        }
        self.quip = self.rng.below(QUIPS.len() as u32) as usize;
        self.phase = Phase::Play;
    }

    fn add_rival(&mut self, kind: Kind, side: usize, pos: V, hp: u8) {
        let timer = self.rng.below(60) as u16;
        self.rivals.push(Rival { kind, side, pos, hp, hit: u16::MAX, timer, push: V::default() });
    }

    /// One 60th of a second.
    pub fn step(&mut self, now: [Buttons; 2]) {
        self.tick = self.tick.wrapping_add(1);
        self.rng.next(); // when the players press decides the run
        let prev = core::mem::replace(&mut self.prev, now);
        let a = [0, 1].map(|i| now[i].a && !prev[i].a);
        let b = [0, 1].map(|i| now[i].b && !prev[i].b);
        let tapped = [0, 1].map(|i| now[i].dirs & !prev[i].dirs);
        let pause = (0..2).any(|i| now[i].pause && !prev[i].pause);
        // -1, 0 or 1 through a menu, as the seat sees it.
        let menu = tapped.map(|t| (t & 0b0110 != 0) as i32 - (t & 0b1001 != 0) as i32);

        match &mut self.phase {
            Phase::Title { mode, ready } => {
                for i in 0..2 {
                    if menu[i] != 0 {
                        *mode = if *mode == Mode::Solidarity { Mode::Schism } else { Mode::Solidarity };
                        *ready = [false; 2]; // nobody is held to a mode they did not see
                    }
                    ready[i] |= a[i];
                }
                if *ready == [true; 2] {
                    self.mode = *mode;
                    self.phase = Phase::Pick { ready: [false; 2] };
                }
            }
            Phase::Pick { ready } => {
                let n = FACTIONS.len() as i32;
                for i in 0..2 {
                    if !ready[i] {
                        self.ships[i].faction = (self.ships[i].faction as i32 + menu[i]).rem_euclid(n) as usize;
                    }
                    ready[i] = (ready[i] || a[i]) && !b[i];
                }
                if *ready == [true; 2] {
                    self.ships = [0, 1].map(|i| Ship::new(i, self.ships[i].faction));
                    self.wave = 1;
                    self.start_wave();
                }
            }
            Phase::Paused if pause => self.phase = Phase::Play,
            Phase::Paused => {}
            Phase::Vote { options, cursor, voted } => {
                for i in 0..2 {
                    if !voted[i] {
                        cursor[i] = (cursor[i] as i32 + menu[i]).rem_euclid(3) as u8;
                    }
                    voted[i] |= a[i];
                }
                if *voted == [true; 2] {
                    let picks = [0, 1].map(|i| options[cursor[i] as usize]);
                    for i in 0..2 {
                        self.ships[i].hearts = self.ships[i].hearts.max(1);
                        self.ships[i].adopt(picks[i]);
                        if picks[0] == picks[1] {
                            self.ships[i].adopt(picks[i]); // carried unanimously
                        }
                    }
                    self.wave += 1;
                    self.start_wave();
                }
            }
            Phase::Over { wait, .. } => {
                *wait = wait.saturating_sub(1);
                if *wait == 0 && (a[0] || a[1]) {
                    self.phase = Phase::Title { mode: self.mode, ready: [false; 2] };
                }
            }
            Phase::Play if pause => self.phase = Phase::Paused,
            Phase::Play => {
                self.loops.age = self.loops.age.saturating_add(1);
                for i in 0..2 {
                    // Seat 2 sits opposite: its directions are turned round.
                    let d = now[i].dirs;
                    let d = if i == 1 { (d << 2 | d >> 2) & 0xF } else { d };
                    self.fly(i, heading(d), a[i], b[i]);
                }
                self.tie();
                self.move_rivals();
                self.move_shots();
                if self.tick % 4 == 0 {
                    self.close_loops();
                }
                self.rivals.retain(|r| r.hp > 0);
                self.spawn();
                self.finish();
            }
        }
    }

    fn fly(&mut self, i: usize, dir: Option<usize>, dash: bool, horn: bool) {
        let tick = self.tick;
        let s = &mut self.ships[i];
        s.safe = s.safe.saturating_sub(1);
        s.cool = s.cool.saturating_sub(1);
        s.horn_age = s.horn_age.saturating_add(1);
        while s.n_pins > 0 && tick.wrapping_sub(s.pins[0].born) > s.tape_life {
            s.pins.copy_within(1.., 0);
            s.n_pins -= 1;
        }
        if s.down() {
            return;
        }
        if s.dash == 0 {
            s.face = dir.unwrap_or(s.face);
            if dash && s.cool == 0 {
                s.pin(tick);
                s.dash = s.dash_len;
            }
        }
        let speed = if s.dash > 0 { 1500 } else if dir.is_some() { s.speed } else { 0 };
        let (hx, hy) = HEADINGS[s.face];
        s.pos = s.pos.add(V { x: hx * speed / 256, y: hy * speed / 256 }).kept_in();
        if s.dash > 0 {
            s.dash -= 1;
            if s.dash == 0 {
                s.pin(tick);
                s.cool = s.cool_len;
                s.safe = s.safe.max(6);
            }
        }
        if horn && s.horns > 0 {
            s.horns -= 1;
            s.horn_age = 0;
            let at = s.pos;
            self.shots.retain(|shot| shot.pos.dist2(at) > 110 * 110);
            for r in self.rivals.all_mut() {
                if r.pos.dist2(at) < 90 * 90 && r.kind != Kind::Chair {
                    let away = r.pos.towards(at, 1400);
                    r.push = V { x: -away.x, y: -away.y };
                }
            }
        }
    }

    /// Co-op: join the tapes where the ships touch, or where one flies over the other's pin.
    fn tie(&mut self) {
        self.knot_age = self.knot_age.saturating_add(1);
        if self.mode == Mode::Schism || self.ships.iter().any(|s| s.down()) {
            return;
        }
        let d2 = self.ships[0].pos.dist2(self.ships[1].pos);
        if d2 > PART * PART {
            self.together = false;
        } else if d2 < TIE * TIE && !self.together {
            self.together = true;
            self.knot_both();
        }
        for i in 0..2 {
            let me = self.ships[i].pos;
            let pin = self.ships[1 - i].pins().iter().find(|p| p.at.dist2(me) < TIE_PIN * TIE_PIN).map(|p| p.at);
            if let (Some(at), false, false) = (pin, self.on_pin[i], self.together) {
                self.ships[i].pin_at(at, self.tick, true);
                (self.knot_at, self.knot_age) = (at, 0);
            }
            self.on_pin[i] = pin.is_some();
        }
    }

    /// Pin both tapes halfway between the ships.
    fn knot_both(&mut self) {
        let [a, b] = self.ships.map(|s| s.pos);
        let at = V { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
        for s in &mut self.ships {
            s.pin_at(at, self.tick, true);
        }
        (self.knot_at, self.knot_age) = (at, 0);
    }

    fn move_rivals(&mut self) {
        let ships = self.ships;
        let haste = (self.wave as i32 * 6).min(90);
        let mut born = [None; 4];
        let mut n_born = 0;
        for r in self.rivals.items[..self.rivals.n].iter_mut() {
            r.hit = r.hit.saturating_add(1);
            r.timer = r.timer.wrapping_add(1);
            let Some(prey) = ships.iter().filter(|s| !s.down()).min_by_key(|s| s.pos.dist2(r.pos)) else { return };
            let d2 = prey.pos.dist2(r.pos);
            let mut speed = match r.kind {
                Kind::Leaflet => 190 + haste,
                Kind::Megaphone if d2 < 100 * 100 => -130,
                Kind::Megaphone if d2 < 130 * 130 => 0,
                Kind::Megaphone => 150 + haste / 2,
                Kind::Cabinet => 110 + haste / 2,
                Kind::Caucus => 140 + haste / 2,
                Kind::Chair => 70,
            };
            if ships.iter().any(|s| s.tape().any(|(a, b)| near_line(r.pos, a, b, 9))) {
                speed /= 2; // tape is sticky
            }
            r.pos = r.pos.add(r.pos.towards(prey.pos, speed)).add(r.push).kept_in();
            r.push = V { x: r.push.x * 7 / 8, y: r.push.y * 7 / 8 };

            match r.kind {
                Kind::Megaphone if r.timer >= 130 => {
                    r.timer = 0;
                    self.shots.push(Shot { pos: r.pos, vel: r.pos.towards(prey.pos, 420), side: r.side });
                }
                Kind::Chair => {
                    if r.timer % 100 == 0 {
                        // Eight ways, turned a little every other time.
                        for (hx, hy) in HEADINGS {
                            let (x, y) = if r.timer % 200 == 0 { (hx, hy) } else { ((hx * 236 - hy * 98) / 256, (hx * 98 + hy * 236) / 256) };
                            self.shots.push(Shot { pos: r.pos, vel: V { x: x * 5 / 4, y: y * 5 / 4 }, side: r.side });
                        }
                    }
                }
                _ => {}
            }
        }
        // Ships against rivals.
        for i in 0..2 {
            for r in self.rivals.items[..self.rivals.n].iter_mut() {
                let s = &mut self.ships[i];
                if s.down() || r.hp == 0 {
                    continue;
                }
                let reach = if r.kind == Kind::Chair { 34 } else { 19 };
                if r.pos.dist2(s.pos) > reach * reach {
                    continue;
                }
                if s.dash == 0 {
                    s.hurt();
                } else if r.hit > 16 {
                    r.hit = 0;
                    if r.kind == Kind::Cabinet {
                        continue;
                    }
                    r.hp -= 1;
                    if r.hp == 0 {
                        s.score += 5;
                        if r.kind == Kind::Caucus {
                            for (side, dx) in [(0, -22), (1, 22)] {
                                if n_born < born.len() {
                                    born[n_born] = Some((side, r.pos.add(V::px(dx, 0)).kept_in()));
                                    n_born += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        for (side, pos) in born.into_iter().flatten() {
            self.add_rival(Kind::Leaflet, side, pos, 1);
        }
    }

    fn move_shots(&mut self) {
        let (ships, rivals) = (&mut self.ships, &mut self.rivals);
        for s in self.shots.all_mut() {
            s.pos = s.pos.add(s.vel);
        }
        self.shots.retain(|shot| {
            let (x, y) = shot.pos.to_px();
            if !(0..FIELD_W).contains(&x) || !(0..FIELD_H).contains(&y) {
                return false;
            }
            for s in ships.iter_mut() {
                if !s.down() && s.dash == 0 && s.pos.dist2(shot.pos) < 11 * 11 {
                    s.hurt();
                    return false;
                }
            }
            for r in rivals.all_mut() {
                // The infighting: a shout meant for you hits the other lot.
                if r.side != shot.side && r.hp > 0 && r.pos.dist2(shot.pos) < 12 * 12 {
                    r.hp -= 1;
                    r.hit = 0;
                    return false;
                }
            }
            true
        });
    }

    fn close_loops(&mut self) {
        // Each ship's own tape first, so a loop only counts as shared if it took both.
        for seats in [0b01, 0b10, 0b11] {
            if seats == 0b11 && self.mode == Mode::Schism {
                continue;
            }
            if self.loops.find(&self.ships, seats) {
                self.settle(seats);
            }
        }
    }

    /// Deal with everything inside the loop just found.
    fn settle(&mut self, seats: u8) {
        let mut caught = 0;
        for r in self.rivals.all_mut() {
            if r.hp > 0 && self.loops.inside(r.pos) {
                r.hit = 0;
                r.hp = if r.kind == Kind::Chair { r.hp.saturating_sub(4) } else { 0 };
                caught += 1;
            }
        }
        let shared = seats == 0b11;
        let points = 10 * caught * caught * if shared { 2 } else { 1 };
        for i in 0..2 {
            let inside = self.loops.inside(self.ships[i].pos);
            let s = &mut self.ships[i];
            if seats >> i & 1 == 1 {
                s.score += points;
                s.n_pins = 0;
            } else if inside && self.mode == Mode::Schism {
                s.dash = 0;
                s.hurt();
            } else if inside && s.down() {
                s.hearts = 2.min(s.max_hearts); // talked round
                s.safe = 120;
            }
        }
        self.loops.keep(seats, caught);
        if shared && self.together {
            self.knot_both(); // the knot that closed this loop starts the next
        }
    }

    fn spawn(&mut self) {
        let duel = self.mode == Mode::Schism;
        if duel {
            self.to_spawn = (self.rivals.n < 3) as u32;
        }
        if self.to_spawn == 0 || self.rivals.n >= MAX_RIVALS - 4 {
            return;
        }
        self.spawn_in = self.spawn_in.saturating_sub(1);
        if self.spawn_in > 0 {
            return;
        }
        self.spawn_in = if duel { 240 } else { 70u32.saturating_sub(self.wave * 3).max(30) as u16 };
        self.to_spawn -= 1;
        // From the sides, so neither seat has them at its back.
        let x = if self.rng.below(2) == 0 { MARGIN } else { FIELD_W - MARGIN };
        let y = 90 + self.rng.below(FIELD_H as u32 - 180) as i32;
        let roll = self.rng.below(10 + self.wave.min(8) * 2);
        let kind = match roll {
            _ if duel => Kind::Leaflet,
            0..=11 => Kind::Leaflet,
            12..=16 => Kind::Megaphone,
            17..=20 => Kind::Caucus,
            _ => Kind::Cabinet,
        };
        let side = self.rng.below(2) as usize;
        self.add_rival(kind, side, V::px(x, y), 1);
    }

    fn finish(&mut self) {
        let down = self.ships.map(|s| s.down());
        let over = |winner| Phase::Over { wait: 60, winner };
        match self.mode {
            Mode::Schism if down[0] || down[1] => {
                self.phase = over((down[0] != down[1]).then_some(down[0] as usize));
            }
            Mode::Solidarity if down == [true; 2] => self.phase = over(None),
            Mode::Solidarity if self.to_spawn == 0 && self.rivals.n == 0 => {
                let mut deck = [0u8, 1, 2, 3, 4, 5];
                for i in 0..3 {
                    deck.swap(i, i + self.rng.below(6 - i as u32) as usize);
                }
                self.phase = Phase::Vote { options: [deck[0], deck[1], deck[2]], cursor: [0; 2], voted: [false; 2] };
            }
            _ => {}
        }
    }

    /// A computer player, for the demo and the tests: buttons as `seat` (0 or 1) would press them.
    pub fn autopilot(&self, seat: usize) -> Buttons {
        let mut b = Buttons::default();
        if self.phase == Phase::Paused {
            return b;
        }
        b.a = self.tick % 8 < 4;
        if self.phase != Phase::Play {
            return b;
        }
        let (me, mate) = (&self.ships[seat], &self.ships[1 - seat]);
        let mate_first = mate.down() || self.mode == Mode::Schism;
        let nearest = self.rivals.all().iter().min_by_key(|r| r.pos.dist2(me.pos)).map(|r| r.pos);
        let Some(target) = (if mate_first { Some(mate.pos) } else { nearest }) else { return b };
        // Round the target, corner by corner.
        let corner = (self.tick / 34 + seat as u32 * 2) % 4;
        let (ox, oy) = [(-46, -46), (46, -46), (46, 46), (-46, 46)][corner as usize];
        let goal = target.add(V::px(ox, oy)).kept_in();
        let (dx, dy) = ((goal.x - me.pos.x) >> 8, (goal.y - me.pos.y) >> 8);
        let far = |d: i32, other: i32| d.abs() > 8 && d.abs() * 2 > other.abs();
        let mut dirs = 0u8;
        if far(dy, dx) { dirs |= if dy < 0 { 1 } else { 4 }; }
        if far(dx, dy) { dirs |= if dx > 0 { 2 } else { 8 }; }
        b.dirs = if seat == 1 { (dirs << 2 | dirs >> 2) & 0xF } else { dirs };
        b.b = self.tick % 16 == 0 && self.shots.all().iter().filter(|s| s.pos.dist2(me.pos) < 50 * 50).count() >= 2;
        b
    }
}

/// Whether `p` is within `r` pixels of the line from `a` to `b`.
fn near_line(p: V, a: V, b: V, r: i32) -> bool {
    let ((px, py), (ax, ay), (bx, by)) = (p.to_px(), a.to_px(), b.to_px());
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = (dx * dx + dy * dy).max(1);
    let t = ((px - ax) * dx + (py - ay) * dy).clamp(0, len2);
    let (cx, cy) = (px - ax - dx * t / len2, py - ay - dy * t / len2);
    cx * cx + cy * cy <= r * r
}
