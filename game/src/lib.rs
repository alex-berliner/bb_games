//! Glow Burrow: two fireflies light a dark burrow together while blind moles hunt them by sound.
//!
//! Rules: flying over a tunnel tile lights it; light [`GOAL_PCT`] of them to clear the level.
//! Moles hear fireflies that move, so holding still hides you. A caught firefly is an ember
//! until its partner touches it; both down costs one of the shared hearts. Lighting tiles earns
//! flares, which stun nearby moles; two flares within a second send every mole home.
#![no_std]

pub mod draw;
pub mod maze;

use maze::{Field, Maze, COLS, ROWS};

pub const GOAL_PCT: u32 = 95;
pub const TICKS_PER_S: u32 = 60;
/// Progress units in one tile.
const STEP: i32 = 256;
const PLAYER_SPEED: i32 = 24;
const MAX_HUNTERS: usize = 5;
const MAX_CHARGES: u8 = 3;
const TILES_PER_CHARGE: u16 = 30;
/// Ticks without moving after which the moles no longer hear a firefly.
const QUIET: u16 = 45;
const FLARE_RADIUS: i32 = 56;
const DUET_WINDOW: u16 = 60;
pub const FLARE_FX: u16 = 20;

/// Up, right, down, left as seat 1 sees the screen.
pub const DIRS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// One seat's buttons this tick, as that seat sees them; `dirs` bit n is `DIRS[n]`.
#[derive(Clone, Copy, Default)]
pub struct Buttons {
    pub dirs: u8,
    pub flare: bool,
    pub pause: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Title { ready: [bool; 2] },
    Play,
    Paused,
    /// Both fireflies went down; ticks left.
    Lost(u16),
    /// Level finished; ticks left.
    Clear(u16),
    Over(u16),
}

/// A body on the tile grid, `prog`/256 of the way from (x, y) to its neighbour in `dir`.
#[derive(Clone, Copy)]
pub struct Mover {
    pub x: i32,
    pub y: i32,
    pub dir: usize,
    pub prog: i32,
}

impl Mover {
    fn at(x: i32, y: i32, dir: usize) -> Self {
        Self { x, y, dir, prog: 0 }
    }
    /// Its middle, in pixels from the maze's corner.
    pub fn px(&self) -> (i32, i32) {
        let (dx, dy) = DIRS[self.dir];
        let off = self.prog * 16 / STEP;
        (self.x * 16 + 8 + dx * off, self.y * 16 + 8 + dy * off)
    }
    fn next(&self) -> (i32, i32) {
        (self.x + DIRS[self.dir].0, self.y + DIRS[self.dir].1)
    }
    /// The tile it is on or about to reach.
    fn heading(&self) -> (i32, i32) {
        if self.prog > 0 { self.next() } else { (self.x, self.y) }
    }
    fn dist2(&self, o: &Mover) -> i32 {
        let ((ax, ay), (bx, by)) = (self.px(), o.px());
        (ax - bx) * (ax - bx) + (ay - by) * (ay - by)
    }
    /// Move on; true when it reached a tile's middle (`prog` then holds what is left over).
    fn advance(&mut self, speed: i32) -> bool {
        self.prog += speed;
        if self.prog < STEP {
            return false;
        }
        (self.x, self.y) = self.next();
        self.prog -= STEP;
        true
    }
}

#[derive(Clone, Copy)]
pub struct Player {
    pub m: Mover,
    pub down: bool,
    /// Ticks it cannot be caught.
    pub safe: u16,
    pub charges: u8,
    /// Ticks since it last moved.
    pub still: u16,
    /// Ticks since its last flare.
    pub flare_age: u16,
    pub flare_at: (i32, i32),
    earned: u16,
    pad: Pad,
}

impl Player {
    pub fn hidden(&self) -> bool {
        self.still >= QUIET
    }
}

/// Turns held directions into what the player means: the newest first, and a tap is kept for a
/// moment so a corner can be pressed early.
#[derive(Clone, Copy, Default)]
struct Pad {
    prev: Buttons,
    newest: usize,
    fresh: u8,
}

