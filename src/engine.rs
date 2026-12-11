use crate::model::*;
use rand::{rngs::StdRng, seq::SliceRandom, SeedableRng};
use std::collections::{HashSet, VecDeque};

fn segment_intersects_square(x1: f64, y1: f64, x2: f64, y2: f64, cx: f64, cy: f64) -> bool {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let mut t_min: f64 = 0.0;
    let mut t_max: f64 = 1.0;

    for (start, delta, lower, upper) in [(x1, dx, cx - 0.5, cx + 0.5), (y1, dy, cy - 0.5, cy + 0.5)]
    {
        if delta.abs() < f64::EPSILON {
            if start < lower || start > upper {
                return false;
            }
        } else {
            let mut first = (lower - start) / delta;
            let mut second = (upper - start) / delta;
            if first > second {
                std::mem::swap(&mut first, &mut second);
            }
            t_min = t_min.max(first);
            t_max = t_max.min(second);
            if t_min > t_max {
                return false;
            }
        }
    }

    true
}

// Exercice 1 : la carte est reproductible et le terrain praticable est connexe.
pub fn connected(tiles: &[[Tile; SIZE]; SIZE]) -> bool {
    let start = tiles.iter().enumerate().find_map(|(y, row)| {
        row.iter()
            .enumerate()
            .find(|(_, tile)| tile.passable())
            .map(|(x, _)| Pos::new(x as u8, y as u8))
    });

    let Some(start) = start else {
        return false;
    };

    let mut visited = HashSet::new();
    let mut pending = VecDeque::from([start]);
    visited.insert(start);

    while let Some(pos) = pending.pop_front() {
        for next in pos.neighbors() {
            if tiles[next.y as usize][next.x as usize].passable() && visited.insert(next) {
                pending.push_back(next);
            }
        }
    }

    tiles
        .iter()
        .flatten()
        .filter(|tile| tile.passable())
        .count()
        == visited.len()
}
pub fn generate_map(seed: u32) -> [[Tile; SIZE]; SIZE] {
    let mut rng = StdRng::seed_from_u64(u64::from(seed) ^ 0x6D20_35C8_94A5_7F1B);

    loop {
        let mut tiles = [[Tile::Grass; SIZE]; SIZE];
        let mut cells: Vec<Pos> = (0..SIZE as u8)
            .flat_map(|y| (0..SIZE as u8).map(move |x| Pos::new(x, y)))
            .collect();
        cells.shuffle(&mut rng);

        for pos in &cells[..4] {
            tiles[pos.y as usize][pos.x as usize] = Tile::Rock;
        }
        for pos in &cells[4..8] {
            tiles[pos.y as usize][pos.x as usize] = Tile::Forest;
        }

        if connected(&tiles) {
            return tiles;
        }
    }
}
impl Game {
    pub fn new(seed: u32, peoples: [People; 2], controllers: [Controller; 2]) -> Self {
        let tiles = generate_map(seed);
        let mut units = Vec::new();
        let mut spawn_rng = StdRng::seed_from_u64(u64::from(seed) ^ 0xA7E9_513C_6B82_D40F);
        let positions: Vec<_> = (0..SIZE as u8)
            .flat_map(|y| (0..SIZE as u8).map(move |x| Pos::new(x, y)))
            .filter(|p| tiles[p.y as usize][p.x as usize].passable())
            .collect();
        let mut positions = positions;
        positions.shuffle(&mut spawn_rng);
        for team in [Team::Blue, Team::Red] {
            for (i, &kind) in Kind::ALL.iter().enumerate() {
                let stats = peoples[team.index()].stats(kind);
                for copy in 0..2 {
                    let id = (team.index() * 6 + 2 * i + copy) as u8;
                    units.push(Unit {
                        id,
                        team,
                        kind,
                        pos: positions[units.len()],
                        stats,
                        hp: stats.hp,
                        special_used: false,
                        shield: false,
                    });
                }
            }
        }
        Self {
            seed,
            peoples,
            controllers,
            tiles,
            units,
            turn: Team::Blue,
            last: [None; 2],
            ply: 0,
            outcome: Outcome::Playing,
            log: vec!["La bataille commence. Aux Bleus de jouer.".into()],
        }
    }
    pub fn unit(&self, id: u8) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id && u.alive())
    }
    pub fn occupant(&self, p: Pos) -> Option<&Unit> {
        self.units.iter().find(|u| u.alive() && u.pos == p)
    }
    pub fn free(&self, p: Pos) -> bool {
        p.valid() && self.tiles[p.y as usize][p.x as usize].passable() && self.occupant(p).is_none()
    }
    pub fn eligible(&self, unit: &Unit) -> bool {
        unit.alive() && unit.team == self.turn && self.last[unit.team.index()] != Some(unit.id)
    }
    // Exercice 2 : BFS borné ; les unités vivantes et obstacles bloquent le chemin.
    pub fn reachable(&self, unit: &Unit) -> Vec<Pos> {
        let mut reachable = Vec::new();
        let mut visited = HashSet::new();
        let mut pending = VecDeque::from([(unit.pos, 0u8)]);
        visited.insert(unit.pos);

        while let Some((pos, distance)) = pending.pop_front() {
            if distance >= unit.stats.movement {
                continue;
            }

            for next in pos.neighbors() {
                if visited.contains(&next) {
                    continue;
                }

                let dx = (next.x as i16 - pos.x as i16).abs();
                let dy = (next.y as i16 - pos.y as i16).abs();
                if dx == 1 && dy == 1 {
                    let side_x = Pos::new(next.x, pos.y);
                    let side_y = Pos::new(pos.x, next.y);
                    if !self.free(side_x) || !self.free(side_y) {
                        continue;
                    }
                }

                if self.free(next) {
                    visited.insert(next);
                    reachable.push(next);
                    pending.push_back((next, distance + 1));
                }
            }
        }

        reachable
    }
    /// Assaut : portée Chebyshev 2, bloqué par les rochers sur le segment.
    pub fn charge_clear(&self, from: Pos, target: Pos) -> bool {
        if !from.valid() || !target.valid() || from.distance(target) > 2 {
            return false;
        }

        let x_min = from.x.min(target.x) as i16;
        let x_max = from.x.max(target.x) as i16;
        let y_min = from.y.min(target.y) as i16;
        let y_max = from.y.max(target.y) as i16;
        let x1 = from.x as f64;
        let y1 = from.y as f64;
        let x2 = target.x as f64;
        let y2 = target.y as f64;

        for y in y_min..=y_max {
            for x in x_min..=x_max {
                if (x as u8 == from.x && y as u8 == from.y)
                    || (x as u8 == target.x && y as u8 == target.y)
                {
                    continue;
                }
                if self.tiles[y as usize][x as usize] == Tile::Rock
                    && segment_intersects_square(x1, y1, x2, y2, x as f64, y as f64)
                {
                    return false;
                }
            }
        }

        true
    }
    // Exercice 2 : les effets sont vérifiés depuis la destination éventuelle, sans muter le jeu.
    pub fn effects_at(&self, u: &Unit, pos: Pos) -> Vec<Effect> {
        let mut effects = Vec::new();

        for target in &self.units {
            if !target.alive() || target.team == u.team {
                continue;
            }

            if pos.distance(target.pos) <= u16::from(u.stats.range)
                && !effects.contains(&Effect::Attack { target: target.id })
            {
                effects.push(Effect::Attack { target: target.id });
            }

            match u.kind {
                Kind::Archer
                    if !u.special_used && pos.distance(target.pos) <= u16::from(u.stats.range) =>
                {
                    if !effects.contains(&Effect::Volley { target: target.id }) {
                        effects.push(Effect::Volley { target: target.id });
                    }
                }
                Kind::Cavalry
                    if !u.special_used
                        && pos.distance(target.pos) >= 1
                        && pos.distance(target.pos) <= 2
                        && self.charge_clear(pos, target.pos)
                        && !effects.contains(&Effect::Charge { target: target.id }) =>
                {
                    effects.push(Effect::Charge { target: target.id });
                }
                _ => {}
            }
        }

        if u.kind == Kind::Soldier && !u.special_used {
            effects.push(Effect::Guard);
        }

        effects
    }
    pub fn legal_actions(&self) -> Vec<Action> {
        if self.outcome != Outcome::Playing {
            return Vec::new();
        }

        let mut actions = Vec::new();

        for unit in &self.units {
            if !self.eligible(unit) {
                continue;
            }

            for effect in self.effects_at(unit, unit.pos) {
                let action = Action::Activate {
                    unit: unit.id,
                    to: None,
                    effect,
                };
                if !actions.contains(&action) {
                    actions.push(action);
                }
            }

            for pos in self.reachable(unit) {
                let move_action = Action::Activate {
                    unit: unit.id,
                    to: Some(pos),
                    effect: Effect::Wait,
                };
                if !actions.contains(&move_action) {
                    actions.push(move_action);
                }

                for effect in self.effects_at(unit, pos) {
                    let action = Action::Activate {
                        unit: unit.id,
                        to: Some(pos),
                        effect,
                    };
                    if !actions.contains(&action) {
                        actions.push(action);
                    }
                }
            }
        }

        actions.push(Action::Pass);
        actions
    }
    pub fn winner(&self) -> Option<Team> {
        match self.outcome {
            Outcome::Won(team) => Some(team),
            Outcome::Playing | Outcome::Draw => None,
        }
    }
    pub fn apply_action(&mut self, action: Action) -> Result<(), GameError> {
        if self.outcome != Outcome::Playing {
            return Err(GameError::Finished);
        }
        if !self.legal_actions().contains(&action) {
            return Err(GameError::IllegalAction);
        }

        self.apply_legal(action, true);
        Ok(())
    }
    // Exercice 3 : une seule transition de tour. record=false évite le coût du journal dans l'IA.
    pub(crate) fn apply_legal(&mut self, action: Action, record: bool) {
        match action {
            Action::Pass => {
                self.last[self.turn.index()] = None;
                if record {
                    self.log
                        .push(format!("{} passe son tour.", self.turn.label()));
                }
            }
            Action::Activate { unit, to, effect } => {
                if let Some(pos) = to {
                    if let Some(source) = self.units.iter_mut().find(|u| u.id == unit && u.alive())
                    {
                        source.pos = pos;
                    }
                }

                let actor_team = self
                    .units
                    .iter()
                    .find(|u| u.id == unit && u.alive())
                    .map(|u| u.team);

                match effect {
                    Effect::Wait => {}
                    Effect::Guard => {
                        if let Some(source) =
                            self.units.iter_mut().find(|u| u.id == unit && u.alive())
                        {
                            source.shield = true;
                            source.special_used = true;
                        }
                    }
                    Effect::Attack { target } => {
                        if let Some(source) = self.units.iter().find(|u| u.id == unit && u.alive())
                        {
                            let damage = source.stats.attack;
                            if let Some(target) =
                                self.units.iter_mut().find(|u| u.id == target && u.alive())
                            {
                                let absorbed = if target.shield { 1 } else { 0 };
                                target.shield = false;
                                target.hp =
                                    target.hp.saturating_sub(damage.saturating_sub(absorbed));
                            }
                        }
                    }
                    Effect::Volley { target } => {
                        if let Some(source) = self.units.iter().find(|u| u.id == unit && u.alive())
                        {
                            let damage = source.stats.attack + 1;
                            if let Some(target) =
                                self.units.iter_mut().find(|u| u.id == target && u.alive())
                            {
                                let absorbed = if target.shield { 1 } else { 0 };
                                target.shield = false;
                                target.hp =
                                    target.hp.saturating_sub(damage.saturating_sub(absorbed));
                            }
                        }
                        if let Some(source) =
                            self.units.iter_mut().find(|u| u.id == unit && u.alive())
                        {
                            source.special_used = true;
                        }
                    }
                    Effect::Charge { target } => {
                        if let Some(source) = self.units.iter().find(|u| u.id == unit && u.alive())
                        {
                            let damage = source.stats.attack + 1;
                            if let Some(target) =
                                self.units.iter_mut().find(|u| u.id == target && u.alive())
                            {
                                let absorbed = if target.shield { 1 } else { 0 };
                                target.shield = false;
                                target.hp =
                                    target.hp.saturating_sub(damage.saturating_sub(absorbed));
                            }
                        }
                        if let Some(source) =
                            self.units.iter_mut().find(|u| u.id == unit && u.alive())
                        {
                            source.special_used = true;
                        }
                    }
                }

                if let Some(team) = actor_team {
                    self.last[team.index()] = Some(unit);
                }
                if record {
                    self.log
                        .push(format!("{} active l’unité {}.", self.turn.label(), unit));
                }
            }
        }

        self.ply = self.ply.saturating_add(1);

        let blue_alive = self.units.iter().any(|u| u.team == Team::Blue && u.alive());
        let red_alive = self.units.iter().any(|u| u.team == Team::Red && u.alive());
        if !blue_alive {
            self.outcome = Outcome::Won(Team::Red);
        } else if !red_alive {
            self.outcome = Outcome::Won(Team::Blue);
        } else {
            if self.ply >= MAX_TURNS {
                self.outcome = Outcome::Draw;
            }
        }
        self.turn = self.turn.other();
    }
    /// Simulation sans historique : l'action doit provenir de legal_actions.
    pub(crate) fn simulated(&self, action: Action) -> Self {
        let mut next = Self {
            log: Vec::new(),
            ..self.clone()
        };
        next.apply_legal(action, false);
        next
    }
}
