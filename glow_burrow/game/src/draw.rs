//! Draws a [`Game`] into a 320x480 frame of palette indices. Everything written is drawn twice,
//! the second time turned round for seat 2.

use crate::maze::{COLS, ROWS};
use crate::{Game, Kind, Phase, FLARE_FX};
use font8x8::legacy::BASIC_LEGACY;

pub const W: usize = 320;
pub const H: usize = 480;
/// The maze's corner; the strips above and below hold the two status bars.
const OX: i32 = 8;
const OY: i32 = 24;

const fn rgb(r: u16, g: u16, b: u16) -> u16 {
    (r >> 3) << 11 | (g >> 2) << 5 | b >> 3
}

const NIGHT: u8 = 0;
const SOIL: u8 = 1;
const RIM: u8 = 2;
const PEBBLE: u8 = 3;
const TUNNEL: u8 = 4;
const SPECK: u8 = 5;
const MOSS: [u8; 2] = [6, 8]; // each seat's lit floor; one more is its bright speck
const FLY: [u8; 2] = [10, 12]; // each seat's lamp; one more is its bright middle
const BODY: u8 = 14;
const WING: u8 = 15;
const TEXT: u8 = 16;
const HEART: u8 = 17;
const SPENT: u8 = 18;
const SNOUT: u8 = 19;
const CLAW: u8 = 20;
const FUR: [u8; 3] = [21, 22, 23];
const BACK: u8 = 24;
const STUNNED: u8 = 25;

pub static PALETTE: [u16; 26] = [
    rgb(14, 12, 20),
    rgb(74, 48, 38),
    rgb(122, 82, 54),
    rgb(94, 64, 50),
    rgb(26, 22, 32),
    rgb(46, 40, 54),
    rgb(150, 92, 20),
    rgb(214, 150, 48),
    rgb(20, 104, 100),
    rgb(64, 172, 158),
    rgb(255, 176, 32),
    rgb(255, 240, 170),
    rgb(48, 224, 200),
    rgb(214, 255, 246),
    rgb(34, 24, 28),
    rgb(206, 214, 226),
    rgb(240, 232, 214),
    rgb(232, 74, 78),
    rgb(66, 58, 74),
    rgb(244, 142, 150),
    rgb(232, 206, 180),
    rgb(134, 98, 158), // tracker
    rgb(112, 122, 142), // roamer
    rgb(58, 96, 176), // douser
    rgb(188, 176, 204),
    rgb(170, 170, 170),
];

const FIREFLY: [&[u8; 13]; 13] = [
    b"....d...d....",
    b".....d.d.....",
    b"....ddddd....",
    b"....dwdwd....",
    b".www.ddd.www.",
    b"wwwwwdddwwwww",
    b"wwwwwdddwwwww",
    b".wwwwcccwwww.",
    b"..ww.ccc.ww..",
    b"....ccccc....",
    b"....cCCCc....",
    b"....cCCCc....",
    b".....ccc.....",
];
const MOLE: [&[u8; 13]; 13] = [
    b"......p......",
    b".....ppp.....",
    b"..k.mmmmm.k..",
    b".kkmmmmmmmkk.",
    b".kkmmmmmmmkk.",
    b"..mmmmmmmmm..",
    b"..mmmMMMmmm..",
    b"..mmmMMMmmm..",
    b"..mmmmmmmmm..",
    b"...mmmmmmm...",
    b"..kmmmmmmmk..",
    b"..k..mmm..k..",
    b"......p......",
];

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
    fn disc(&mut self, cx: i32, cy: i32, r: i32, c: u8) {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r + r / 2 {
                    self.dot(cx + dx, cy + dy, c);
                }
            }
        }
    }
    fn ring(&mut self, (cx, cy): (i32, i32), r: i32, thick: i32, c: u8) {
        for dy in -r..=r {
            for dx in -r..=r {
                let d = dx * dx + dy * dy;
                if d <= r * r && d >= (r - thick) * (r - thick) {
                    self.dot(cx + dx, cy + dy, c);
                }
            }
        }
    }
    /// A 13x13 sprite seen from above, drawn facing up in the art, turned to `dir`.
    fn sprite(&mut self, (cx, cy): (i32, i32), art: &[&[u8; 13]; 13], dir: usize, ink: impl Fn(u8, i32) -> Option<u8>) {
        for (v, row) in art.iter().enumerate() {
            for (u, &ch) in row.iter().enumerate() {
                let (u, v) = (u as i32 - 6, v as i32 - 6);
                let (x, y) = [(u, v), (-v, u), (-u, -v), (v, -u)][dir];
                if let Some(c) = ink(ch, u) {
                    self.dot(cx + x, cy + y, c);
                }
            }
        }
    }
}

