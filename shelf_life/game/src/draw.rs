//! Draws a [`Game`] into a 320x480 frame of palette indices. Each cook's pantry faces its own
//! seat; the market between them is made of round lids that look the same from both sides.

use core::fmt::Write;

use crate::{kind_at, Cook, Game, Phase, Take, BREAKS, COUNTER, CRATES, FLOOR, KINDS, N};
use font8x8::legacy::BASIC_LEGACY;

pub const W: usize = 320;
pub const H: usize = 480;

const fn rgb(r: u16, g: u16, b: u16) -> u16 {
    (r >> 3) << 11 | (g >> 2) << 5 | b >> 3
}

const WALL: u8 = 0;
const WALL2: u8 = 1;
const WOOD: u8 = 2;
const WOOD_HI: u8 = 3;
const HOLE: u8 = 4;
const CLOTH: u8 = 5;
const CLOTH2: u8 = 6;
const CLOTH3: u8 = 7;
const INK: u8 = 8;
const CREAM: u8 = 9;
const GLOW: u8 = 10;
const BAD: u8 = 11;
const SPOON: u8 = 12;
/// Each kind's lid, its light mark, and its ghost on an empty shelf.
const LID: u8 = 13;

pub static PALETTE: [u16; 28] = [
    rgb(44, 62, 66),
    rgb(50, 70, 74),
    rgb(122, 80, 48),
    rgb(166, 114, 70),
    rgb(74, 48, 32),
    rgb(236, 226, 204),
    rgb(216, 178, 156),
    rgb(196, 128, 112),
    rgb(26, 22, 24),
    rgb(248, 238, 216),
    rgb(255, 216, 88),
    rgb(232, 88, 72),
    rgb(196, 204, 210),
    rgb(122, 62, 142), // plum
    rgb(222, 184, 236),
    rgb(92, 56, 72),
    rgb(232, 132, 40), // apricot
    rgb(255, 220, 160),
    rgb(120, 70, 34),
    rgb(84, 140, 58), // pickle
    rgb(204, 232, 160),
    rgb(74, 76, 38),
    rgb(222, 84, 124), // rhubarb
    rgb(255, 204, 214),
    rgb(116, 56, 52),
    rgb(44, 140, 158), // sea salt
    rgb(190, 236, 240),
    rgb(64, 74, 68),
];

const CELL: i32 = 28;
const ROWS_X: i32 = 6;
const SHELF_X: i32 = 174;
const TOP: i32 = 296;

struct Line {
    buf: [u8; 32],
    n: usize,
}

impl Write for Line {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for b in s.bytes().take(self.buf.len() - self.n) {
            self.buf[self.n] = b;
            self.n += 1;
        }
        Ok(())
    }
}

macro_rules! line {
    ($($t:tt)*) => {{
        let mut l = Line { buf: [0; 32], n: 0 };
        let _ = write!(l, $($t)*);
        l
    }};
}

impl Line {
    fn get(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.n]).unwrap_or("")
    }
}

struct Canvas<'a> {
    px: &'a mut [u8],
    /// Turn everything half round, for seat 2.
    turned: bool,
}

impl Canvas<'_> {
    fn dot(&mut self, x: i32, y: i32, c: u8) {
        let (x, y) = if self.turned { (W as i32 - 1 - x, H as i32 - 1 - y) } else { (x, y) };
        if x >= 0 && y >= 0 && x < W as i32 && y < H as i32 {
            self.px[y as usize * W + x as usize] = c;
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.dot(xx, yy, c);
            }
        }
    }
    fn text(&mut self, x: i32, y: i32, scale: i32, c: u8, s: &str) {
        for (i, ch) in s.bytes().enumerate() {
            for (row, bits) in BASIC_LEGACY[(ch & 127) as usize].iter().enumerate() {
                for col in (0..8).filter(|b| bits >> b & 1 == 1) {
                    self.rect(x + (i as i32 * 8 + col) * scale, y + row as i32 * scale, scale, scale, c);
                }
            }
        }
    }
    fn centred(&mut self, y: i32, scale: i32, c: u8, s: &str) {
        self.text((W as i32 - s.len() as i32 * 8 * scale) / 2, y, scale, c, s);
    }
    fn ring(&mut self, cx: i32, cy: i32, r: i32, thick: i32, c: u8) {
        for dy in -r..=r {
            for dx in -r..=r {
                let d = dx * dx + dy * dy;
                if d <= r * r + r / 2 && (thick >= r || d > (r - thick) * (r - thick) + (r - thick) / 2) {
                    self.dot(cx + dx, cy + dy, c);
                }
            }
        }
    }
    /// A jar from above. Every mark is the same upside down, and tells the kinds apart without colour.
    fn lid(&mut self, cx: i32, cy: i32, kind: usize) {
        let ink = LID + kind as u8 * 3;
        self.ring(cx, cy, 12, 12, INK);
        self.ring(cx, cy, 11, 11, ink);
        self.mark(cx, cy, kind, ink + 1);
    }
    fn mark(&mut self, cx: i32, cy: i32, kind: usize, c: u8) {
        match kind {
            0 => self.ring(cx, cy, 4, 4, c),
            1 => {
                self.rect(cx - 1, cy - 7, 3, 15, c);
                self.rect(cx - 7, cy - 1, 15, 3, c);
            }
            2 => {
                for dx in [-5, 0, 5] {
                    self.rect(cx + dx - 1, cy - 5, 3, 11, c);
                }
            }
            3 => {
                for d in -6..=6i32 {
                    let w = 6 - d.abs();
                    self.rect(cx - w, cy + d, w * 2 + 1, 1, c);
                }
            }
            _ => self.ring(cx, cy, 8, 3, c),
        }
    }
    fn spoon(&mut self, cx: i32, cy: i32) {
        self.ring(cx - 6, cy, 5, 5, INK);
        self.ring(cx - 6, cy, 4, 4, SPOON);
        self.rect(cx - 2, cy - 2, 13, 5, INK);
        self.rect(cx - 2, cy - 1, 12, 3, SPOON);
    }
}

