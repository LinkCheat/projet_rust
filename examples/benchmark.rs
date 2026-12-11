use std::{hint::black_box, time::Instant};
use tactical_arena::{
    ai::{ParallelStrategy, SequentialStrategy, Strategy},
    model::*,
};
fn main() {
    let depth = std::env::args()
        .nth(1)
        .map(|s| s.parse::<u8>().expect("profondeur entière"))
        .unwrap_or(2);
    assert!((1..=6).contains(&depth));
    let small = std::env::args().any(|a| a == "--endgame");
    let mut games: Vec<_> = (0..4)
        .map(|seed| {
            Game::new(
                seed,
                [People::Romans, People::Romans],
                [Controller::Human; 2],
            )
        })
        .collect();
    if small {
        for g in &mut games {
            for u in &mut g.units {
                if u.id != 2 && u.id != 8 {
                    u.hp = 0;
                }
            }
            // Petite position de fin de partie, utile pour les grandes profondeurs.
            for row in &mut g.tiles {
                row.fill(Tile::Rock);
            }
            let end = 3 + g.seed as u8;
            g.units[2].pos = Pos::new(1, 1);
            g.units[8].pos = Pos::new(end, 1);
            for x in 1..=end as usize {
                g.tiles[1][x] = Tile::Grass;
            }
        }
    }
    let _ = ParallelStrategy { depth: 1 }.choose_action(&games[0]);
    println!(
        "Alpha-bêta exact, profondeur {depth}, {} threads Rayon, état {}",
        rayon::current_num_threads(),
        if small { "fin de partie" } else { "ouverture" }
    );
    for _ in 0..3 {
        let mut baseline = None;
        for parallel in [false, true] {
            let mut s: Box<dyn Strategy> = if parallel {
                Box::new(ParallelStrategy { depth })
            } else {
                Box::new(SequentialStrategy { depth })
            };
            let start = Instant::now();
            let decisions: Vec<_> = games
                .iter()
                .map(|g| black_box(s.analyze(black_box(g))))
                .collect();
            println!(
                "{} : {:?} / {} décisions",
                if parallel { "Rayon" } else { "Séquentiel" },
                start.elapsed(),
                decisions.len()
            );
            if parallel {
                assert_eq!(baseline.as_ref(), Some(&decisions));
            } else {
                baseline = Some(decisions);
            }
        }
    }
}