impl Pad {
    fn wants(&mut self, b: Buttons) -> [Option<usize>; 2] {
        let pressed = b.dirs & !self.prev.dirs;
        self.fresh = self.fresh.saturating_sub(1);
        if pressed != 0 {
            self.newest = pressed.trailing_zeros() as usize;
            self.fresh = 12;
        }
        let first = (self.fresh > 0 || b.dirs >> self.newest & 1 == 1).then_some(self.newest);
        let rest = b.dirs & !(1 << self.newest);
        [first, (rest != 0).then(|| rest.trailing_zeros() as usize)]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Follows the nearest firefly it can hear.
    Tracker,
    /// Digs about at random.
    Roamer,
    /// Goes for lit tiles and puts them out.
    Douser,
}

#[derive(Clone, Copy)]
pub struct Hunter {
    pub m: Mover,
    pub kind: Kind,
    pub stun: u16,
    /// Ticks until it leaves the den.
    pub wait: u16,
}

pub struct Game {
    pub phase: Phase,
    pub level: u32,
    pub hearts: u8,
    pub maze: Maze,
    pub players: [Player; 2],
    hunters: [Hunter; MAX_HUNTERS],
    n_hunters: usize,
    pub tick: u32,
    /// Ticks since the last double flare.
    pub duet_age: u16,
    rng: Rng,
}

pub struct Rng(u32);

impl Rng {
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 8) as usize) % n
    }
}

const DEN: (i32, i32) = (COLS as i32 / 2, ROWS as i32 / 2);

