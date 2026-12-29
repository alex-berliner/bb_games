use disorder_game::{Buttons, Game, Kind, Mode, Phase, V};

const NONE: Buttons = Buttons { dirs: 0, a: false, b: false, pause: false };
const A: Buttons = Buttons { a: true, ..NONE };

/// Through the menus into play.
fn started(seed: u32, mode: Mode) -> Game {
    let mut g = Game::new(seed);
    if mode == Mode::Schism {
        g.step([Buttons { dirs: 4, ..NONE }, NONE]);
    }
    for _ in 0..2 {
        g.step([NONE, NONE]);
        g.step([A, A]);
    }
    assert_eq!((g.phase, g.mode), (Phase::Play, mode));
    g.step([NONE, NONE]); // let go of A, or the first dash is no new press
    g
}

fn hold(g: &mut Game, b: [Buttons; 2], ticks: u32) {
    for _ in 0..ticks {
        g.step(b);
    }
}

/// Seat 1 dashes in each of these directions in turn.
fn dash_square(g: &mut Game, dirs: &[u8]) {
    for &d in dirs {
        g.step([Buttons { dirs: d, a: true, ..NONE }, NONE]);
        hold(g, [NONE, NONE], 40);
    }
}

#[test]
fn both_seats_must_press_a() {
    let mut g = Game::new(3);
    g.step([A, NONE]);
    hold(&mut g, [NONE, NONE], 20);
    assert_eq!(g.phase, Phase::Title { mode: Mode::Solidarity, ready: [true, false] });
}

#[test]
fn the_same_button_moves_each_seat_its_own_way() {
    let mut g = started(5, Mode::Schism);
    let before = g.ships.map(|s| s.pos);
    hold(&mut g, [Buttons { dirs: 1, ..NONE }; 2], 20);
    assert!(g.ships[0].pos.y < before[0].y && g.ships[1].pos.y > before[1].y);
}

#[test]
fn a_duel_is_lost_by_being_looped() {
    let mut g = started(5, Mode::Schism);
    let hearts = g.ships[1].hearts;
    g.ships[0].pos = V::px(100, 300);
    g.ships[1].pos = V::px(130, 270);
    g.ships[1].safe = 0;
    dash_square(&mut g, &[1, 2, 4, 8, 1]);
    assert_eq!(g.ships[1].hearts, hearts - 1);
    assert!(g.ships[0].pins().len() < 5, "a closed loop uses up its tape");
}

#[test]
fn open_tape_catches_nobody() {
    let mut g = started(5, Mode::Schism);
    let hearts = g.ships[1].hearts;
    g.ships[0].pos = V::px(100, 300);
    g.ships[1].pos = V::px(130, 270);
    g.ships[1].safe = 0;
    dash_square(&mut g, &[1, 2, 4]);
    assert_eq!(g.ships[1].hearts, hearts);
}

#[test]
fn looping_a_fallen_partner_brings_them_back() {
    let mut g = started(5, Mode::Solidarity);
    g.ships[0].pos = V::px(100, 300);
    g.ships[0].safe = 1000;
    g.ships[1].pos = V::px(130, 270);
    g.ships[1].hearts = 0;
    dash_square(&mut g, &[1, 2, 4, 8, 1]);
    assert!(!g.ships[1].down());
}

/// Each ship dashes out to its own side, up, and back in; true if that closed a shared loop.
fn go_round(mode: Mode, xs: [i32; 2]) -> bool {
    let mut g = started(5, mode);
    for i in 0..2 {
        g.ships[i].pos = V::px(xs[i], 300 - 16 * i as i32);
        g.ships[i].safe = 1000;
    }
    hold(&mut g, [NONE, NONE], 2);
    let mut shared = false;
    // Right, up, left for seat 1; left, up, right for seat 2, as each sees it.
    for dirs in [[2, 2], [1, 4], [8, 8]] {
        g.step(dirs.map(|dirs| Buttons { dirs, a: true, ..NONE }));
        for _ in 0..40 {
            g.step([NONE, NONE]);
            shared |= g.loops.age == 0 && g.loops.seats == 0b11;
        }
    }
    shared
}

#[test]
fn ships_that_touch_part_and_touch_again_close_a_loop() {
    assert!(go_round(Mode::Solidarity, [160, 160]));
    assert!(!go_round(Mode::Solidarity, [190, 130]), "never touched");
    assert!(!go_round(Mode::Schism, [160, 160]), "rivals do not share tape");
}

#[test]
fn staying_together_ties_one_knot() {
    let mut g = started(5, Mode::Solidarity);
    for i in 0..2 {
        g.ships[i].pos = V::px(160 + 16 * i as i32, 300);
        g.ships[i].safe = 1000;
    }
    hold(&mut g, [NONE, NONE], 60);
    assert!(g.ships.iter().all(|s| s.pins().len() == 1 && s.pins()[0].tied));
}

#[test]
fn flying_over_a_partners_pin_ties_on_to_it() {
    let mut g = started(5, Mode::Solidarity);
    g.ships[0].pos = V::px(100, 300);
    dash_square(&mut g, &[2]);
    let pin = g.ships[0].pins()[0].at;
    g.ships[1].pos = pin;
    g.step([NONE, NONE]);
    assert!(g.ships[1].pins().len() == 1 && g.ships[1].pins()[0].at == pin);
}

/// Self-played runs, a quarter of the seeds each so they run side by side.
fn runs(part: u32, mode: Mode) {
    let (mut waves, mut overs, mut chairs, mut shared, mut best) = (0, 0, 0, 0, 0);
    for seed in 0..5 {
        let mut g = Game::new((part * 5 + seed + 1) * 104_729);
        if mode == Mode::Schism {
            g.step([Buttons { dirs: 4, ..NONE }, NONE]);
        }
        for _ in 0..60 * 60 * 8 {
            let was = g.phase;
            g.step([g.autopilot(0), g.autopilot(1)]);
            for s in &g.ships {
                let (x, y) = s.pos.to_px();
                assert!((0..320).contains(&x) && (0..432).contains(&y));
            }
            chairs += g.rivals.all().iter().any(|r| r.kind == Kind::Chair && r.hit == 0) as u32;
            shared += (g.loops.age == 0 && g.loops.seats == 3 && g.loops.caught > 0) as u32;
            if was == Phase::Play {
                waves += matches!(g.phase, Phase::Vote { .. }) as u32;
                overs += matches!(g.phase, Phase::Over { .. }) as u32;
            }
            best = best.max(g.wave);
        }
    }
    println!("{mode:?} {part}: {waves} waves, {overs} overs, best wave {best}, chair hits {chairs}, shared catches {shared}");
    assert!(overs > 0);
    assert!(mode == Mode::Schism || waves > 5);
}

#[test]
fn coop_runs_a() { runs(0, Mode::Solidarity) }
#[test]
fn coop_runs_b() { runs(1, Mode::Solidarity) }
#[test]
fn duel_runs_a() { runs(2, Mode::Schism) }
#[test]
fn duel_runs_b() { runs(3, Mode::Schism) }
