//! The burrow: a new one every level, the same from both seats (turned half round it is itself)
//! and with no dead ends, so nobody can be cornered by one mole.

use crate::{Rng, DIRS};

pub const COLS: usize = 19;
pub const ROWS: usize = 27;
/// Junction cells sit on the odd tiles.
const CX: usize = COLS / 2;
const CY: usize = ROWS / 2;

const WALL: u8 = 0;
const DARK: u8 = 1;
/// Lit by seat 1; seat 2's is one more.
const LIT: u8 = 2;

/// Steps from each tile to the nearest source, `u16::MAX` where there is no way.
pub type Field = [[u16; COLS]; ROWS];

pub struct Maze {
    t: [[u8; COLS]; ROWS],
    pub floor: u16,
    pub lit: u16,
}

impl Maze {
    pub fn new(rng: &mut Rng) -> Self {
        let mut m = Maze { t: [[WALL; COLS]; ROWS], floor: 0, lit: 0 };
        for cy in 0..CY {
            for cx in 0..CX {
                m.t[cy * 2 + 1][cx * 2 + 1] = DARK;
            }
        }
        // Join cells in random order wherever that connects two separate parts, each time with
        // the opposite wall too.
        let mut walls = [(0u8, 0u8); (CX - 1) * CY + CX * (CY - 1)];
        let mut n = 0;
        for y in 1..ROWS - 1 {
            for x in 1..COLS - 1 {
                if (x + y) % 2 == 1 {
                    walls[n] = (x as u8, y as u8);
                    n += 1;
                }
            }
        }
        for i in (1..n).rev() {
            walls.swap(i, rng.below(i + 1));
        }
        let mut group: [u8; CX * CY] = core::array::from_fn(|i| i as u8);
        for (x, y) in walls {
            let (x, y) = (x as usize, y as usize);
            let (a, b) = sides(x, y);
            if group[a] != group[b] {
                m.carve(x, y);
                merge(&mut group, a, b);
                let (a, b) = sides(COLS - 1 - x, ROWS - 1 - y);
                merge(&mut group, a, b);
            }
        }
        for cy in 0..CY {
            for cx in 0..CX {
                let (x, y) = (cx as i32 * 2 + 1, cy as i32 * 2 + 1);
                while DIRS.iter().filter(|d| m.open(x + d.0, y + d.1)).count() < 2 {
                    let (dx, dy) = DIRS[rng.below(4)];
                    let (wx, wy) = (x + dx, y + dy);
                    if wx > 0 && wy > 0 && wx < COLS as i32 - 1 && wy < ROWS as i32 - 1 {
                        m.carve(wx as usize, wy as usize);
                    }
                }
            }
        }
        m.floor = m.t.iter().flatten().filter(|&&t| t != WALL).count() as u16;
        m
    }

    fn carve(&mut self, x: usize, y: usize) {
        self.t[y][x] = DARK;
        self.t[ROWS - 1 - y][COLS - 1 - x] = DARK;
    }

    fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= COLS as i32 || y >= ROWS as i32 { WALL } else { self.t[y as usize][x as usize] }
    }
    pub fn open(&self, x: i32, y: i32) -> bool {
        self.get(x, y) != WALL
    }
    pub fn is_dark(&self, x: i32, y: i32) -> bool {
        self.get(x, y) == DARK
    }
    pub fn is_lit(&self, x: i32, y: i32) -> bool {
        self.lit_by(x, y).is_some()
    }
    pub fn lit_by(&self, x: i32, y: i32) -> Option<usize> {
        self.get(x, y).checked_sub(LIT).map(usize::from)
    }

    /// True if the tile was dark.
    pub(crate) fn light(&mut self, x: i32, y: i32, seat: usize) -> bool {
        let was = self.is_dark(x, y);
        if was {
            self.t[y as usize][x as usize] = LIT + seat as u8;
            self.lit += 1;
        }
        was
    }
    pub(crate) fn douse(&mut self, x: i32, y: i32) {
        if self.is_lit(x, y) {
            self.t[y as usize][x as usize] = DARK;
            self.lit -= 1;
        }
    }

    pub fn field(&self, source: impl Fn(i32, i32) -> bool, blocked: impl Fn(i32, i32) -> bool) -> Field {
        let mut f = [[u16::MAX; COLS]; ROWS];
        let mut queue = [(0i8, 0i8); COLS * ROWS];
        let (mut head, mut tail) = (0, 0);
        for y in 0..ROWS as i32 {
            for x in 0..COLS as i32 {
                if self.open(x, y) && source(x, y) && !blocked(x, y) {
                    f[y as usize][x as usize] = 0;
                    queue[tail] = (x as i8, y as i8);
                    tail += 1;
                }
            }
        }
        while head < tail {
            let (x, y) = (queue[head].0 as i32, queue[head].1 as i32);
            head += 1;
            let next = f[y as usize][x as usize] + 1;
            for (dx, dy) in DIRS {
                let (nx, ny) = (x + dx, y + dy);
                if self.open(nx, ny) && f[ny as usize][nx as usize] == u16::MAX && !blocked(nx, ny) {
                    f[ny as usize][nx as usize] = next;
                    queue[tail] = (nx as i8, ny as i8);
                    tail += 1;
                }
            }
        }
        f
    }
}

/// The two cells a wall tile stands between.
fn sides(x: usize, y: usize) -> (usize, usize) {
    let cell = |x: usize, y: usize| y / 2 * CX + x / 2;
    if x % 2 == 0 { (cell(x - 1, y), cell(x + 1, y)) } else { (cell(x, y - 1), cell(x, y + 1)) }
}

fn merge(group: &mut [u8], a: usize, b: usize) {
    let (from, to) = (group[a], group[b]);
    for g in group.iter_mut().filter(|g| **g == from) {
        *g = to;
    }
}