pub fn draw(g: &Game, px: &mut [u8]) {
    for (y, row) in px.chunks_exact_mut(W).enumerate() {
        for (x, p) in row.iter_mut().enumerate() {
            *p = if x / 20 % 2 == 0 && (y / 4 + x / 20) % 8 != 0 { WALL2 } else { WALL };
        }
    }
    let mut c = Canvas { px, turned: false };
    if let Phase::Title { ready } = g.phase {
        for seat in 0..2 {
            c.turned = seat == 1;
            title(&mut c, g.tick, ready[seat]);
        }
        return;
    }
    let take = match g.phase {
        Phase::Choose { at } | Phase::Queue { at, .. } => g.takes().all().get(at).copied(),
        _ => None,
    };
    for seat in 0..2 {
        c.turned = seat == 1;
        pantry(&mut c, g, seat, take);
    }
    c.turned = false;
    market(&mut c, g, take);
}

fn title(c: &mut Canvas, tick: u32, ready: bool) {
    c.centred(252, 4, GLOW, "SHELF");
    c.centred(288, 4, GLOW, "LIFE");
    c.rect(20, 354, 280, 6, WOOD_HI);
    c.rect(20, 360, 280, 3, HOLE);
    for i in 0..8 {
        // The jars shuffle along, so the title is never a still picture.
        let x = 20 + (i * 35 + tick as i32 / 6) % 280;
        c.lid(x, 341, i as usize % KINDS);
    }
    for (i, l) in ["TAKE ALL JARS OF ONE KIND", "FILL A ROW TO SHELVE ONE", "NEIGHBOURS SCORE, BREAKAGES COST"].iter().enumerate() {
        c.centred(376 + i as i32 * 14, 1, CREAM, l);
    }
    if ready {
        c.centred(440, 2, CREAM, "READY");
    } else if tick / 30 % 2 == 0 {
        c.centred(440, 2, GLOW, "PRESS A");
    }
}

