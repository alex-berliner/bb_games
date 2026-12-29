use glow_burrow_game::maze::{COLS, ROWS};
use glow_burrow_game::{Buttons, Game, Phase, DIRS};

const A: Buttons = Buttons { dirs: 0, flare: true, pause: false };
const NONE: Buttons = Buttons { dirs: 0, flare: false, pause: false };

fn started(seed: u32) -> Game {
    let mut g = Game::new(seed);
    g.step([A, A]);
    assert_eq!(g.phase, Phase::Play);
    g
}

#[test]
fn burrows_are_fair_connected_and_have_no_dead_ends() {
    for seed in 0..500 {
        let m = Game::new(seed * 7919 + 1).maze;
        let f = m.field(|x, y| (x, y) == (9, 13), |_, _| false);
        for y in 0..ROWS as i32 {
            for x in 0..COLS as i32 {
                assert_eq!(m.open(x, y), m.open(COLS as i32 - 1 - x, ROWS as i32 - 1 - y));
                if m.open(x, y) {
                    assert_ne!(f[y as usize][x as usize], u16::MAX, "cut off");
                    assert!(DIRS.iter().filter(|d| m.open(x + d.0, y + d.1)).count() >= 2, "dead end");
                }
            }
        }
    }
}

#[test]
fn needs_both_players_to_start() {
    let mut g = Game::new(5);
    for _ in 0..10 {
        g.step([A, NONE]);
    }
    assert_eq!(g.phase, Phase::Title { ready: [true, false] });
    g.step([NONE, A]);
    assert_eq!(g.phase, Phase::Play);
}

#[test]
fn the_same_button_moves_each_seat_its_own_way() {
    // The burrow looks the same from both seats, so mirrored play stays mirrored.
    for dir in 0..4 {
        let mut g = started(77);
        for _ in 0..30 {
            g.step([Buttons { dirs: 1 << dir, ..NONE }; 2]);
        }
        let ((ax, ay), (bx, by)) = (g.players[0].m.px(), g.players[1].m.px());
        assert_eq!((ax + bx, ay + by), (COLS as i32 * 16, ROWS as i32 * 16));
    }
}

#[test]
fn a_partner_revives_and_both_down_costs_a_heart() {
    let mut g = started(9);
    g.players[1].down = true;
    g.players[1].m = g.players[0].m;
    g.step([NONE, NONE]);
    assert!(!g.players[1].down);
    g.players[0].down = true;
    g.players[1].down = true;
    g.step([NONE, NONE]);
    assert_eq!(g.hearts, 2);
    assert!(matches!(g.phase, Phase::Lost(_)));
}

#[test]
fn two_flares_together_stun_every_mole() {
    let mut g = started(9);
    g.step([NONE, NONE]);
    g.step([A, A]);
    assert!(g.hunters().iter().all(|h| h.stun > 0));
    assert_eq!(g.players[0].charges, 0);
}

#[test]
fn autopilots_play_long_runs_and_clear_levels() {
    let (mut best, mut cleared, mut overs) = (0, 0, 0);
    for seed in 1..=30 {
        let mut g = Game::new(seed * 104_729);
        for _ in 0..60 * 60 * 10 {
            let was = g.phase;
            g.step([g.autopilot(0), g.autopilot(1)]);
            for p in &g.players {
                assert!(g.maze.open(p.m.x, p.m.y));
            }
            if was == Phase::Play {
                cleared += matches!(g.phase, Phase::Clear(_)) as u32;
                overs += matches!(g.phase, Phase::Over(_)) as u32;
            }
            best = best.max(g.level);
        }
    }
    println!("30 runs of 10 min: {cleared} levels cleared, {overs} games over, deepest level {best}");
    assert!(cleared > 30 && overs > 0);
}
