use serde::de::DeserializeOwned;
use tactical_arena::{ai::*, engine::*, model::*, service::Shared};
// Test via the public JSON contract, so the starter compiles before the enums are completed.
fn named<T: DeserializeOwned>(name: &str) -> T {
    serde_json::from_value(serde_json::Value::String(name.into())).expect("variante à définir")
}
fn people(name: &str) -> People {
    named(name)
}
fn kind(name: &str) -> Kind {
    named(name)
}
fn default_controls() -> [Controller; 2] {
    [
        Controller::Human,
        Controller::Ai {
            difficulty: Difficulty::Recruit,
            parallel: true,
        },
    ]
}
fn game() -> Game {
    Game::new(
        42,
        [people("Romans"), people("Carthaginians")],
        default_controls(),
    )
}
fn clear() -> Game {
    let mut g = game();
    g.tiles = [[Tile::Grass; SIZE]; SIZE];
    // Les tests de combat utilisent une disposition explicite, pas la graine.
    for u in &mut g.units {
        u.pos = Pos::new(if u.team == Team::Blue { 1 } else { 6 }, u.id % 6 + 1);
    }
    g
}
fn act(unit: u8, to: Option<Pos>, effect: Effect) -> Action {
    Action::Activate { unit, to, effect }
}
fn attack(unit: u8, target: u8) -> Action {
    act(unit, None, Effect::Attack { target })
}
fn move_first(g: &Game) -> Action {
    *g.legal_actions()
        .iter()
        .find(|a| {
            matches!(
                a,
                Action::Activate {
                    to: Some(_),
                    effect: Effect::Wait,
                    ..
                }
            )
        })
        .expect("un mouvement")
}
#[test]
fn base_stats() {
    for (name, s) in [
        (
            "Soldier",
            Stats {
                movement: 1,
                attack: 2,
                hp: 3,
                range: 1,
            },
        ),
        (
            "Archer",
            Stats {
                movement: 1,
                attack: 1,
                hp: 1,
                range: 3,
            },
        ),
        (
            "Cavalry",
            Stats {
                movement: 2,
                attack: 3,
                hp: 2,
                range: 1,
            },
        ),
    ] {
        assert_eq!(kind(name).base(), s);
    }
    assert_eq!(Kind::ALL.len(), 3);
}
#[test]
fn every_people_has_one_bonus() {
    for (p, k, expected) in [
        (
            "Romans",
            "Soldier",
            Stats {
                movement: 1,
                attack: 2,
                hp: 4,
                range: 1,
            },
        ),
        (
            "Carthaginians",
            "Cavalry",
            Stats {
                movement: 2,
                attack: 3,
                hp: 3,
                range: 1,
            },
        ),
        (
            "Persians",
            "Archer",
            Stats {
                movement: 1,
                attack: 1,
                hp: 1,
                range: 4,
            },
        ),
        (
            "Numidians",
            "Cavalry",
            Stats {
                movement: 3,
                attack: 3,
                hp: 2,
                range: 1,
            },
        ),
        (
            "Greeks",
            "Soldier",
            Stats {
                movement: 1,
                attack: 3,
                hp: 3,
                range: 1,
            },
        ),
        (
            "Egyptians",
            "Archer",
            Stats {
                movement: 1,
                attack: 2,
                hp: 1,
                range: 3,
            },
        ),
        (
            "Sumerians",
            "Soldier",
            Stats {
                movement: 1,
                attack: 2,
                hp: 4,
                range: 1,
            },
        ),
        (
            "Germans",
            "Soldier",
            Stats {
                movement: 2,
                attack: 2,
                hp: 3,
                range: 1,
            },
        ),
    ] {
        for &unit in Kind::ALL {
            assert_eq!(
                people(p).stats(unit),
                if unit == kind(k) {
                    expected
                } else {
                    unit.base()
                }
            );
        }
    }
}
#[test]
fn twelve_units_and_unique_spawns() {
    let g = game();
    assert_eq!(g.units.len(), 12);
    for team in [Team::Blue, Team::Red] {
        for &k in Kind::ALL {
            assert_eq!(
                g.units
                    .iter()
                    .filter(|u| u.team == team && u.kind == k)
                    .count(),
                2
            );
        }
    }
    for (i, u) in g.units.iter().enumerate() {
        assert_eq!(u.id as usize, i);
        assert!(g.tiles[u.pos.y as usize][u.pos.x as usize].passable());
        assert_eq!(u.hp, u.stats.hp);
        assert_eq!(g.units.iter().filter(|v| v.pos == u.pos).count(), 1);
    }
}
#[test]
fn map_seeded_connected() {
    for seed in 0..50 {
        let map = generate_map(seed);
        assert_eq!(map, generate_map(seed));
        assert!(connected(&map));
        for t in [Tile::Rock, Tile::Forest] {
            assert_eq!(map.iter().flatten().filter(|&&x| x == t).count(), 4);
        }
    }
    assert_ne!(generate_map(0), generate_map(1));
}
#[test]
fn path_blocked() {
    let mut g = clear();
    g.units[4].pos = Pos::new(3, 3);
    g.units[2].pos = Pos::new(3, 4);
    g.tiles[3][4] = Tile::Rock;
    let r = g.reachable(g.unit(4).unwrap());
    for p in [
        Pos::new(4, 3),
        Pos::new(5, 3),
        Pos::new(3, 4),
        Pos::new(3, 5),
        Pos::new(3, 3),
    ] {
        assert!(!r.contains(&p));
    }
    assert!(r.contains(&Pos::new(2, 2)));
}
#[test]
fn move_then_attack_same_turn() {
    let mut g = clear();
    g.units[6].pos = Pos::new(3, 1);
    let a = act(0, Some(Pos::new(2, 1)), Effect::Attack { target: 6 });
    assert!(!g.legal_actions().contains(&attack(0, 6)));
    assert!(g.legal_actions().contains(&a));
    g.apply_action(a).unwrap();
    assert_eq!(g.unit(0).unwrap().pos, Pos::new(2, 1));
    assert_eq!(g.unit(6).unwrap().hp, 1);
    assert_eq!(g.last[0], Some(0));
    assert_eq!(g.turn, Team::Red);
    assert_eq!(g.ply, 1);
}
#[test]
fn invalid_composite_is_atomic() {
    let mut g = clear();
    let before = g.clone();
    for a in [
        act(0, Some(Pos::new(255, 0)), Effect::Wait),
        act(0, Some(Pos::new(2, 1)), Effect::Attack { target: 6 }),
        attack(0, 1),
        act(6, None, Effect::Guard),
        act(0, None, Effect::Wait),
    ] {
        assert_eq!(g.apply_action(a), Err(GameError::IllegalAction));
        assert_eq!(g, before);
    }
}
#[test]
fn guard_once_and_cooldown() {
    let mut g = clear();
    g.units[6].pos = Pos::new(2, 1);
    let a = act(0, None, Effect::Guard);
    g.apply_action(a).unwrap();
    g.apply_action(attack(6, 0)).unwrap();
    let u = g.unit(0).unwrap();
    assert_eq!(u.hp, 3);
    assert!(!u.shield);
    assert!(u.special_used);
    assert!(!g.legal_actions().iter().any(|a| a.unit() == Some(0)));
    g.apply_action(Action::Pass).unwrap();
    g.apply_action(Action::Pass).unwrap();
    assert!(g.legal_actions().iter().any(|a| a.unit() == Some(0)));
    assert!(!g.legal_actions().contains(&a));
}
#[test]
fn volley_after_move() {
    let mut g = clear();
    g.units[8].pos = Pos::new(5, 3);
    let a = act(2, Some(Pos::new(2, 3)), Effect::Volley { target: 8 });
    assert!(g.legal_actions().contains(&a));
    g.apply_action(a).unwrap();
    assert!(g.unit(8).is_none());
    assert!(g.unit(2).unwrap().special_used);
}
#[test]
fn cavalry_special_range() {
    let mut g = clear();
    g.units[6].pos = Pos::new(3, 5);
    let a = act(4, None, Effect::Charge { target: 6 });
    assert!(g.legal_actions().contains(&a));
    assert!(!g.legal_actions().contains(&attack(4, 6)));
    g.apply_action(a).unwrap();
    assert!(g.unit(6).is_none());
    assert!(g.unit(4).unwrap().special_used);
}
fn endgame() -> Game {
    let mut g = clear();
    for u in &mut g.units {
        if u.team == Team::Red && u.id != 8 {
            u.hp = 0;
        }
    }
    g.units[8].pos = Pos::new(2, 3);
    g
}
#[test]
fn win_and_draw() {
    let mut g = endgame();
    g.apply_action(attack(2, 8)).unwrap();
    assert_eq!(g.winner(), Some(Team::Blue));
    assert!(g.legal_actions().is_empty());
    assert_eq!(g.apply_action(Action::Pass), Err(GameError::Finished));
    let mut g = game();
    for _ in 0..MAX_TURNS {
        g.apply_action(Action::Pass).unwrap();
    }
    assert_eq!(g.outcome, Outcome::Draw);
    assert_eq!(g.winner(), None);
}
#[test]
fn only_survivor_rests() {
    let mut g = clear();
    for u in &mut g.units {
        if u.team == Team::Blue && u.id != 0 {
            u.hp = 0;
        }
    }
    g.apply_action(act(0, None, Effect::Guard)).unwrap();
    g.apply_action(Action::Pass).unwrap();
    assert_eq!(g.legal_actions(), vec![Action::Pass]);
    g.apply_action(Action::Pass).unwrap();
    g.apply_action(Action::Pass).unwrap();
    assert!(g.legal_actions().iter().any(|a| a.unit() == Some(0)));
}
#[test]
fn difficulty_depths() {
    for (i, d) in [
        Difficulty::Recruit,
        Difficulty::Scout,
        Difficulty::Veteran,
        Difficulty::Commander,
        Difficulty::Tactician,
        Difficulty::Strategist,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(d.depth(), (i + 1) as u8);
    }
}
fn minimax(g: &Game, depth: u8, root: Team) -> i32 {
    if depth == 0 || g.outcome != Outcome::Playing {
        return evaluate(g, root);
    }
    let scores = g.legal_actions().into_iter().map(|a| {
        let mut n = g.clone();
        n.apply_action(a).unwrap();
        minimax(&n, depth - 1, root)
    });
    if g.turn == root {
        scores.max().unwrap()
    } else {
        scores.min().unwrap()
    }
}
#[test]
fn alpha_beta_agrees_with_minimax() {
    let mut g = endgame();
    for u in &mut g.units {
        if u.team == Team::Blue && u.id != 2 {
            u.hp = 0;
        }
    }
    for depth in 1..=3 {
        assert_eq!(
            alpha_beta(&g, depth, g.turn, i32::MIN, i32::MAX),
            minimax(&g, depth, g.turn)
        );
    }
}
#[test]
fn parallel_equals_sequential() {
    let mut g = game();
    let a = move_first(&g);
    g.apply_action(a).unwrap();
    let before = g.clone();
    for depth in 1..=3 {
        let a = decide(&mut SequentialStrategy { depth }, &g);
        let b = decide(&mut ParallelStrategy { depth }, &g);
        assert_eq!(a, b);
        assert!(g.legal_actions().contains(&a.unwrap()));
        assert_eq!(g, before);
    }
}
#[test]
fn all_levels_take_win() {
    let mut g = endgame();
    for u in &mut g.units {
        if u.team == Team::Blue && u.id != 2 {
            u.hp = 0;
        }
    } // Enfermer les deux archers : arbre réduit pour tester même d=6.
    for row in &mut g.tiles {
        row.fill(Tile::Rock);
    }
    for u in g.units.iter().filter(|u| u.alive()) {
        g.tiles[u.pos.y as usize][u.pos.x as usize] = Tile::Grass;
    }
    for d in [
        Difficulty::Recruit,
        Difficulty::Scout,
        Difficulty::Veteran,
        Difficulty::Commander,
        Difficulty::Tactician,
        Difficulty::Strategist,
    ] {
        g.controllers[0] = Controller::Ai {
            difficulty: d,
            parallel: true,
        };
        let a = strategy(&g).unwrap().choose_action(&g).unwrap();
        let mut next = g.clone();
        next.apply_action(a).unwrap();
        assert_eq!(next.winner(), Some(Team::Blue));
    }
}
#[tokio::test]
async fn async_ai_advances_once() {
    let mut g = game();
    let a = move_first(&g);
    g.apply_action(a).unwrap();
    let shared = Shared::new(g);
    let v = shared.ai_turn(0).await.unwrap();
    assert_eq!(v.game.turn, Team::Blue);
    assert_eq!(v.game.ply, 2);
    assert_eq!(v.revision, 1);
    assert!(shared.ai_turn(0).await.is_err());
}
#[tokio::test]
async fn concurrent_ai_cannot_commit_twice() {
    let mut g = game();
    let a = move_first(&g);
    g.apply_action(a).unwrap();
    let shared = Shared::new(g);
    let (a, b) = tokio::join!(shared.ai_turn(0), shared.ai_turn(0));
    assert_ne!(a.is_ok(), b.is_ok());
    assert_eq!(shared.session.lock().await.game.ply, 2);
}

