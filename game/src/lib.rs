//! Shelf Life: two cooks draft jars from shared crates and stock their pantries.
//!
//! A turn takes every jar of one kind from a crate (the rest slide onto the counter) or from the
//! counter, and queues them in one of five rows holding 1 to 5. When the market is empty each
//! full row shelves one jar, which scores by the neighbours it joins; jars that did not fit are
//! broken and cost points. A finished pantry shelf ends the game.
#![no_std]

pub mod draw;

pub const TICKS_PER_S: u32 = 60;
pub const KINDS: usize = 5;
pub const N: usize = 5;
pub const CRATES: usize = 5;
/// The counter, as a source.
pub const COUNTER: usize = CRATES;
/// The floor, as a row.
pub const FLOOR: usize = N;
const PER_KIND: u8 = 20;
pub const BREAKS: [i32; 7] = [1, 1, 2, 2, 2, 3, 3];
pub const ROW_BONUS: i32 = 2;
pub const COLUMN_BONUS: i32 = 7;
pub const KIND_BONUS: i32 = 10;
const BEAT: u16 = 40;

/// One seat's buttons as that seat sees them; `dirs` is up, right, down, left from bit 0.
#[derive(Clone, Copy, Default)]
pub struct Buttons {
    pub dirs: u8,
    pub a: bool,
    pub b: bool,
}

/// The pantry column where `kind` belongs on shelf `row`: once in every row and column.
pub fn column(row: usize, kind: usize) -> usize {
    (kind + row * 2) % N
}
pub fn kind_at(row: usize, col: usize) -> usize {
    (col + N * 2 - row * 2) % N
}

#[derive(Clone, Copy, Default)]
pub struct Row {
    pub kind: usize,
    pub n: usize,
}

#[derive(Clone, Copy, Default)]
pub struct Cook {
    pub rows: [Row; N],
    pub shelf: [[bool; N]; N],
    /// Jars on the floor; the first-pick spoon takes a place there too.
    pub broken: usize,
    pub spoon: bool,
    pub score: i32,
    /// What the last step of the tally gave.
    pub gained: i32,
}

impl Cook {
    pub fn can_queue(&self, row: usize, kind: usize) -> bool {
        row == FLOOR
            || (self.rows[row].n <= row
                && (self.rows[row].n == 0 || self.rows[row].kind == kind)
                && !self.shelf[row][column(row, kind)])
    }

    /// Points for the jar just put at (row, col): the line it joins each way, or 1 alone.
    fn joined(&self, row: usize, col: usize) -> i32 {
        let run = |dr: i32, dc: i32| {
            let (mut r, mut c, mut n) = (row as i32 + dr, col as i32 + dc, 0);
            while (0..N as i32).contains(&r) && (0..N as i32).contains(&c) && self.shelf[r as usize][c as usize] {
                n += 1;
                r += dr;
                c += dc;
            }
            n
        };
        let (across, down) = (run(0, 1) + run(0, -1), run(1, 0) + run(-1, 0));
        let line = |n: i32| if n > 0 { n + 1 } else { 0 };
        (line(across) + line(down)).max(1)
    }

    pub fn full_rows(&self) -> i32 {
        self.shelf.iter().filter(|r| r.iter().all(|&j| j)).count() as i32
    }
    pub fn bonus(&self) -> i32 {
        let columns = (0..N).filter(|&c| (0..N).all(|r| self.shelf[r][c])).count() as i32;
        let kinds = (0..KINDS).filter(|&k| (0..N).all(|r| self.shelf[r][column(r, k)])).count() as i32;
        self.full_rows() * ROW_BONUS + columns * COLUMN_BONUS + kinds * KIND_BONUS
    }
    pub fn penalty(&self) -> i32 {
        BREAKS[..self.broken.min(BREAKS.len())].iter().sum()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Take {
    pub source: usize,
    pub kind: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Title { ready: [bool; 2] },
    /// Choosing jars: `at` counts through [`Game::takes`].
    Choose { at: usize },
    /// Choosing the row for them.
    Queue { at: usize, row: usize },
    /// The tally: shelf 0 to 4, then breakages; ticks left on this step.
    Tally { step: usize, wait: u16 },
    Over { wait: u16, winner: Option<usize> },
}

pub struct Game {
    pub phase: Phase,
    pub round: u32,
    pub tick: u32,
    pub turn: usize,
    pub cooks: [Cook; 2],
    pub crates: [[u8; KINDS]; CRATES],
    pub counter: [u8; KINDS],
    /// Whether the spoon is still on the counter.
    pub spoon: bool,
    bag: [u8; KINDS],
    /// Jars out of play until the bag runs dry.
    used: [u8; KINDS],
    broken: [u8; KINDS],
    prev: [Buttons; 2],
    rng: u32,
}

/// Every take open now.
pub struct Takes {
    list: [Take; CRATES * 4 + KINDS],
    n: usize,
}

impl Takes {
    pub fn all(&self) -> &[Take] {
        &self.list[..self.n]
    }
}

impl Game {
    pub fn new(seed: u32) -> Self {
        Game {
            phase: Phase::Title { ready: [false; 2] },
            round: 0,
            tick: 0,
            turn: 0,
            cooks: [Cook::default(); 2],
            crates: [[0; KINDS]; CRATES],
            counter: [0; KINDS],
            spoon: false,
            bag: [PER_KIND; KINDS],
            used: [0; KINDS],
            broken: [0; KINDS],
            prev: [Buttons::default(); 2],
            rng: seed | 1,
        }
    }

    fn random(&mut self, n: u32) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) % n
    }

