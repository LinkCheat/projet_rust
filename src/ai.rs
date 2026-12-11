//! Alpha-bêta sur des tours complets. Rayon seulement à la racine.
use crate::model::*;
use rayon::prelude::*;

pub trait Strategy: Send {
    fn analyze(&mut self, game: &Game) -> SearchReport;
    fn choose_action(&mut self, game: &Game) -> Option<Action> {
        self.analyze(game).action
    }
}
pub struct SequentialStrategy {
    pub depth: u8,
}
pub struct ParallelStrategy {
    pub depth: u8,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchReport {
    pub action: Option<Action>,
    pub completed_depth: u8,
}

/// Score toujours exprimé du point de vue du camp racine.
pub fn evaluate(game: &Game, root: Team) -> i32 {
    match game.outcome {
        Outcome::Won(team) => {
            if team == root {
                return 100_000;
            }
            return -100_000;
        }
        Outcome::Draw => return 0,
        Outcome::Playing => {}
    }

    let mut score = 0i32;
    for unit in &game.units {
        if !unit.alive() {
            continue;
        }

        let value = match unit.kind {
            Kind::Soldier => 30,
            Kind::Archer => 25,
            Kind::Cavalry => 35,
        };
        let health = i32::from(unit.hp) * 8;
        let position = -i32::from(unit.pos.distance(Pos::new(7 - unit.pos.x, 7 - unit.pos.y)));
        let special = if unit.special_used { 0 } else { 3 };
        let shield = if unit.shield { 4 } else { 0 };
        let resting = if game.last[unit.team.index()] == Some(unit.id) {
            -2
        } else {
            0
        };
        let unit_score = value + health + position + special + shield + resting;

        if unit.team == root {
            score += unit_score;
        } else {
            score -= unit_score;
        }
    }
    score
}
/// Ordre de recherche : éliminations, attaques, rapprochement, garde, passage.
/// Aucun coup légal n'est supprimé : l'ordre ne modifie pas le résultat exact.
fn ordered_actions(game: &Game) -> Vec<Action> {
    let mut actions = game.legal_actions();
    actions.sort_by_key(|action| match action {
        Action::Pass => 0,
        Action::Activate { effect, .. } => match effect {
            Effect::Guard => 1,
            Effect::Wait => 2,
            Effect::Attack { .. } => 3,
            Effect::Volley { .. } => 4,
            Effect::Charge { .. } => 5,
        },
    });
    actions
}
pub fn alpha_beta(game: &Game, depth: u8, root: Team, mut alpha: i32, mut beta: i32) -> i32 {
    if depth == 0 || game.outcome != Outcome::Playing {
        return evaluate(game, root);
    }

    if game.turn == root {
        let mut value = i32::MIN;
        for action in ordered_actions(game) {
            let next = game.simulated(action);
            value = value.max(alpha_beta(&next, depth - 1, root, alpha, beta));
            alpha = alpha.max(value);
            if alpha >= beta {
                break;
            }
        }
        value
    } else {
        let mut value = i32::MAX;
        for action in ordered_actions(game) {
            let next = game.simulated(action);
            value = value.min(alpha_beta(&next, depth - 1, root, alpha, beta));
            beta = beta.min(value);
            if alpha >= beta {
                break;
            }
        }
        value
    }
}
pub fn score_action(game: &Game, action: Action, depth: u8) -> i32 {
    let next = game.simulated(action);
    alpha_beta(
        &next,
        depth.saturating_sub(1),
        game.turn,
        i32::MIN,
        i32::MAX,
    )
}
fn select(actions: Vec<Action>, scores: Vec<i32>) -> Option<Action> {
    let mut selected = None;
    let mut best = i32::MIN;
    for (action, score) in actions.into_iter().zip(scores) {
        if score >= best {
            best = score;
            selected = Some(action);
        }
    }
    selected
}
/// Même résultat exact dans les deux modes, départage déterministe.
pub fn search_report(game: &Game, depth: u8, parallel: bool) -> SearchReport {
    if depth == 0 || game.outcome != Outcome::Playing {
        return SearchReport {
            action: None,
            completed_depth: depth,
        };
    }

    let actions = ordered_actions(game);
    if actions.is_empty() {
        return SearchReport {
            action: None,
            completed_depth: depth,
        };
    }

    let scores = if parallel {
        actions
            .par_iter()
            .map(|&action| score_action(game, action, depth))
            .collect()
    } else {
        actions
            .iter()
            .map(|&action| score_action(game, action, depth))
            .collect()
    };

    SearchReport {
        action: select(actions, scores),
        completed_depth: depth,
    }
}
impl Strategy for SequentialStrategy {
    fn analyze(&mut self, game: &Game) -> SearchReport {
        search_report(game, self.depth, false)
    }
}
impl Strategy for ParallelStrategy {
    fn analyze(&mut self, game: &Game) -> SearchReport {
        search_report(game, self.depth, true)
    }
}
pub fn decide<S: Strategy + ?Sized>(strategy: &mut S, game: &Game) -> Option<Action> {
    strategy.choose_action(game)
}
pub fn strategy(game: &Game) -> Option<Box<dyn Strategy>> {
    let controller = game.controllers[game.turn.index()];
    match controller {
        Controller::Human => None,
        Controller::Ai {
            difficulty,
            parallel,
        } => {
            let depth = difficulty.depth();
            if parallel {
                Some(Box::new(ParallelStrategy { depth }))
            } else {
                Some(Box::new(SequentialStrategy { depth }))
            }
        }
    }
}
