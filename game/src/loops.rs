//! Finds what tape surrounds: draw it on a coarse grid, flood in from outside, and whatever
//! stays dry is inside a loop, whoever's tape it took.

use crate::{Ship, FIELD_H, FIELD_W, LOOP_FX, V};

pub const CELL: i32 = 4;
/// The field's cells plus a border all round for the flood to run along.
const GW: usize = (FIELD_W / CELL) as usize + 2;
const GH: usize = (FIELD_H / CELL) as usize + 2;
/// Fewer cells than this is a kink in the tape, not a loop.
const MIN_CELLS: usize = 20;

const DRY: u8 = 0;
const TAPE: u8 = 1;
const WET: u8 = 2;

pub struct Loops {
    grid: [[u8; GW]; GH],
    queue: [(u8, u8); GW * GH],
    /// The last loop closed, for drawing: its cells, whose it was, its catch and its age.
    last: [[bool; GW]; GH],
    pub seats: u8,
    pub caught: u32,
    pub age: u16,
}

fn cell(p: V) -> (i32, i32) {
    let (x, y) = p.to_px();
    ((x / CELL + 1).clamp(1, GW as i32 - 2), (y / CELL + 1).clamp(1, GH as i32 - 2))
}

impl Loops {
    pub(crate) fn new() -> Self {
        Self { grid: [[DRY; GW]; GH], queue: [(0, 0); GW * GH], last: [[false; GW]; GH], seats: 0, caught: 0, age: u16::MAX }
    }

    /// Whether the tape of `seats` (bit 0 and 1) closes a loop; [`Loops::inside`] then answers for it.
    pub(crate) fn find(&mut self, ships: &[Ship; 2], seats: u8) -> bool {
        let need = if seats == 0b11 { 1 } else { 3 };
        let used = |i: usize| seats >> i & 1 == 1;
        if (0..2).any(|i| used(i) && ships[i].pins().len() < need) {
            return false;
        }
        self.grid = [[DRY; GW]; GH];
        for s in (0..2).filter(|&i| used(i)).map(|i| &ships[i]) {
            for (a, b) in s.tape() {
                self.line(cell(a), cell(b));
            }
        }
        self.grid[0][0] = WET;
        self.queue[0] = (0, 0);
        let (mut head, mut tail) = (0, 1);
        while head < tail {
            let (x, y) = (self.queue[head].0 as usize, self.queue[head].1 as usize);
            head += 1;
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx < GW && ny < GH && self.grid[ny][nx] == DRY {
                    self.grid[ny][nx] = WET;
                    self.queue[tail] = (nx as u8, ny as u8);
                    tail += 1;
                }
            }
        }
        self.grid.iter().flatten().filter(|&&c| c == DRY).count() >= MIN_CELLS
    }

    fn line(&mut self, (mut x, mut y): (i32, i32), (x1, y1): (i32, i32)) {
        let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
        let (sx, sy) = ((x1 - x).signum(), (y1 - y).signum());
        let mut err = dx + dy;
        loop {
            self.grid[y as usize][x as usize] = TAPE;
            if (x, y) == (x1, y1) {
                return;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    pub(crate) fn inside(&self, p: V) -> bool {
        let (x, y) = cell(p);
        self.grid[y as usize][x as usize] == DRY
    }

    pub(crate) fn keep(&mut self, seats: u8, caught: u32) {
        for (to, from) in self.last.iter_mut().flatten().zip(self.grid.iter().flatten()) {
            *to = *from == DRY;
        }
        (self.seats, self.caught, self.age) = (seats, caught, 0);
    }

    /// The corners, in field pixels, of the last loop's cells while it is still showing.
    pub fn showing(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        let rows = if self.age < LOOP_FX { &self.last[..] } else { &[] };
        rows.iter().enumerate().flat_map(|(y, row)| {
            row.iter().enumerate().filter(|(_, &on)| on).map(move |(x, _)| ((x as i32 - 1) * CELL, (y as i32 - 1) * CELL))
        })
    }
}