    pub fn start(&mut self) {
        *self = Game { rng: self.rng, tick: self.tick, prev: self.prev, ..Game::new(1) };
        self.turn = self.random(2) as usize;
        self.deal();
    }

    fn deal(&mut self) {
        self.round += 1;
        self.spoon = true;
        for c in 0..CRATES {
            for _ in 0..4 {
                if self.bag == [0; KINDS] {
                    self.bag = core::mem::take(&mut self.used);
                }
                let left: u32 = self.bag.iter().map(|&n| n as u32).sum();
                if left == 0 {
                    break; // everything is in the rows: a short market
                }
                let mut at = self.random(left);
                let kind = self.bag.iter().position(|&n| {
                    let here = at < n as u32;
                    at = at.wrapping_sub(if here { 0 } else { n as u32 });
                    here
                });
                let kind = kind.unwrap_or(0);
                self.bag[kind] -= 1;
                self.crates[c][kind] += 1;
            }
        }
        self.phase = Phase::Choose { at: 0 };
    }

    pub fn jars(&self, source: usize) -> &[u8; KINDS] {
        if source == COUNTER { &self.counter } else { &self.crates[source] }
    }

    pub fn takes(&self) -> Takes {
        let mut t = Takes { list: [Take { source: 0, kind: 0 }; CRATES * 4 + KINDS], n: 0 };
        for source in 0..=COUNTER {
            for kind in 0..KINDS {
                if self.jars(source)[kind] > 0 {
                    t.list[t.n] = Take { source, kind };
                    t.n += 1;
                }
            }
        }
        t
    }

    /// The whole of a turn. The caller has checked that the row will have them.
    pub fn play(&mut self, take: Take, row: usize) {
        let Take { source, kind } = take;
        let cook = &mut self.cooks[self.turn];
        let mut n;
        if source == COUNTER {
            n = core::mem::take(&mut self.counter[kind]) as usize;
            if core::mem::take(&mut self.spoon) {
                cook.spoon = true;
                cook.broken += 1;
            }
        } else {
            let jars = core::mem::take(&mut self.crates[source]);
            n = jars[kind] as usize;
            for k in (0..KINDS).filter(|&k| k != kind) {
                self.counter[k] += jars[k];
            }
        }
        if row != FLOOR {
            let r = &mut cook.rows[row];
            let fit = n.min(row + 1 - r.n);
            *r = Row { kind, n: r.n + fit };
            n -= fit;
        }
        cook.broken += n;
        self.broken[kind] += n as u8;
        self.phase = if self.takes().n == 0 {
            Phase::Tally { step: 0, wait: BEAT }
        } else {
            self.turn = 1 - self.turn;
            Phase::Choose { at: 0 }
        };
    }

    /// Do step `step` of the tally for both cooks.
    fn tally(&mut self, step: usize) {
        for cook in &mut self.cooks {
            cook.gained = 0;
            if step < N {
                let Row { kind, n } = cook.rows[step];
                if n == step + 1 {
                    cook.rows[step].n = 0;
                    cook.shelf[step][column(step, kind)] = true;
                    self.used[kind] += step as u8; // the shelved one stays out
                    cook.gained = cook.joined(step, column(step, kind));
                }
            } else {
                cook.gained = -cook.penalty().min(cook.score);
                cook.broken = 0;
            }
            cook.score += cook.gained;
        }
        if step == N {
            for k in 0..KINDS {
                self.used[k] += core::mem::take(&mut self.broken[k]);
            }
        }
    }

    fn end_round(&mut self) {
        if let Some(i) = self.cooks.iter().position(|c| c.spoon) {
            self.turn = i;
        }
        for c in &mut self.cooks {
            c.spoon = false;
            c.gained = 0;
        }
        if self.cooks.iter().any(|c| c.full_rows() > 0) {
            for c in &mut self.cooks {
                c.gained = c.bonus();
                c.score += c.gained;
            }
            let [a, b] = self.cooks.map(|c| (c.score, c.full_rows()));
            self.phase = Phase::Over { wait: 60, winner: (a != b).then_some((b > a) as usize) };
        } else {
            self.deal();
        }
    }

    /// The next row up or down that will have these jars; the floor always will.
    fn next_row(&self, kind: usize, from: usize, step: i32) -> usize {
        let rows = N as i32 + 1;
        (1..=rows)
            .map(|i| (from as i32 + step * i).rem_euclid(rows) as usize)
            .find(|&r| self.cooks[self.turn].can_queue(r, kind))
            .unwrap_or(FLOOR)
    }

