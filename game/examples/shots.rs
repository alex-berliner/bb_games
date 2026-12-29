//! Writes what the screen shows at a few moments of a self-played game: `shots <dir>` (PPM).
use glow_burrow_game::draw::{draw, H, PALETTE, W};
use glow_burrow_game::{Game, Phase};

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
    let mut g = Game::new(4242);
    save(&g, &dir, "0_title");
    let (mut flare, mut down, mut clear) = (false, false, false);
    for t in 0..60 * 600 {
        g.step([g.autopilot(0), g.autopilot(1)]);
        if t == 900 {
            save(&g, &dir, "1_play");
        }
        if g.level >= 3 && !flare && g.players[0].flare_age == 12 {
            flare = true;
            save(&g, &dir, "2_flare");
        }
        if !down && g.players[1].down && g.phase == Phase::Play {
            down = true;
            save(&g, &dir, "3_down");
        }
        if !clear && matches!(g.phase, Phase::Clear(100)) {
            clear = true;
            save(&g, &dir, "4_clear");
        }
    }
}
