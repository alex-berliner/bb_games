//! Point of Disorder on the BattleBoy: buttons in, frames out, 60 times a second.
//! Console: `stat` says what the game is doing, `demo` lets it play itself (again to stop).

#![cfg_attr(target_os = "none", no_std)]
#![no_main]

extern crate alloc;

use core::sync::atomic::{AtomicBool, AtomicU16, Ordering::Relaxed};

use bb_hal::keys::{self, Action, Key, KeyEvent};
use bb_hal::tiles::{Indexed, Tiles};
use bb_hal::usb;
use disorder_game::draw::{draw, H, PALETTE, W};
use disorder_game::{Buttons, Game, TICKS_PER_S};
use embassy_executor::Spawner;
use embassy_time::{Duration, Instant, Ticker};

/// Keys pressed since the last tick, so a tap shorter than one still counts.
static TAPPED: [AtomicU16; 2] = [AtomicU16::new(0), AtomicU16::new(0)];
static DEMO: AtomicBool = AtomicBool::new(false);
static STAT: AtomicBool = AtomicBool::new(false);

/// The panel holds on to still pictures, so it is dimmed when nobody has touched it for a while.
const DIM_AFTER: u32 = 60 * TICKS_PER_S;
const BRIGHT_PCT: u32 = 80;
const DIM_PCT: u32 = 20;

fn on_key(k: KeyEvent) {
    if k.action == Action::Press {
        TAPPED[k.seat as usize - 1].fetch_or(1 << k.key as u16, Relaxed);
    }
}

fn on_line(line: &str) {
    match line.trim() {
        "stat" => STAT.store(true, Relaxed),
        "demo" => {
            let on = !DEMO.fetch_xor(true, Relaxed);
            usb::log_line(if on { "[game] demo on" } else { "[game] demo off" });
        }
        _ => usb::log_line("[game] stat, demo"),
    }
}

fn buttons(down: u16) -> Buttons {
    let is = |k: Key| down >> k as u16 & 1 == 1;
    Buttons {
        dirs: is(Key::Up) as u8 | (is(Key::Right) as u8) << 1 | (is(Key::Down) as u8) << 2 | (is(Key::Left) as u8) << 3,
        a: is(Key::A),
        b: is(Key::B),
        // Start is also the power key; Select does the same without that.
        pause: is(Key::Select) || is(Key::Start),
    }
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = bb_hal::init();
    bb_hal::init_heap!(256 * 1024);
    let mut lcd = bb_hal::start(
        p,
        &spawner,
        bb_hal::Config {
            usb: usb::Config {
                manufacturer: "battleboy",
                product: "Point of Disorder",
                link_url: None,
                console: true,
                on_line,
            },
            on_key,
        },
    );
    lcd.start().await;

    let mut tiles = Tiles::new();
    let mut frame = alloc::vec![0u8; W * H];
    let mut game = alloc::boxed::Box::new(Game::new(Instant::now().as_ticks() as u32));
    let mut ticker = Ticker::every(Duration::from_hz(TICKS_PER_S as u64));
    let (mut frames, mut busy_us, mut worst_us, mut since) = (0u64, 0u64, 0u64, Instant::now());
    let mut idle = 0u32;
    loop {
        let t = Instant::now();
        let down = [0, 1].map(|i| keys::held(i as u8 + 1) | TAPPED[i].swap(0, Relaxed));
        let demo = DEMO.load(Relaxed);
        if down != [0; 2] || demo {
            if idle >= DIM_AFTER {
                lcd.set_backlight(BRIGHT_PCT);
            }
            idle = 0;
        } else {
            idle = idle.saturating_add(1);
            if idle == DIM_AFTER {
                lcd.set_backlight(DIM_PCT);
            }
        }
        game.step(if demo { [game.autopilot(0), game.autopilot(1)] } else { down.map(buttons) });
        draw(&game, &mut frame);
        let all = Indexed { pixels: &frame, palette: &PALETTE, palette_gen: 0, y0: 0, rows: H };
        tiles.present(&mut lcd, all, |_, _| true).await;

        let us = t.elapsed().as_micros();
        frames += 1;
        busy_us += us;
        worst_us = worst_us.max(us);
        if STAT.swap(false, Relaxed) {
            let fps10 = frames * 10_000_000 / since.elapsed().as_micros().max(1);
            usb::log_line(&alloc::format!(
                "[game] {:?} wave {} hearts {}+{} rivals {} | {}.{} fps, frame {} us, worst {} us",
                game.phase, game.wave, game.ships[0].hearts, game.ships[1].hearts, game.rivals.all().len(),
                fps10 / 10, fps10 % 10, busy_us / frames, worst_us,
            ));
            (frames, busy_us, worst_us, since) = (0, 0, 0, Instant::now());
        }
        ticker.next().await;
    }
}
