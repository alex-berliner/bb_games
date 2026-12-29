//! Writes what the screen shows at a few moments of a self-played game: `shots <dir>` (PPM).
use shelflife_game::draw::{draw, H, PALETTE, W};
use shelflife_game::{Game, Phase};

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
    save(&g, &dir, "0_title");
    let mut seen = [false; 4];
    for _ in 0..60 * 60 * 20 {
        g.step([g.autopilot(0), g.autopilot(1)]);
        let counter = g.counter.iter().sum::<u8>();
        let now = [
            matches!(g.phase, Phase::Choose { .. }) && counter > 4,
            matches!(g.phase, Phase::Queue { row: 3, .. }) && g.round == 3 && g.tick / 12 % 2 == 0,
            matches!(g.phase, Phase::Tally { step: 2, wait: 20 }) && g.round >= 3,
            matches!(g.phase, Phase::Over { .. }),
        ];
        for (i, name) in ["1_choose", "2_queue", "3_tally", "4_over"].iter().enumerate() {
            if now[i] && !seen[i] {
                seen[i] = true;
                save(&g, &dir, name);
            }
        }
        if seen[3] {
            return;
        }
    }
}