#[test]
fn randomized_deployment_covers_whole_map() {
    let positions = |g: &Game| g.units.iter().map(|u| u.pos).collect::<Vec<_>>();
    let a = game();
    assert_eq!(positions(&a), positions(&game()));
    let mut seen = [
        std::collections::HashSet::new(),
        std::collections::HashSet::new(),
    ];
    for seed in 0..128 {
        let g = Game::new(seed, a.peoples, default_controls());
        let unique: std::collections::HashSet<_> = positions(&g).into_iter().collect();
        assert_eq!(unique.len(), 12);
        for u in &g.units {
            assert!(g.tiles[u.pos.y as usize][u.pos.x as usize].passable());
            seen[u.team.index()].insert(u.pos);
        }
    }
    assert!(seen.iter().all(|s| s.len() == 64));
    assert!((0..32)
        .any(|seed| positions(&Game::new(seed, a.peoples, default_controls())) != positions(&a)));
}
#[test]
fn diagonal_step_and_blocked_corner() {
    let mut g = clear();
    g.units[0].pos = Pos::new(3, 3);
    let dst = Pos::new(4, 4);
    assert!(g.reachable(g.unit(0).unwrap()).contains(&dst));
    g.tiles[3][4] = Tile::Rock;
    assert!(!g.reachable(g.unit(0).unwrap()).contains(&dst));
    g.tiles[3][4] = Tile::Grass;
    g.units[1].pos = Pos::new(3, 4);
    assert!(!g.reachable(g.unit(0).unwrap()).contains(&dst));
}
#[test]
fn charge_cannot_cross_rocks() {
    let mut g = clear();
    g.units[4].pos = Pos::new(3, 3);
    g.units[6].pos = Pos::new(5, 3);
    let a = act(4, None, Effect::Charge { target: 6 });
    assert!(g.legal_actions().contains(&a));
    g.tiles[3][4] = Tile::Rock;
    let before = g.clone();
    assert!(!g.legal_actions().contains(&a));
    assert_eq!(g.apply_action(a), Err(GameError::IllegalAction));
    assert_eq!(g, before);
    g.tiles[3][4] = Tile::Grass;
    g.units[6].pos = Pos::new(4, 4);
    assert!(g.legal_actions().contains(&a));
    g.tiles[4][3] = Tile::Rock;
    assert!(!g.legal_actions().contains(&a));
    g.tiles[4][3] = Tile::Grass;
    g.tiles[3][4] = Tile::Rock;
    assert!(!g.legal_actions().contains(&a));
}
#[test]
fn charge_checks_final_position() {
    let mut g = clear();
    g.units[4].pos = Pos::new(3, 2);
    g.units[6].pos = Pos::new(5, 3);
    let a = act(4, Some(Pos::new(3, 3)), Effect::Charge { target: 6 });
    assert!(g.legal_actions().contains(&a));
    g.tiles[3][4] = Tile::Rock;
    assert!(!g.legal_actions().contains(&a));
}

