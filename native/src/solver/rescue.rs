//! Complement the greedy builder with a restricted rebuild and a resumable
//! finite-domain search. Neither strategy alters the school's hard constraints.
use super::*;

/// Unassign a small, related set of movable lessons. Seed the next pass with
/// all other assignments. The caller scores the entire result against the original.
pub fn rebuild_area(best: &School, mut seed: u32) -> Vec<Lesson> {
    let mut source = best.clone();
    let mut needs = Vec::new();
    for (c, cl) in best.classes.iter().enumerate() {
        for (s, &n) in cl.goals.iter().enumerate() {
            if n > best.count(c, s) {
                needs.push((c, s))
            }
        }
    }
    if needs.is_empty() {
        return source.lessons;
    }
    let (c, s) = needs[rand(&mut seed) as usize % needs.len()];
    let teachers = best.qualifies(c, s);
    let mut openings = Vec::new();
    for &d in &best.days {
        for p in 0..best.period_limit(c, d) {
            let k = d * 16 + p;
            if !best.subjects[s].blocked.contains(&p)
                && !best.at(c, k).is_some_and(|l| l.lock)
                && teachers
                    .iter()
                    .any(|&t| best.teachers[t].available(c, s, k))
            {
                openings.push(k)
            }
        }
    }
    if openings.is_empty() {
        return source.lessons;
    }
    let k = openings[rand(&mut seed) as usize % openings.len()];
    source.lessons.retain(|l| {
        if l.lock {
            return true;
        }
        let related = l.c == c || teachers.contains(&l.t);
        !(related
            && (l.k == k
                || l.k / 16 == k / 16 && rand(&mut seed) % 3 == 0
                || rand(&mut seed) % 9 == 0))
    });
    attempt(&source, seed.max(1), 0, true)
}

#[derive(Default)]
pub struct Tree {
    choices: Vec<Vec<Lesson>>,
    trail: Vec<Lesson>,
    pub nodes: usize,
    pub done: bool,
    max_moved: Option<usize>,
    seed: u32,
}
impl Tree {
    pub(crate) fn diversify(&mut self, seed: u32) {
        self.seed = seed.max(1);
    }
    pub(crate) fn nearby(max_moved: usize) -> Self {
        Self {
            max_moved: Some(max_moved),
            ..Default::default()
        }
    }
    // Compare subject positions. A different qualified teacher at the
    // same time is permitted in this phase of the original solver.
    fn within_radius(&self, g: &Grid, complete: bool) -> bool {
        let Some(max) = self.max_moved else {
            return true;
        };
        let moved =
            g.a.lessons
                .iter()
                .filter(|l| match g.slots[l.c][l.k] {
                    Some(now) => now.s != l.s,
                    None => complete || g.counts[l.c][l.s] >= g.a.classes[l.c].goals[l.s],
                })
                .take(max + 1)
                .count();
        moved <= max
    }

    // Each level chooses the outstanding requirement with the fewest spare
    // time slots. Equal-subject placements are ordered by slot to avoid
    // exploring permutations of identical lessons.
    fn branches(&self, g: &Grid, prior: &std::collections::HashSet<Lesson>) -> Option<Vec<Lesson>> {
        let a = g.a;
        let mut minimum = (usize::MAX, usize::MAX);
        let mut chosen = None;
        for (c, cl) in a.classes.iter().enumerate() {
            for (s, &goal) in cl.goals.iter().enumerate() {
                let need = goal.saturating_sub(g.counts[c][s]);
                if need == 0 {
                    continue;
                }
                let after = self
                    .trail
                    .iter()
                    .rev()
                    .find(|l| l.c == c && l.s == s)
                    .map(|l| l.k);
                let mut moves = Vec::new();
                let mut slots = 0;
                for &d in &a.days {
                    let mut possible = false;
                    for p in 0..a.period_limit(c, d) {
                        let k = d * 16 + p;
                        if after.is_some_and(|last| k <= last) || g.slots[c][k].is_some() {
                            continue;
                        }
                        let before = moves.len();
                        for &t in &g.rules[c][s].teachers {
                            let l = Lesson {
                                c,
                                s,
                                t,
                                k,
                                lock: false,
                            };
                            if g.check(l, true).is_ok() {
                                moves.push(l)
                            }
                        }
                        if before < moves.len() {
                            slots += 1;
                            possible = true;
                        }
                    }
                    if !possible && g.rules[c][s].days.contains(&d) && g.daily[c][s][d] == 0 {
                        return Some(vec![]);
                    }
                }
                if slots < need {
                    return Some(vec![]);
                }
                let score = (slots - need, moves.len());
                if score < minimum {
                    minimum = score;
                    moves.sort_by_key(|l| {
                        (
                            prior.contains(l),
                            std::cmp::Reverse(if self.seed == 0 {
                                l.k as u32
                            } else {
                                let mut key = self.seed
                                    ^ (l.k as u32 * 331
                                        + l.t as u32 * 67
                                        + l.s as u32 * 47
                                        + l.c as u32);
                                rand(&mut key)
                            }),
                            std::cmp::Reverse(g.loads[l.t]),
                        )
                    });
                    chosen = Some(moves)
                }
            }
        }
        chosen
    }
    /// A resource limit is never reported as a proof of infeasibility.
    pub fn advance(&mut self, a: &School, budget: usize) -> Option<Vec<Lesson>> {
        self.advance_with_limit(a, budget, 600_000)
    }
    pub(crate) fn advance_with_limit(
        &mut self,
        a: &School,
        budget: usize,
        node_limit: usize,
    ) -> Option<Vec<Lesson>> {
        if self.done {
            return None;
        }
        if a.want() > 1200 || a.classes.len().saturating_mul(a.subjects.len()) > 2500 {
            self.done = true;
            return None;
        }
        let mut grid = Grid::new(a);
        for &l in a.lessons.iter().filter(|l| l.lock).chain(&self.trail) {
            if grid.check(l, false).is_err() {
                self.done = true;
                return None;
            }
            grid.put(l);
        }
        let prior = a.lessons.iter().copied().collect();
        let until = std::time::Instant::now() + std::time::Duration::from_millis(7);
        for _ in 0..budget {
            if self.nodes >= node_limit || self.choices.iter().map(Vec::len).sum::<usize>() > 250000
            {
                self.done = true;
                break;
            }
            self.nodes += 1;
            let next = if self.within_radius(&grid, false) {
                self.branches(&grid, &prior)
            } else {
                Some(vec![])
            };
            match next {
                None => {
                    let mut candidate = a.clone();
                    candidate.lessons = grid.list();
                    if self.within_radius(&grid, true)
                        && shortage(&candidate) == 0
                        && conflicts(&candidate, false).is_empty()
                    {
                        self.done = true;
                        return Some(candidate.lessons);
                    }
                    self.choices.push(Vec::new());
                }
                Some(children) => self.choices.push(children),
            }
            loop {
                let Some(branches) = self.choices.last_mut() else {
                    self.done = true;
                    return None;
                };
                if let Some(next) = branches.pop() {
                    grid.put(next);
                    self.trail.push(next);
                    break;
                }
                self.choices.pop();
                if let Some(prev) = self.trail.pop() {
                    grid.pop(prev)
                }
            }
            if std::time::Instant::now() >= until {
                break;
            }
        }
        None
    }
}
