//! Draws a [`Game`] into a 320x480 frame of palette indices: a chalkboard, with ships made of
//! whatever was in the meeting room. All writing is drawn for each seat on its own side.

use core::fmt::Write;

use crate::loops::CELL;
use crate::{Game, Kind, Mode, Phase, Rival, Ship, FACTIONS, HEADINGS, HORN_FX, KNOT_FX, MOTIONS, QUIPS};
use font8x8::legacy::BASIC_LEGACY;

pub const W: usize = 320;
pub const H: usize = 480;
/// The field's top row; the strips above and below hold the two status bars.
const OY: i32 = 24;

const fn rgb(r: u16, g: u16, b: u16) -> u16 {
    (r >> 3) << 11 | (g >> 2) << 5 | b >> 3
}

const BOARD: u8 = 0;
const SMEAR: u8 = 1;
const FAINT: u8 = 2;
const WOOD: u8 = 3;
const GRAIN: u8 = 4;
const CHALK: u8 = 5;
const DARK: u8 = 6;
const HEART: u8 = 7;
const SPENT: u8 = 8;
const SHOT: u8 = 9;
/// Per seat: tape, its light stripe, and the tint of a closed loop.
const TAPE: [u8; 2] = [10, 13];
const RIVAL: [u8; 2] = [16, 18]; // each faction's body; one more is its light part
const STEEL: u8 = 20;
const HULL: u8 = 21; // two for each of the six factions
const FLAME: u8 = 33;
const SHARED: u8 = 34;

pub static PALETTE: [u16; 35] = [
    rgb(32, 58, 50),
    rgb(38, 68, 58),
    rgb(74, 108, 94),
    rgb(98, 66, 40),
    rgb(120, 84, 52),
    rgb(238, 236, 220),
    rgb(18, 26, 26),
    rgb(236, 84, 84),
    rgb(66, 44, 30),
    rgb(255, 226, 96),
    rgb(226, 62, 70),
    rgb(255, 150, 140),
    rgb(112, 52, 54),
    rgb(66, 142, 236),
    rgb(160, 206, 255),
    rgb(44, 80, 124),
    rgb(174, 112, 206),
    rgb(220, 180, 240),
    rgb(120, 186, 72),
    rgb(196, 232, 144),
    rgb(150, 160, 168),
    rgb(206, 146, 74),
    rgb(246, 208, 142),
    rgb(80, 86, 150),
    rgb(250, 228, 130),
    rgb(156, 74, 66),
    rgb(244, 238, 222),
    rgb(52, 160, 148),
    rgb(222, 226, 230),
    rgb(222, 168, 44),
    rgb(255, 236, 160),
    rgb(188, 178, 150),
    rgb(236, 230, 206),
    rgb(255, 170, 60),
    rgb(128, 108, 84),
];