impl Game {
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng(seed | 1);
        let maze = Maze::new(&mut rng);
        let p = Player {
            m: Mover::at(0, 0, 0),
            down: false,
            safe: 0,
            charges: 1,
            still: 0,
            flare_age: u16::MAX,
            flare_at: (0, 0),
            earned: 0,
            pad: Pad::default(),
        };
        let h = Hunter { m: Mover::at(DEN.0, DEN.1, 0), kind: Kind::Tracker, stun: 0, wait: 0 };
        let mut g = Game {
            phase: Phase::Title { ready: [false; 2] },
            level: 1,
            hearts: 3,
            maze,
            players: [p; 2],
            hunters: [h; MAX_HUNTERS],
            n_hunters: 0,
            tick: 0,
            duet_age: u16::MAX,
            rng,
        };
        g.place();
        g
    }

    pub fn hunters(&self) -> &[Hunter] {
        &self.hunters[..self.n_hunters]
    }

    /// Lit tiles as a percentage of the goal.
    pub fn progress(&self) -> u32 {
        (self.maze.lit as u32 * 10_000 / (self.maze.floor as u32 * GOAL_PCT)).min(100)
    }

    /// Everyone to their starting places; the light stays.
    fn place(&mut self) {
        let bottom = Mover::at(DEN.0, ROWS as i32 - 2, 0);
        let top = Mover::at(DEN.0, 1, 2);
        for (i, (p, m)) in self.players.iter_mut().zip([bottom, top]).enumerate() {
            *p = Player { m, down: false, safe: 90, still: 0, flare_age: u16::MAX, ..*p };
            self.maze.light(m.x, m.y, i);
        }
        use Kind::*;
        const ORDER: [Kind; MAX_HUNTERS] = [Tracker, Roamer, Douser, Tracker, Roamer];
        self.n_hunters = (1 + self.level as usize).min(MAX_HUNTERS);
        for (i, h) in self.hunters.iter_mut().enumerate() {
            *h = Hunter { m: Mover::at(DEN.0, DEN.1, 0), kind: ORDER[i], stun: 0, wait: 60 + 120 * i as u16 };
        }
        self.duet_age = u16::MAX;
    }

    fn start_level(&mut self) {
        self.maze = Maze::new(&mut self.rng);
        for p in &mut self.players {
            p.charges = p.charges.max(1);
            p.earned = 0;
        }
        self.place();
        self.phase = Phase::Play;
    }

    fn start_run(&mut self) {
        self.level = 1;
        self.hearts = 3;
        for p in &mut self.players {
            p.charges = 1;
        }
        self.start_level();
    }

    /// One 60th of a second. `raw[1]` is as seat 2 sees it, so it is turned round here.
    pub fn step(&mut self, mut raw: [Buttons; 2]) {
        self.tick = self.tick.wrapping_add(1);
        self.rng.next(); // the moment the players press decides the maze
        raw[1].dirs = (raw[1].dirs << 2 | raw[1].dirs >> 2) & 0xF;

        let mut wants = [[None; 2]; 2];
        let mut flare = [false; 2];
        let mut pause = false;
        for i in 0..2 {
            let pad = &mut self.players[i].pad;
            wants[i] = pad.wants(raw[i]);
            flare[i] = raw[i].flare && !pad.prev.flare;
            pause |= raw[i].pause && !pad.prev.pause;
            pad.prev = raw[i];
        }

        match &mut self.phase {
            Phase::Title { ready } => {
                for i in 0..2 {
                    ready[i] |= flare[i];
                }
                if *ready == [true; 2] {
                    self.start_run();
                }
            }
            Phase::Paused => {
                if pause {
                    self.phase = Phase::Play;
                }
            }
            Phase::Lost(t) => {
                *t -= 1;
                if *t == 0 {
                    self.place();
                    self.phase = Phase::Play;
                }
            }
            Phase::Clear(t) => {
                *t -= 1;
                if *t == 0 {
                    self.level += 1;
                    self.start_level();
                }
            }
            Phase::Over(t) => {
                *t = t.saturating_sub(1);
                if *t == 0 && (flare[0] || flare[1]) {
                    self.phase = Phase::Title { ready: [false; 2] };
                }
            }
            Phase::Play if pause => self.phase = Phase::Paused,
            Phase::Play => self.play(wants, flare),
        }
    }

    fn play(&mut self, wants: [[Option<usize>; 2]; 2], flare: [bool; 2]) {
        self.duet_age = self.duet_age.saturating_add(1);
        for i in 0..2 {
            let p = &mut self.players[i];
            p.flare_age = p.flare_age.saturating_add(1);
            p.safe = p.safe.saturating_sub(1);
            if p.down {
                continue;
            }
            self.move_player(i, wants[i]);
            if flare[i] && self.players[i].charges > 0 {
                self.flare(i);
            }
        }
        for i in 0..self.n_hunters {
            self.move_hunter(i);
        }
        self.contacts();
        if self.progress() >= 100 && self.phase == Phase::Play {
            self.phase = Phase::Clear(150);
        }
    }

    fn move_player(&mut self, i: usize, wants: [Option<usize>; 2]) {
        let maze = &mut self.maze;
        let p = &mut self.players[i];
        let turn = |m: &mut Mover, maze: &Maze| {
            let dir = wants.into_iter().flatten().find(|&d| maze.open(m.x + DIRS[d].0, m.y + DIRS[d].1));
            if let Some(d) = dir {
                m.dir = d;
            }
            dir.is_some()
        };
        if p.m.prog == 0 {
            if !turn(&mut p.m, maze) {
                p.still = p.still.saturating_add(1);
                return;
            }
        } else if wants[0] == Some((p.m.dir + 2) % 4) {
            (p.m.x, p.m.y) = p.m.next();
            p.m.dir = (p.m.dir + 2) % 4;
            p.m.prog = STEP - p.m.prog;
        }
        p.still = 0;
        if p.m.advance(PLAYER_SPEED) {
            if maze.light(p.m.x, p.m.y, i) {
                p.earned += 1;
                if p.earned >= TILES_PER_CHARGE {
                    p.earned = 0;
                    p.charges = (p.charges + 1).min(MAX_CHARGES);
                }
            }
            if !turn(&mut p.m, maze) {
                p.m.prog = 0;
            }
        }
    }

    fn flare(&mut self, i: usize) {
        let duet = self.players[1 - i].flare_age <= DUET_WINDOW && !self.players[1 - i].down;
        let p = &mut self.players[i];
        p.charges -= 1;
        p.flare_age = 0;
        p.flare_at = p.m.px();
        let m = p.m;
        if duet {
            self.duet_age = 0;
            for h in &mut self.hunters {
                h.m = Mover::at(DEN.0, DEN.1, 0);
                h.stun = 300;
            }
        } else {
            for h in &mut self.hunters {
                if h.m.dist2(&m) <= FLARE_RADIUS * FLARE_RADIUS {
                    h.stun = 180;
                }
            }
        }
    }

    fn move_hunter(&mut self, i: usize) {
        let mut h = self.hunters[i];
        if h.wait > 0 || h.stun > 0 {
            if h.wait > 0 { h.wait -= 1 } else { h.stun -= 1 }
            self.hunters[i] = h;
            return;
        }
        let quick = (self.level as i32).min(7);
        let speed = if h.kind == Kind::Douser { 10 + quick / 2 } else { 13 + quick };
        let arrived = h.m.prog > 0 && h.m.advance(speed);
        if arrived && h.kind == Kind::Douser {
            self.maze.douse(h.m.x, h.m.y);
        }
        if arrived || h.m.prog == 0 {
            h.m.dir = self.hunter_turn(&h);
            h.m.prog = h.m.prog.max(1);
        }
        self.hunters[i] = h;
    }

    fn hunter_turn(&mut self, h: &Hunter) -> usize {
        let (x, y) = (h.m.x, h.m.y);
        let players = self.players;
        let field = match h.kind {
            Kind::Tracker if self.rng.below(6) > 0 => Some(self.maze.field(
                |tx, ty| players.iter().any(|p| !p.down && !p.hidden() && p.m.heading() == (tx, ty)),
                |_, _| false,
            )),
            Kind::Douser => {
                let maze = &self.maze;
                Some(maze.field(|tx, ty| (tx, ty) != (x, y) && maze.is_lit(tx, ty), |_, _| false))
            }
            _ => None,
        };
        if let Some(d) = field.and_then(|f| downhill(&f, x, y)) {
            return d;
        }
        // Wander: any open way but back.
        let from = self.rng.below(4);
        let back = (h.m.dir + 2) % 4;
        (0..4)
            .map(|k| (from + k) % 4)
            .find(|&d| d != back && self.maze.open(x + DIRS[d].0, y + DIRS[d].1))
            .unwrap_or(back)
    }

    fn contacts(&mut self) {
        for i in 0..2 {
            let p = &self.players[i];
            let caught = !p.down
                && p.safe == 0
                && self.hunters().iter().any(|h| h.stun == 0 && h.wait == 0 && h.m.dist2(&p.m) < 100);
            if caught {
                self.players[i].down = true;
            }
        }
        let [a, b] = self.players;
        if a.down && b.down {
            self.hearts -= 1;
            self.phase = if self.hearts == 0 { Phase::Over(60) } else { Phase::Lost(100) };
        } else if (a.down || b.down) && a.m.dist2(&b.m) < 144 {
            let p = &mut self.players[b.down as usize];
            p.down = false;
            p.still = 0;
            p.safe = 120;
        }
    }

    /// A computer player, for the demo and the tests: buttons as `seat` (0 or 1) would press them.
    pub fn autopilot(&self, seat: usize) -> Buttons {
        let mut b = Buttons::default();
        match self.phase {
            Phase::Play => {}
            Phase::Paused => return b,
            _ => {
                b.flare = self.tick % 32 < 4;
                return b;
            }
        }
        let (me, mate) = (&self.players[seat], &self.players[1 - seat]);
        let (x, y) = me.m.heading();
        let awake = |h: &&Hunter| h.stun == 0 && h.wait == 0;
        let near = |tx: i32, ty: i32| {
            self.hunters().iter().filter(awake).any(|h| {
                let (hx, hy) = h.m.heading();
                (hx - tx).abs() + (hy - ty).abs() <= 2
            })
        };
        b.flare = self.hunters().iter().filter(awake).any(|h| h.m.dist2(&me.m) < 40 * 40) && self.tick % 2 == 0;
        let goal = |tx: i32, ty: i32| {
            if mate.down { mate.m.heading() == (tx, ty) } else { self.maze.is_dark(tx, ty) }
        };
        let dir = downhill(&self.maze.field(goal, near), x, y)
            .or_else(|| (0..4).find(|&d| {
                let (nx, ny) = (x + DIRS[d].0, y + DIRS[d].1);
                self.maze.open(nx, ny) && !near(nx, ny)
            }));
        if let Some(d) = dir {
            b.dirs = 1 << if seat == 1 { (d + 2) % 4 } else { d };
        }
        b
    }
}

/// The open neighbour nearest the field's sources.
fn downhill(f: &Field, x: i32, y: i32) -> Option<usize> {
    (0..4)
        .map(|d| (f[(y + DIRS[d].1) as usize][(x + DIRS[d].0) as usize], d))
        .filter(|&(v, _)| v != u16::MAX)
        .min()
        .map(|(_, d)| d)
}