fn pantry(c: &mut Canvas, g: &Game, seat: usize, take: Option<Take>) {
    let cook: &Cook = &g.cooks[seat];
    let playing = matches!(g.phase, Phase::Choose { .. } | Phase::Queue { .. });
    let mine = playing && g.turn == seat;
    c.rect(0, TOP - 4, W as i32, 188, WOOD);
    c.rect(0, TOP - 4, W as i32, 2, if mine { GLOW } else { WOOD_HI });
    let picked = match g.phase {
        Phase::Queue { row, .. } if mine => take.map(|t| (row, t.kind, g.jars(t.source)[t.kind] as usize)),
        _ => None,
    };
    let blink = g.tick / 12 % 2 == 0;
    let tallied = if let Phase::Tally { step, .. } = g.phase { step } else { usize::MAX };
    let mut spill = match picked {
        Some((FLOOR, _, n)) => n,
        _ => 0,
    };
    for row in 0..N {
        let y = TOP + row as i32 * CELL;
        if tallied == row {
            c.rect(ROWS_X - 4, y, 316, CELL - 1, WOOD_HI);
        }
        let r = cook.rows[row];
        let coming = match picked {
            Some((to, kind, n)) if to == row => {
                let fit = n.min(row + 1 - r.n);
                spill = n - fit;
                Some((kind, fit))
            }
            _ => None,
        };
        for i in 0..=row {
            // Filled from the pantry's side out.
            let x = ROWS_X + (N - 1 - i) as i32 * CELL;
            let (cx, cy) = (x + 13, y + 13);
            c.rect(x, y, CELL - 2, CELL - 2, HOLE);
            if i < r.n {
                c.lid(cx, cy, r.kind);
            } else if let Some((kind, fit)) = coming {
                if i < r.n + fit && blink {
                    c.lid(cx, cy, kind);
                }
            }
        }
        if coming.is_some() {
            let x = ROWS_X + (N - 1 - row) as i32 * CELL;
            let w = (row as i32 + 1) * CELL;
            for (x, y, w, h) in [(x - 2, y - 2, w + 2, 2), (x - 2, y + 26, w + 2, 2), (x - 2, y - 2, 2, 30), (x + w - 2, y - 2, 2, 30)] {
                c.rect(x, y, w, h, GLOW);
            }
        }
        for i in 0..7 {
            c.rect(SHELF_X - 18 + i, y + 6 + i, 1, 14 - 2 * i, WOOD_HI);
        }
        for col in 0..N {
            let (x, kind) = (SHELF_X + col as i32 * CELL, kind_at(row, col));
            c.rect(x, y, CELL - 2, CELL - 2, HOLE);
            if cook.shelf[row][col] {
                c.lid(x + 13, y + 13, kind);
            } else {
                let ghost = LID + kind as u8 * 3 + 2;
                c.ring(x + 13, y + 13, 11, 2, ghost);
                c.mark(x + 13, y + 13, kind, ghost);
            }
        }
    }
    // The floor, with what each place costs.
    let y = TOP + N as i32 * CELL + 2;
    for (i, cost) in BREAKS.iter().enumerate() {
        let x = ROWS_X + i as i32 * 24;
        let broken = i < cook.broken;
        let next = i < cook.broken + spill && blink;
        c.rect(x, y, 22, 20, if broken || next { BAD } else { HOLE });
        if broken && cook.spoon && i == 0 {
            c.spoon(x + 10, y + 10);
        } else {
            c.text(x + 3, y + 6, 1, if broken || next { INK } else { WOOD_HI }, line!("-{}", cost).get());
        }
    }
    if matches!(picked, Some((FLOOR, ..))) {
        c.rect(ROWS_X, y + 20, 166, 2, GLOW);
    }
    c.text(SHELF_X + 6, y + 3, 2, CREAM, line!("{}", cook.score).get());
    if cook.gained != 0 {
        c.text(SHELF_X + 62, y + 3, 2, if cook.gained > 0 { GLOW } else { BAD }, line!("{:+}", cook.gained).get());
    }

    let say = match g.phase {
        Phase::Choose { .. } if mine => line!("ARROWS: PICK JARS   A: TAKE"),
        Phase::Queue { .. } if mine => line!("UP/DOWN: ROW  A: PLACE  B: BACK"),
        Phase::Tally { step, .. } if step == N => line!("BREAKAGES"),
        Phase::Tally { .. } => line!("STOCKING THE SHELVES"),
        Phase::Over { winner: None, .. } => line!("A DRAW! A: AGAIN"),
        Phase::Over { winner, .. } if winner == Some(seat) => line!("YOU WIN! A: AGAIN"),
        Phase::Over { .. } => line!("THE OTHER COOK WINS. A: AGAIN"),
        _ => line!("THE OTHER COOK IS CHOOSING"),
    };
    c.centred(y + 28, 1, if mine { GLOW } else { CREAM }, say.get());
}

fn market(c: &mut Canvas, g: &Game, take: Option<Take>) {
    // Checked cloth.
    for y in 188..292 {
        for x in 0..W as i32 {
            let (a, b) = (x / 10 % 2 == 0, (y - 188) / 8 % 2 == 0);
            c.dot(x, y, if a && b { CLOTH3 } else if a || b { CLOTH2 } else { CLOTH });
        }
    }
    let lit = |s: usize, k: usize| take == Some(Take { source: s, kind: k });
    let wink = matches!(g.phase, Phase::Queue { .. }) || g.tick / 15 % 3 != 0;
    for i in 0..CRATES {
        let (x, y) = (6 + i as i32 * 63, 191);
        c.rect(x, y, 56, 58, WOOD_HI);
        c.rect(x + 2, y + 2, 52, 54, HOLE);
        let mut slot = 0;
        for k in 0..KINDS {
            for _ in 0..g.crates[i][k] {
                let (cx, cy) = (x + 15 + slot % 2 * 26, y + 16 + slot / 2 * 26);
                c.lid(cx, cy, k);
                if lit(i, k) && wink {
                    c.ring(cx, cy, 13, 3, GLOW);
                }
                slot += 1;
            }
        }
    }
    for k in 0..KINDS {
        let n = g.jars(COUNTER)[k];
        if n == 0 {
            continue;
        }
        let (cx, cy) = (34 + k as i32 * 54, 271);
        c.rect(cx - 25, cy - 15, 50, 31, INK);
        c.lid(cx, cy, k);
        if lit(COUNTER, k) && wink {
            c.ring(cx, cy, 14, 3, GLOW);
        }
        // How many, for each seat.
        let l = line!("{}", n % 10);
        let tens = n >= 10;
        c.text(cx + 16, cy + 6, 1, CREAM, l.get());
        if tens { c.text(cx + 16, cy - 3, 1, CREAM, "1"); }
        c.turned = true;
        c.text(W as i32 - 1 - cx + 16, H as i32 - 1 - cy + 6, 1, CREAM, l.get());
        if tens { c.text(W as i32 - 1 - cx + 16, H as i32 - 1 - cy - 3, 1, CREAM, "1"); }
        c.turned = false;
    }
    if g.spoon {
        c.spoon(300, 271);
    }
}
