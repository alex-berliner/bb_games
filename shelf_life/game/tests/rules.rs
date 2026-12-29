use shelflife_game::*;

const NONE: Buttons = Buttons { dirs: 0, a: false, b: false };
const A: Buttons = Buttons { a: true, ..NONE };

fn started(seed: u32) -> Game {
    let mut g = Game::new(seed);
    g.step([A, A]);
    g.step([NONE, NONE]);
    assert!(matches!(g.phase, Phase::Choose { .. }));
    g
}

/// Run the tally out.
fn tally(g: &mut Game) {
    while matches!(g.phase, Phase::Tally { .. }) {
        g.step([NONE, NONE]);
    }
}

#[test]
fn each_kind_has_one_place_in_every_row_and_column() {
    for k in 0..KINDS {
        let mut cols: Vec<_> = (0..N).map(|r| column(r, k)).collect();
        assert!((0..N).all(|r| kind_at(r, column(r, k)) == k));
        cols.sort();
        assert_eq!(cols, [0, 1, 2, 3, 4]);
    }
}

#[test]
fn a_take_moves_the_rest_to_the_counter_and_the_overflow_to_the_floor() {
    let mut g = started(3);
    g.crates = [[0; 5]; 5];
    g.crates[0] = [3, 1, 0, 0, 0];
    let me = g.turn;
    g.play(Take { source: 0, kind: 0 }, 1);
    assert_eq!((g.cooks[me].rows[1].n, g.cooks[me].broken), (2, 1));
    assert_eq!((g.counter, g.turn), ([0, 1, 0, 0, 0], 1 - me));
}

#[test]
fn first_to_the_counter_takes_the_spoon_and_starts_the_next_round() {
    let mut g = started(3);
    g.crates = [[0; 5]; 5];
    g.crates[0] = [2, 1, 1, 0, 0];
    let me = g.turn;
    g.play(Take { source: 0, kind: 0 }, 1);
    g.play(Take { source: COUNTER, kind: 1 }, 0);
    assert!(g.cooks[1 - me].spoon && g.cooks[1 - me].broken == 1 && !g.spoon);
    g.play(Take { source: COUNTER, kind: 2 }, 0);
    assert_eq!(g.cooks[me].broken, 0);
    tally(&mut g);
    assert_eq!((g.turn, g.round), (1 - me, 2));
}

#[test]
fn rows_refuse_other_kinds_full_rows_and_kinds_already_shelved() {
    let mut c = Cook::default();
    c.rows[2] = Row { kind: 1, n: 1 };
    assert!(c.can_queue(2, 1) && !c.can_queue(2, 0));
    c.rows[2].n = 3;
    assert!(!c.can_queue(2, 1));
    c.shelf[4][column(4, 3)] = true;
    assert!(!c.can_queue(4, 3) && c.can_queue(4, 2) && c.can_queue(FLOOR, 3));
}

/// The score after shelving `kind` from a full row 0 onto a pantry that already has `had`.
fn shelving(had: &[(usize, usize)], kind: usize, broken: usize) -> i32 {
    let mut g = started(3);
    g.crates = [[0; 5]; 5];
    g.crates[0][kind] = 1;
    let me = g.turn;
    for &(r, c) in had {
        g.cooks[me].shelf[r][c] = true;
    }
    g.cooks[me].broken = broken;
    g.play(Take { source: 0, kind }, 0);
    tally(&mut g);
    g.cooks[me].score
}

#[test]
fn jars_score_by_the_lines_they_join() {
    assert_eq!(shelving(&[], 2, 0), 1);
    assert_eq!(shelving(&[(0, 1), (0, 3)], 2, 0), 3);
    assert_eq!(shelving(&[(1, 2), (2, 2)], 2, 0), 3);
    assert_eq!(shelving(&[(0, 1), (1, 2), (2, 2)], 2, 0), 5);
    assert_eq!(shelving(&[(0, 4)], 2, 0), 1, "a gap does not count");
    assert_eq!(shelving(&[(0, 1), (0, 3)], 2, 2), 1);
    assert_eq!(shelving(&[], 2, 7), 0, "never below nothing");
}

#[test]
fn a_finished_shelf_ends_the_game_with_bonuses() {
    // Fills shelf 0 (5 points, and 2 for the shelf).
    assert_eq!(shelving(&[(0, 0), (0, 1), (0, 3), (0, 4)], 2, 0), 7);
    let mut c = Cook::default();
    for r in 0..N {
        c.shelf[r][0] = true;
        c.shelf[r][column(r, 1)] = true;
    }
    assert_eq!(c.bonus(), COLUMN_BONUS + KIND_BONUS);
}

#[test]
fn both_seats_can_pick_place_and_go_back() {
    let mut g = started(11);
    let me = g.turn;
    let press = |g: &mut Game, b: Buttons| {
        let mut both = [NONE; 2];
        both[me] = b;
        g.step(both);
        g.step([NONE, NONE]);
    };
    press(&mut g, Buttons { dirs: 2, ..NONE });
    press(&mut g, A);
    assert!(matches!(g.phase, Phase::Queue { row: 0, .. }));
    press(&mut g, Buttons { b: true, ..NONE });
    assert!(matches!(g.phase, Phase::Choose { .. }));
    press(&mut g, A);
    press(&mut g, Buttons { dirs: 4, ..NONE });
    assert!(matches!(g.phase, Phase::Queue { row: 1, .. }));
    press(&mut g, A);
    assert_eq!(g.turn, 1 - me);
    assert!(g.cooks[me].rows[1].n > 0);
}

#[test]
fn computer_games_finish_and_no_jar_is_ever_lost() {
    let (mut games, mut rounds, mut points) = (0, 0, 0);
    for seed in 1..=60 {
        let mut g = started(seed * 7919);
        for _ in 0..60 * 60 * 20 {
            g.step([g.autopilot(0), g.autopilot(1)]);
            assert_eq!(g.census(), [20; KINDS]);
            if let Phase::Over { .. } = g.phase {
                break;
            }
        }
        assert!(matches!(g.phase, Phase::Over { .. }), "seed {seed} never ended");
        games += 1;
        rounds += g.round;
        points += g.cooks[0].score + g.cooks[1].score;
    }
    println!("{games} games, {:.1} rounds and {:.1} points a cook on average", rounds as f32 / games as f32, points as f32 / games as f32 / 2.0);
}