pub fn draw(g: &Game, px: &mut [u8]) {
    px.fill(NIGHT);
    let mut c = Canvas { px, turned: false };
    if let Phase::Title { ready } = g.phase {
        for seat in 0..2 {
            c.turned = seat == 1;
            title(&mut c, g.tick, seat, ready);
        }
        return;
    }
    burrow(&mut c, g);
    actors(&mut c, g);
    for seat in 0..2 {
        c.turned = seat == 1;
        status(&mut c, g, seat);
        let (head, sub) = match g.phase {
            Phase::Paused => ("PAUSED", "SELECT: GO ON"),
            Phase::Lost(_) => ("BOTH CAUGHT", "ONE HEART LOST"),
            Phase::Clear(_) => ("ALL AGLOW!", "DEEPER WE GO"),
            Phase::Over(_) => ("LIGHTS OUT", "PRESS A"),
            _ => continue,
        };
        c.rect(24, 300, 272, 72, NIGHT);
        c.rect(24, 300, 272, 3, FLY[seat]);
        c.rect(24, 369, 272, 3, FLY[seat]);
        c.centred(314, 3, FLY[seat], head);
        c.centred(346, 2, TEXT, sub);
    }
}

fn title(c: &mut Canvas, tick: u32, seat: usize, ready: [bool; 2]) {
    c.centred(256, 3, FLY[seat], "GLOW BURROW");
    let fly = (160, 304);
    c.sprite(fly, &FIREFLY, 0, |ch, u| firefly_ink(ch, u, seat, tick));
    for (i, line) in ["LIGHT EVERY TUNNEL", "MOLES HEAR YOU MOVE", "HOLD STILL TO HIDE", "TOUCH = REVIVE", "A = FLARE"]
        .into_iter()
        .enumerate()
    {
        c.centred(326 + i as i32 * 22, 2, TEXT, line);
    }
    if !ready[seat] {
        if tick / 30 % 2 == 0 {
            c.centred(450, 2, FLY[seat], "PRESS A TO JOIN");
        }
    } else {
        c.centred(450, 2, FLY[seat], "WAITING FOR MATE");
    }
}

fn burrow(c: &mut Canvas, g: &Game) {
    for ty in 0..ROWS as i32 {
        for tx in 0..COLS as i32 {
            let (x, y) = (OX + tx * 16, OY + ty * 16);
            // Two specks per tile, in places that depend only on the tile.
            let n = (tx * 7 + ty * 13 + tx * ty * 5) as u32;
            let specks = [((n * 5 % 11) as i32 + 2, (n * 3 % 11) as i32 + 2), ((n * 9 % 10) as i32 + 3, (n * 7 % 12) as i32 + 2)];
            let (base, speck) = if !g.maze.open(tx, ty) {
                (SOIL, PEBBLE)
            } else if let Some(seat) = g.maze.lit_by(tx, ty) {
                (MOSS[seat], MOSS[seat] + 1)
            } else {
                (TUNNEL, SPECK)
            };
            c.rect(x, y, 16, 16, base);
            for (sx, sy) in specks {
                c.rect(x + sx, y + sy, 2, 2, speck);
            }
            if base == SOIL {
                if g.maze.open(tx, ty - 1) { c.rect(x, y, 16, 2, RIM); }
                if g.maze.open(tx, ty + 1) { c.rect(x, y + 14, 16, 2, RIM); }
                if g.maze.open(tx - 1, ty) { c.rect(x, y, 2, 16, RIM); }
                if g.maze.open(tx + 1, ty) { c.rect(x + 14, y, 2, 16, RIM); }
            }
        }
    }
}