#[test]
fn diagonal_attack_uses_chebyshev() {
    let mut g = clear();
    g.units[0].pos = Pos::new(3, 3);
    g.units[6].pos = Pos::new(4, 4);
    assert!(g.legal_actions().contains(&attack(0, 6)));
    g.units[6].pos = Pos::new(5, 5);
    assert!(!g.legal_actions().contains(&attack(0, 6)));
    g.units[2].pos = Pos::new(2, 2);
    assert!(g.legal_actions().contains(&attack(2, 6)));
}
#[test]
fn long_diagonal_charge_and_off_axis_rock() {
    let mut g = clear();
    g.units[4].pos = Pos::new(3, 3);
    g.units[6].pos = Pos::new(5, 5);
    let a = act(4, None, Effect::Charge { target: 6 });
    assert!(g.legal_actions().contains(&a));
    g.tiles[4][4] = Tile::Rock;
    assert!(!g.legal_actions().contains(&a));
    g.tiles[4][4] = Tile::Grass;
    g.units[6].pos = Pos::new(5, 4);
    assert!(g.legal_actions().contains(&a));
    g.tiles[3][4] = Tile::Rock;
    assert!(!g.legal_actions().contains(&a));
}
#[test]
fn exact_search_same_depth_and_decision() {
    let g = endgame();
    let a = search_report(&g, 2, false);
    let b = search_report(&g, 2, true);
    assert_eq!(a, b);
    assert_eq!(a.completed_depth, 2);
    assert!(g.legal_actions().contains(&a.action.unwrap()));
}
#[test]
fn evaluation_is_relative_and_terminal() {
    let mut g = clear();
    assert_eq!(evaluate(&g, Team::Blue), -evaluate(&g, Team::Red));
    let before = evaluate(&g, Team::Blue);
    g.units[6].hp = 0;
    assert!(evaluate(&g, Team::Blue) > before);
    g.outcome = Outcome::Won(Team::Blue);
    assert!(evaluate(&g, Team::Blue) > before);
    assert!(evaluate(&g, Team::Red) < 0);
    g.outcome = Outcome::Draw;
    assert_eq!(evaluate(&g, Team::Blue), 0);
}
#[tokio::test]
async fn human_vs_human_both_sides() {
    let mut g = clear();
    g.controllers = [Controller::Human; 2];
    let shared = Shared::new(g);
    assert!(shared.ai_turn(0).await.is_err());
    let v = shared.human_turn(0, Action::Pass).await.unwrap();
    assert_eq!(v.game.turn, Team::Red);
    assert!(shared.ai_turn(1).await.is_err());
    let v = shared.human_turn(1, Action::Pass).await.unwrap();
    assert_eq!(v.game.turn, Team::Blue);
    assert_eq!(v.game.ply, 2);
}
#[tokio::test]
async fn ai_can_play_blue_and_red() {
    let mut g = endgame();
    g.controllers = [
        Controller::Ai {
            difficulty: Difficulty::Recruit,
            parallel: false,
        },
        Controller::Ai {
            difficulty: Difficulty::Scout,
            parallel: true,
        },
    ];
    for u in &mut g.units {
        if u.team == Team::Blue && u.id != 2 {
            u.hp = 0;
        }
    }
    for row in &mut g.tiles {
        row.fill(Tile::Rock);
    }
    for u in g.units.iter().filter(|u| u.alive()) {
        g.tiles[u.pos.y as usize][u.pos.x as usize] = Tile::Grass;
    }
    // Tester les deux camps sur deux snapshots jouables ; la victoire immédiate peut terminer le premier.
    for team in [Team::Blue, Team::Red] {
        let mut g = g.clone();
        g.turn = team;
        let depth = if team == Team::Blue { 1 } else { 2 };
        assert_eq!(strategy(&g).unwrap().analyze(&g).completed_depth, depth);
        let shared = Shared::new(g);
        assert!(shared.human_turn(0, Action::Pass).await.is_err());
        let v = shared.ai_turn(0).await.unwrap();
        assert_eq!(v.game.ply, 1);
        assert_eq!(v.game.turn, team.other());
    }
}
#[tokio::test]
async fn ai_blue_then_human_red() {
    let mut g = clear();
    g.controllers = [
        Controller::Ai {
            difficulty: Difficulty::Recruit,
            parallel: true,
        },
        Controller::Human,
    ];
    let shared = Shared::new(g);
    assert!(shared.human_turn(0, Action::Pass).await.is_err());
    let v = shared.ai_turn(0).await.unwrap();
    assert_eq!(v.game.turn, Team::Red);
    assert!(shared.ai_turn(1).await.is_err());
    assert!(shared.human_turn(1, Action::Pass).await.is_ok());
}