type Art = [&'static [u8; 13]; 13];

/// Seen from above, nose up. o hull, O its light part, d dark, w chalk white.
static SHIPS: [Art; 6] = [
    // A loaf.
    [
        b".....ooo.....", b"....oOOOo....", b"...oOOOOOo...", b"...oOdOdOo...", b"...oOOOOOo...", b"..ooOdOdOoo..", b".oooOOOOOooo.",
        b".oo.oOdOo.oo.", b".o..oOOOo..o.", b"....oOdOo....", b"....oOOOo....", b"....ooooo....", b".....d.d.....",
    ],
    // A desk lamp.
    [
        b"...OOOOOOO...", b"..oOOOOOOOo..", b"..ooOOOOOoo..", b"...ooooooo...", b"....ooooo....", b".....odo.....", b"......d......",
        b"......d......", b".....ddd.....", b"......d......", b"..ooooooooo..", b".oooodddoooo.", b"....d...d....",
    ],
    // An open book.
    [
        b"......o......", b".....ooo.....", b"ooo..ooo..ooo", b"oOOOo.o.oOOOo", b"oOdOOOoOOOdOo", b"oOOOOOoOOOOOo", b"oOddOOoOOddOo",
        b"oOOOOOoOOOOOo", b"oOdOOOoOOOdOo", b"oOOOOOoOOOOOo", b"ooooOOoOOoooo", b"....ooooo....", b".....d.d.....",
    ],
    // A bicycle.
    [
        b"......d......", b".....d.d.....", b".....d.d.....", b".....d.d.....", b".OOOOodoOOOO.", b".O....o....O.", b"......o......",
        b".....ooo.....", b"....oOOOo....", b".....ooo.....", b".....d.d.....", b".....d.d.....", b"......d......",
    ],
    // A tuba.
    [
        b"...OOOOOOO...", b"..OoooooooO..", b"..OoodddooO..", b"...OoooooO...", b"....OoooO....", b".ooo.ooo.ooo.", b".o.o.oOo.o.o.",
        b".o.oooOooo.o.", b".o...oOo...o.", b".ooooooooooo.", b"....ooooo....", b".....ooo.....", b"......d......",
    ],
    // A clipboard.
    [
        b"....ddddd....", b".oood...dooo.", b".oOddddddOoo.", b".oOOOOOOOOoo.", b".oOdddddOOoo.", b".oOOOOOOOOoo.", b".oOddddOOOoo.",
        b".oOOOOOOOOoo.", b".oOdddddOOoo.", b".oOOOOOOOOoo.", b".ooooooooooo.", b"..ooooooooo..", b"....d...d....",
    ],
];

/// Rivals always face the reader. o the faction's colour, O its light part, s steel.
static RIVALS: [Art; 4] = [
    // Leaflet, with opinions.
    [
        b".............", b"..OOOOOOOO...", b"..OooooooOO..", b"..OOOOOOOOO..", b"..OddOOddOO..", b"..OOdOdOOOO..", b"..OOOOOOOOO..",
        b"..OOddddOOO..", b"..OdOOOOdOO..", b"..OOOOOOOOO..", b"..OoooooOOO..", b"...OOOOOOOO..", b".............",
    ],
    // Megaphone.
    [
        b"..........oo.", b".......oooOo.", b"....oooOOOOo.", b".oooOOOOOOOo.", b"ooOOOdOOdOOo.", b"soOOOOOOOOOo.", b"soOOOddddOOo.",
        b"soOOOddddOOo.", b"ooOOOOOOOOOo.", b".oooOOOOOOOo.", b"..ssoooOOOOo.", b"..ss...oooOo.", b"..ss......oo.",
    ],
    // Filing cabinet.
    [
        b".sssssssssss.", b".sooooooooos.", b".soodddddoos.", b".sooooooooos.", b".sssssssssss.", b".soddooooddo.", b".soodddddoos.",
        b".sooooooooos.", b".sssssssssss.", b".sooooooooos.", b".soodddddoos.", b".sssssssssss.", b"..dd.....dd..",
    ],
    // Caucus: two faces, one body.
    [
        b"..ooo...OOO..", b".ooooo.OOOOO.", b"ododooOOOdOdO", b"oooooo.OOOOOO", b"oddoo...OOddO", b".oooo...OOOO.", b"..ooooOOOOO..",
        b"...oooOOOO...", b"...oooOOOO...", b"..ooooOOOOO..", b"..oooo.OOOO..", b"..dd.....dd..", b".............",
    ],
];

static CHAIR: Art = [
    b"..ooooooooo..", b".oOOOOOOOOOo.", b".oOddOOOddOo.", b".oOOdOOOdOOo.", b".oOOOOOOOOOo.", b".oOOdddddOOo.", b".oOdOOOOOdOo.",
    b"ooOOOOOOOOOoo", b"ooooooooooooo", b"o.ooooooooo.o", b"...d.....d...", b"..dd.....dd..", b"..d.......d..",
];

/// A short piece of text built from numbers.
struct Line {
    buf: [u8; 24],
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
        let mut l = Line { buf: [0; 24], n: 0 };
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
    /// Tape from one point to another, `half` pixels to each side, striped along its length.
    fn strip(&mut self, a: (i32, i32), b: (i32, i32), half: i32, ink: u8, stripe: u8) {
        let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
        for i in 0..=n {
            let (x, y) = (a.0 + (b.0 - a.0) * i / n, a.1 + (b.1 - a.1) * i / n);
            let c = if i / 5 % 3 == 0 { stripe } else { ink };
            self.rect(x - half, y - half, half * 2 + 1, half * 2 + 1, c);
        }
    }
    /// 13x13 art at `scale`, its nose turned to one of the eight headings.
    fn sprite(&mut self, (cx, cy): (i32, i32), art: &Art, scale: i32, face: usize, ink: impl Fn(u8) -> Option<u8>) {
        let (sin, cos) = (HEADINGS[face].0, -HEADINGS[face].1);
        let r = 9 * scale;
        for dy in -r..=r {
            for dx in -r..=r {
                let u = (dx * cos + dy * sin) / (256 * scale / 2) + 13;
                let v = (dy * cos - dx * sin) / (256 * scale / 2) + 13;
                if (0..26).contains(&u) && (0..26).contains(&v) {
                    if let Some(c) = ink(art[v as usize / 2][u as usize / 2]) {
                        self.dot(cx + dx, cy + dy, c);
                    }
                }
            }
        }
    }
    fn heart(&mut self, x: i32, y: i32, c: u8) {
        self.disc(x + 3, y + 3, 3, c);
        self.disc(x + 8, y + 3, 3, c);
        for r in 0..7 {
            self.rect(x - 1 + r, y + 5 + r, 14 - 2 * r, 1, c);
        }
    }
}

fn hull_ink(ch: u8, faction: usize) -> Option<u8> {
    match ch {
        b'o' => Some(HULL + faction as u8 * 2),
        b'O' => Some(HULL + faction as u8 * 2 + 1),
        b'd' => Some(DARK),
        _ => None,
    }
}

pub fn draw(g: &Game, px: &mut [u8]) {
    px.fill(BOARD);
    let mut c = Canvas { px, turned: false };
    board(&mut c);
    match g.phase {
        Phase::Title { mode, ready } => each(&mut c, |c, seat| title(c, g, mode, ready[seat], seat)),
        Phase::Pick { ready } => each(&mut c, |c, seat| pick(c, g, ready[seat], seat)),
        _ => {
            field(&mut c, g);
            each(&mut c, |c, seat| {
                status(c, g, seat);
                overlay(c, g, seat);
            });
        }
    }
}

fn each(c: &mut Canvas, mut f: impl FnMut(&mut Canvas, usize)) {
    for seat in 0..2 {
        c.turned = seat == 1;
        f(c, seat);
    }
    c.turned = false;
}

/// Old eraser marks, the same from both seats.
fn board(c: &mut Canvas) {
    each(c, |c, _| {
        for (x, y, w) in [(20, 270, 120), (170, 300, 90), (60, 352, 170), (210, 392, 80), (24, 420, 110)] {
            for i in 0..10 {
                c.rect(x + i * 3, y + i, w - i * 5, 1, SMEAR);
            }
        }
    });
}

fn title(c: &mut Canvas, g: &Game, mode: Mode, ready: bool, seat: usize) {
    c.centred(250, 3, CHALK, "POINT OF");
    c.centred(278, 4, TAPE[seat], "DISORDER");
    // A ship goes back and forth, so the title is never a still picture.
    let t = (g.tick / 2 % 480) as i32;
    let (x, face) = if t < 240 { (40 + t, 2) } else { (520 - t, 6) };
    let faction = (g.tick / 960) as usize % 6;
    c.strip((40, 332), (x, 332), 1, TAPE[seat], TAPE[seat] + 1);
    c.sprite((x, 332), &SHIPS[faction], 2, face, |ch| hull_ink(ch, faction));
    for (i, (m, name, what)) in
        [(Mode::Solidarity, "SOLIDARITY", "TOGETHER"), (Mode::Schism, "SCHISM", "EACH OTHER")].into_iter().enumerate()
    {
        let y = 358 + i as i32 * 24;
        let on = m == mode;
        if on {
            c.rect(12, y - 4, 296, 22, DARK);
        }
        c.text(20, y, 2, if on { TAPE[seat] + 1 } else { FAINT }, name);
        c.text(W as i32 - 20 - what.len() as i32 * 8, y + 4, 1, if on { CHALK } else { FAINT }, what);
    }
    let goal = match mode {
        Mode::Solidarity => ["TOUCH SHIPS: TIE TAPES. MEET TO CLOSE", "LOOP A FALLEN PARTNER TO HELP"],
        Mode::Schism => ["LOOP THE OTHER SHIP", "TO TAKE A HEART"],
    };
    for (i, l) in ["A: DASH AND PIN TAPE   B: HONK", goal[0], goal[1]].iter().enumerate() {
        c.centred(412 + i as i32 * 12, 1, CHALK, l);
    }
    let ask = if ready { "WAITING..." } else { "PRESS A" };
    if ready || g.tick / 30 % 2 == 0 {
        c.centred(450, 2, TAPE[seat] + 1, ask);
    }
}

fn pick(c: &mut Canvas, g: &Game, ready: bool, seat: usize) {
    let f = g.ships[seat].faction;
    c.centred(252, 2, CHALK, "YOUR COMMITTEE");
    let turn = if ready { 0 } else { (g.tick / 20 % 8) as usize };
    c.sprite((160, 312), &SHIPS[f], 4, turn, |ch| hull_ink(ch, f));
    c.text(24, 300, 3, FAINT, "<");
    c.text(272, 300, 3, FAINT, ">");
    if seat == 1 && f == g.ships[0].faction {
        c.centred(362, 1, CHALK, "THE REAL");
    }
    c.centred(374, 2, HULL + f as u8 * 2 + 1, FACTIONS[f].name);
    c.centred(396, 1, CHALK, FACTIONS[f].motto);
    c.centred(416, 2, TAPE[seat] + 1, FACTIONS[f].perk);
    c.centred(450, 2, CHALK, if ready { "READY" } else { "A: JOIN" });
}

fn field(c: &mut Canvas, g: &Game) {
    let at = |(x, y): (i32, i32)| (x, y + OY);
    let tint = match g.loops.seats {
        0b01 => TAPE[0] + 2,
        0b10 => TAPE[1] + 2,
        _ => SHARED,
    };
    for (x, y) in g.loops.showing() {
        if g.loops.age < 10 || (x + y) / CELL % 2 == 0 {
            c.rect(x, y + OY, CELL, CELL, tint);
        }
    }
    for (seat, s) in g.ships.iter().enumerate() {
        let last = s.pins().len().wrapping_sub(1);
        for (i, (a, b)) in s.tape().enumerate() {
            let half = if i == last && s.dash == 0 { 0 } else { 1 };
            c.strip(at(a.to_px()), at(b.to_px()), half, TAPE[seat], TAPE[seat] + 1);
        }
        for p in s.pins() {
            let (x, y) = at(p.at.to_px());
            c.disc(x, y, 3, TAPE[seat] + 1);
            if p.tied {
                c.disc(x, y, 5, CHALK);
                c.disc(x - 1, y, 2, TAPE[0]);
                c.disc(x + 2, y, 2, TAPE[1]);
            }
        }
    }
    if g.knot_age < KNOT_FX {
        c.ring(at(g.knot_at.to_px()), 6 + g.knot_age as i32, 2, CHALK);
    }
    for r in g.rivals.all() {
        rival(c, at(r.pos.to_px()), r);
    }
    for (seat, s) in g.ships.iter().enumerate() {
        ship(c, at(s.pos.to_px()), s, seat, g.tick);
    }
    for s in g.shots.all() {
        let (x, y) = at(s.pos.to_px());
        c.disc(x, y, 4, DARK);
        c.disc(x, y, 3, SHOT);
    }
}

fn rival(c: &mut Canvas, at: (i32, i32), r: &Rival) {
    let (art, scale) = match r.kind {
        Kind::Leaflet => (&RIVALS[0], 2),
        Kind::Megaphone => (&RIVALS[1], 2),
        Kind::Cabinet => (&RIVALS[2], 2),
        Kind::Caucus => (&RIVALS[3], 2),
        Kind::Chair => (&CHAIR, 5),
    };
    c.sprite(at, art, scale, 0, |ch| match ch {
        b'.' => None,
        b'd' => Some(DARK),
        _ if r.hit < 6 => Some(CHALK),
        b's' => Some(STEEL),
        b'O' => Some(RIVAL[r.side] + 1),
        _ => Some(RIVAL[r.side]),
    });
    if r.kind == Kind::Chair {
        c.rect(at.0 - 31, at.1 + 38, 62, 6, DARK);
        c.rect(at.0 - 30, at.1 + 39, r.hp as i32 * 2, 4, HEART);
    }
}

fn ship(c: &mut Canvas, at: (i32, i32), s: &Ship, seat: usize, tick: u32) {
    if s.horn_age < HORN_FX {
        c.ring(at, 14 + s.horn_age as i32 * 5, 3, CHALK);
    }
    if s.down() {
        c.sprite(at, &SHIPS[s.faction], 2, (tick / 12 % 8) as usize, |ch| (ch != b'.').then_some(FAINT));
        c.ring(at, 18 + (tick / 10 % 4) as i32, 1, TAPE[seat] + 1);
        return;
    }
    if s.dash > 0 {
        let (hx, hy) = HEADINGS[s.face];
        for i in 1..4 {
            c.disc(at.0 - hx * (10 + i * 6) / 256, at.1 - hy * (10 + i * 6) / 256, 6 - i, FLAME);
        }
    }
    // A ring in the seat's colour, full when a dash is ready.
    c.ring(at, 17, 1, if s.cool == 0 { TAPE[seat] + 1 } else { TAPE[seat] + 2 });
    if s.safe == 0 || s.dash > 0 || tick / 4 % 2 == 0 {
        c.sprite(at, &SHIPS[s.faction], 2, s.face, |ch| hull_ink(ch, s.faction));
    }
}

/// Hearts, score, wave and horns, along the seat's own edge.
fn status(c: &mut Canvas, g: &Game, seat: usize) {
    let y = H as i32 - 24;
    c.rect(0, y, W as i32, 24, WOOD);
    c.rect(0, y, W as i32, 2, GRAIN);
    c.rect(0, y + 15, W as i32, 1, GRAIN);
    let s = &g.ships[seat];
    for i in 0..s.max_hearts as i32 {
        c.heart(8 + i * 16, y + 7, if i < s.hearts as i32 { HEART } else { SPENT });
    }
    let mid = match g.mode {
        Mode::Solidarity => line!("W{} {}", g.wave, g.ships[0].score + g.ships[1].score),
        Mode::Schism => line!("SCHISM"),
    };
    c.centred(y + 5, 2, CHALK, mid.get());
    for i in 0..s.horns as i32 {
        let x = W as i32 - 14 - i * 14;
        for k in 0..9 {
            c.rect(x - 4 + k, y + 12 - k / 2 - 1, 1, k / 2 * 2 + 2, SHOT);
        }
    }
}

fn panel(c: &mut Canvas, seat: usize, y: i32, h: i32) {
    c.rect(16, y, 288, h, DARK);
    c.rect(16, y, 288, 3, TAPE[seat]);
    c.rect(16, y + h - 3, 288, 3, TAPE[seat]);
}

fn overlay(c: &mut Canvas, g: &Game, seat: usize) {
    match g.phase {
        Phase::Play => {
            if g.loops.age < 50 && g.loops.caught > 0 {
                let l = if g.loops.seats == 0b11 { line!("SOLIDARITY! {}", g.loops.caught) } else { line!("TAPED {}", g.loops.caught) };
                c.centred(430, 2, CHALK, l.get());
            }
        }
        Phase::Paused => {
            panel(c, seat, 300, 70);
            c.centred(314, 3, CHALK, "RECESS");
            c.centred(346, 1, CHALK, "SELECT: RESUME THE MEETING");
        }
        Phase::Vote { options, cursor, voted } => {
            panel(c, seat, 248, 200);
            c.centred(258, 1, FAINT, QUIPS[g.quip]);
            c.centred(274, 2, CHALK, "VOTE ON A MOTION");
            for (i, &o) in options.iter().enumerate() {
                let y = 300 + i as i32 * 38;
                let on = cursor[seat] as usize == i;
                if on {
                    c.rect(24, y - 3, 272, 34, if voted[seat] { TAPE[seat] } else { TAPE[seat] + 2 });
                }
                c.text(34, y, 2, CHALK, MOTIONS[o as usize].name);
                c.text(34, y + 19, 1, CHALK, MOTIONS[o as usize].what);
                // Where the other seat is leaning.
                if cursor[1 - seat] as usize == i {
                    c.disc(278, y + 13, 6, TAPE[1 - seat]);
                }
            }
            c.centred(422, 1, CHALK, if voted[seat] { "WAITING FOR THE OTHER VOTE" } else { "AGREE AND IT COUNTS TWICE" });
        }
        Phase::Over { winner, .. } => {
            panel(c, seat, 290, 96);
            let head = match (g.mode, winner) {
                (Mode::Solidarity, _) => "ADJOURNED",
                (_, Some(w)) if w == seat => "YOU WIN",
                (_, Some(_)) => "OUTVOTED",
                _ => "NO QUORUM",
            };
            c.centred(304, 3, TAPE[seat] + 1, head);
            let l = if g.mode == Mode::Solidarity {
                line!("WAVE {}  {} PTS", g.wave, g.ships[0].score + g.ships[1].score)
            } else {
                line!("THE PARTY HAS SPLIT")
            };
            c.centred(338, 2, CHALK, l.get());
            c.centred(364, 1, CHALK, "PRESS A");
        }
        _ => {}
    }
}
