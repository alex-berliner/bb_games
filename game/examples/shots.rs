//! Writes what the screen shows at a few moments of a self-played game: `shots <dir>` (PPM).
use disorder_game::draw::{draw, H, PALETTE, W};
use disorder_game::{Game, Phase};

fn save(g: &Game, dir: &str, name: &str) {
    let mut px = vec![0u8; W * H];
    draw(g, &mut px);
    let mut out = format!("P6 {W} {H} 255\n").into_bytes();
    for i in px {
        let c = PALETTE[i as usize];
        out.extend([(c >> 11 << 3) as u8, (c >> 5 << 2) as u8, (c << 3) as u8]);
    }
    std::fs::write(format!("{dir}/{name}.ppm"), out).unwrap();
}

fn main() {
    let dir = std::env::args().nth(1).expect("shots <dir>");
    let mut g = Game::new(777);
    for _ in 0..200 {
        g.step(Default::default());
    }
    save(&g, &dir, "0_title");
    let mut seen = [false; 7];
    let mut once = |i: usize, when: bool, g: &Game, name: &str| {
        if when && !seen[i] {
            seen[i] = true;
            save(g, &dir, name);
        }
    };
    for _ in 0..60 * 60 * 20 {
        g.step([g.autopilot(0), g.autopilot(1)]);
        let play = g.phase == Phase::Play;
        once(0, matches!(g.phase, Phase::Pick { .. }), &g, "1_pick");
        once(1, play && g.rivals.all().len() >= 5 && g.ships.iter().all(|s| s.pins().len() >= 3), &g, "2_play");
        once(2, play && g.loops.age == 4 && g.loops.caught >= 2, &g, "3_loop");
        once(3, matches!(g.phase, Phase::Vote { .. }), &g, "4_vote");
        once(4, play && g.boss_wave() && g.shots.all().len() >= 6, &g, "5_boss");
        once(6, play && g.knot_age == 60 && g.ships.iter().all(|s| s.pins().iter().any(|p| p.tied)), &g, "2_knot");
        once(5, matches!(g.phase, Phase::Over { .. }), &g, "6_over");
    }
}