fn firefly_ink(ch: u8, u: i32, seat: usize, tick: u32) -> Option<u8> {
    match ch {
        b'd' => Some(BODY),
        // The wings beat: every other moment only their roots show.
        b'w' => (u.abs() < 4 || tick / 3 % 2 == 0).then_some(WING),
        b'c' => Some(FLY[seat]),
        b'C' => Some(FLY[seat] + 1),
        _ => None,
    }
}

fn actors(c: &mut Canvas, g: &Game) {
    let at = |(x, y): (i32, i32)| (OX + x, OY + y);
    for (seat, p) in g.players.iter().enumerate() {
        if p.flare_age < FLARE_FX {
            c.ring(at(p.flare_at), 8 + p.flare_age as i32 * 48 / FLARE_FX as i32, 3, FLY[seat] + 1);
        }
        let pos = at(p.m.px());
        if p.down {
            c.disc(pos.0, pos.1, 4, FLY[seat]);
            c.ring(pos, 5 + (g.tick / 10 % 3) as i32, 1, TEXT);
        } else if p.safe == 0 || g.tick / 4 % 2 == 0 {
            c.sprite(pos, &FIREFLY, p.m.dir, |ch, u| firefly_ink(ch, u, seat, if p.hidden() { 3 } else { g.tick }));
        }
    }
    for h in g.hunters() {
        let fur = match h.kind {
            Kind::Tracker => FUR[0],
            Kind::Roamer => FUR[1],
            Kind::Douser => FUR[2],
        };
        // Wakes with a flicker, so the end of a stun can be seen coming.
        let stunned = h.stun > 40 || h.stun / 5 % 2 == 1;
        c.sprite(at(h.m.px()), &MOLE, h.m.dir, |ch, _| match ch {
            b'm' => Some(if stunned { STUNNED } else { fur }),
            b'M' => Some(BACK),
            b'p' => Some(SNOUT),
            b'k' => Some(CLAW),
            _ => None,
        });
    }
    if g.duet_age < FLARE_FX * 2 {
        c.ring((W as i32 / 2, H as i32 / 2), g.duet_age as i32 * 6, 5, TEXT);
    }
}

/// Level, shared hearts, progress and this seat's flares, along its own edge.
fn status(c: &mut Canvas, g: &Game, seat: usize) {
    let y = H as i32 - 20;
    let digits = [b'L', b'0' + (g.level / 10 % 10) as u8, b'0' + (g.level % 10) as u8];
    c.text(8, y, 2, TEXT, core::str::from_utf8(&digits).unwrap());
    for i in 0..3 {
        let (x, ink) = (66 + i * 16, if i < g.hearts as i32 { HEART } else { SPENT });
        c.disc(x + 3, y + 5, 3, ink);
        c.disc(x + 8, y + 5, 3, ink);
        for r in 0..7 {
            c.rect(x - 1 + r, y + 7 + r, 14 - 2 * r, 1, ink);
        }
    }
    c.rect(122, y + 3, 124, 10, SPENT);
    c.rect(124, y + 5, 120, 6, NIGHT);
    c.rect(124, y + 5, g.progress() as i32 * 120 / 100, 6, FLY[seat]);
    for i in 0..3 {
        let on = i < g.players[seat].charges as i32;
        c.disc(264 + i * 18, y + 8, 6, if on { FLY[seat] } else { SPENT });
        if on {
            c.disc(264 + i * 18, y + 8, 2, FLY[seat] + 1);
        }
    }
}