    /// One 60th of a second.
    pub fn step(&mut self, now: [Buttons; 2]) {
        self.tick = self.tick.wrapping_add(1);
        self.random(2); // when the players press decides the deal
        let prev = core::mem::replace(&mut self.prev, now);
        let a = [0, 1].map(|i| now[i].a && !prev[i].a);
        let me = self.turn;
        let tapped = now[me].dirs & !prev[me].dirs;
        let axis = |plus: u8, minus: u8| (tapped >> plus & 1) as i32 - (tapped >> minus & 1) as i32;
        let (across, down) = (axis(1, 3), axis(2, 0));

        match &mut self.phase {
            Phase::Title { ready } => {
                for i in 0..2 {
                    ready[i] |= a[i];
                }
                if *ready == [true; 2] {
                    self.start();
                }
            }
            &mut Phase::Choose { mut at } => {
                let takes = self.takes();
                let list = takes.all();
                // The market lies one way for both, so seat 2's right is seat 1's left.
                let across = if me == 1 { -across } else { across };
                at = (at as i32 + across).rem_euclid(list.len() as i32) as usize;
                if down != 0 {
                    // Between the crates and the counter.
                    let on_counter = list[at].source == COUNTER;
                    at = list.iter().position(|t| (t.source == COUNTER) != on_counter).unwrap_or(at);
                }
                self.phase = if a[me] {
                    Phase::Queue { at, row: self.next_row(list[at].kind, FLOOR, 1) }
                } else {
                    Phase::Choose { at }
                };
            }
            &mut Phase::Queue { at, mut row } => {
                let take = self.takes().all()[at];
                if down != 0 {
                    row = self.next_row(take.kind, row, down);
                }
                if a[me] {
                    self.play(take, row);
                } else if now[me].b && !prev[me].b {
                    self.phase = Phase::Choose { at };
                } else {
                    self.phase = Phase::Queue { at, row };
                }
            }
            &mut Phase::Tally { step, wait } => {
                if wait == BEAT {
                    self.tally(step);
                }
                self.phase = Phase::Tally { step, wait: wait - 1 };
                if wait == 1 {
                    if step == N {
                        self.end_round();
                    } else {
                        self.phase = Phase::Tally { step: step + 1, wait: BEAT };
                    }
                }
            }
            Phase::Over { wait, .. } => {
                *wait = wait.saturating_sub(1);
                if *wait == 0 && (a[0] || a[1]) {
                    self.phase = Phase::Title { ready: [false; 2] };
                }
            }
        }
    }

    /// A sensible move: fill rows exactly, near other jars, and break little.
    pub fn best(&self) -> (Take, usize) {
        let cook = &self.cooks[self.turn];
        let mut best = (i32::MIN, Take { source: 0, kind: 0 }, FLOOR);
        for &t in self.takes().all() {
            let n = self.jars(t.source)[t.kind] as i32;
            for row in (0..=FLOOR).filter(|&r| cook.can_queue(r, t.kind)) {
                let mut value = if t.source == COUNTER && self.spoon { -2 } else { 0 };
                if row == FLOOR {
                    value -= n * 8;
                } else {
                    let space = (row + 1 - cook.rows[row].n) as i32;
                    let col = column(row, t.kind);
                    value += if n >= space { 10 + cook.joined(row, col) * 3 - (n - space) * 6 } else { n * 3 - space };
                }
                if value > best.0 {
                    best = (value, t, row);
                }
            }
        }
        (best.1, best.2)
    }

    /// A computer player, for the demo and the tests: buttons as `seat` (0 or 1) would press them.
    pub fn autopilot(&self, seat: usize) -> Buttons {
        let mut b = Buttons::default();
        if self.tick % 12 >= 2 {
            return b; // a press, then a pause
        }
        match self.phase {
            Phase::Title { .. } | Phase::Over { .. } => b.a = true,
            Phase::Tally { .. } => {}
            _ if seat != self.turn => {}
            Phase::Choose { at } => {
                if self.takes().all()[at] == self.best().0 { b.a = true } else { b.dirs = 2 }
            }
            Phase::Queue { row, .. } => {
                if row == self.best().1 { b.a = true } else { b.dirs = 4 }
            }
        }
        b
    }

    /// Jars everywhere, shelves included: always 100 of them.
    pub fn census(&self) -> [u32; KINDS] {
        core::array::from_fn(|k| {
            let mut n = (self.bag[k] + self.used[k] + self.broken[k] + self.counter[k]) as u32;
            n += self.crates.iter().map(|c| c[k] as u32).sum::<u32>();
            for c in &self.cooks {
                n += c.rows.iter().filter(|r| r.kind == k).map(|r| r.n as u32).sum::<u32>();
                n += (0..N).filter(|&r| c.shelf[r][column(r, k)]).count() as u32;
            }
            n
        })
    }
}
