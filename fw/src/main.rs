//! Glow Burrow on the BattleBoy: buttons in, frames out, 60 times a second.
//! Console: `stat` says what the game is doing, `demo` lets it play itself (again to stop),
//! `wash` alternates white and black for 30 seconds to fade a retained image (any button ends it).

#![cfg_attr(target_os = "none", no_std)]
#![no_main]

extern crate alloc;

use core::sync::atomic::{AtomicBool, AtomicU16, Ordering::Relaxed};

use bb_hal::keys::{self, Action, Key, KeyEvent};
use bb_hal::tiles::{Indexed, Tiles};
use bb_hal::usb;
use embassy_executor::Spawner;
use embassy_time::{Duration, Instant, Ticker, Timer};
use glow_burrow_game::draw::{draw, H, PALETTE, W};
use glow_burrow_game::{Buttons, Game, TICKS_PER_S};

/// Keys pressed since the last tick, so a tap shorter than one still counts.
static TAPPED: [AtomicU16; 2] = [AtomicU16::new(0), AtomicU16::new(0)];
static DEMO: AtomicBool = AtomicBool::new(false);
static STAT: AtomicBool = AtomicBool::new(false);
static WASH: AtomicBool = AtomicBool::new(false);
const WASH_S: u32 = 30;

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
        "wash" => {
            WASH.store(true, Relaxed);
            usb::log_line("[game] washing the screen; any button ends it");
        }
        _ => usb::log_line("[game] stat, demo, wash"),
    }
}

fn buttons(seat: usize) -> Buttons {
    let down = keys::held(seat as u8 + 1) | TAPPED[seat].swap(0, Relaxed);
    let is = |k: Key| down >> k as u16 & 1 == 1;
    Buttons {
        dirs: is(Key::Up) as u8 | (is(Key::Right) as u8) << 1 | (is(Key::Down) as u8) << 2 | (is(Key::Left) as u8) << 3,
        flare: is(Key::A),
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
                product: "Glow Burrow",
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
    let mut game = Game::new(Instant::now().as_ticks() as u32);
    let mut ticker = Ticker::every(Duration::from_hz(TICKS_PER_S as u64));
    let (mut frames, mut busy_us, mut worst_us, mut since) = (0u64, 0u64, 0u64, Instant::now());
    loop {
        if WASH.swap(false, Relaxed) {
            for t in &TAPPED {
                t.store(0, Relaxed);
            }
            // One second each: slow enough not to strobe.
            'wash: for s in 0..WASH_S {
                let color = if s % 2 == 0 { 0xFFFF } else { 0x0000 };
                lcd.fill_rect(0, 0, W as u16, H as u16, color).await;
                for _ in 0..20 {
                    if TAPPED.iter().any(|t| t.load(Relaxed) != 0) {
                        break 'wash;
                    }
                    Timer::after(Duration::from_millis(50)).await;
                }
            }
            for t in &TAPPED {
                t.store(0, Relaxed);
            }
            tiles = Tiles::new(); // repaint everything
            ticker.reset();
            usb::log_line("[game] wash done");
        }
        let t = Instant::now();
        let mut input = [buttons(0), buttons(1)];
        if DEMO.load(Relaxed) {
            input = [game.autopilot(0), game.autopilot(1)];
        }
        game.step(input);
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
                "[game] {:?} level {} hearts {} lit {}% | {}.{} fps, frame {} us, worst {} us",
                game.phase, game.level, game.hearts, game.progress(), fps10 / 10, fps10 % 10, busy_us / frames, worst_us,
            ));
            (frames, busy_us, worst_us, since) = (0, 0, 0, Instant::now());
        }
        ticker.next().await;
    }
}