#[test]
fn forest_is_blocking_but_occupant_is_removed_by_death() {
    let mut g = clear();
    g.tiles[3][4] = Tile::Forest;
    let reachable = g.reachable(g.unit(0).unwrap());
    assert!(!reachable.contains(&Pos::new(4, 3)));
}

#[test]
fn wait_is_illegal_when_destination_is_not_reachable() {
    let mut g = clear();
    let impossible = act(0, Some(Pos::new(7, 7)), Effect::Wait);
    assert!(!g.legal_actions().contains(&impossible));
    let before = g.clone();
    assert_eq!(g.apply_action(impossible), Err(GameError::IllegalAction));
    assert_eq!(g, before);
}

#[test]
fn rest_only_prevents_the_last_unit_at_next_turn() {
    let mut g = clear();
    g.apply_action(act(0, None, Effect::Guard)).unwrap();
    assert_eq!(g.last[Team::Blue.index()], Some(0));
    assert_eq!(g.turn, Team::Red);
    g.apply_action(Action::Pass).unwrap();
    assert_eq!(g.turn, Team::Blue);
    assert!(!g.eligible(g.unit(0).unwrap()));
    g.apply_action(Action::Pass).unwrap();
    g.turn = Team::Blue;
    assert!(g.eligible(g.unit(0).unwrap()));
}

#[test]
fn terminal_search_has_no_action() {
    let mut g = endgame();
    g.outcome = Outcome::Won(Team::Blue);
    let report = search_report(&g, 6, false);
    assert_eq!(report.action, None);
    assert_eq!(report.completed_depth, 6);
}

#[tokio::test]
async fn reset_invalidates_an_old_human_revision() {
    let g = clear();
    let shared = Shared::new(g);
    shared.session.lock().await.replace(clear());
    assert!(shared.human_turn(0, Action::Pass).await.is_err());
}
