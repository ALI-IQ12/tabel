//! Re-solve a changing neighbourhood of scarce lessons, while keeping all
//! unrelated placements fixed only for the lifetime of that search.
use super::*;
use std::collections::{HashMap, HashSet};

pub(crate) fn deficits(a: &School) -> Vec<(usize, usize, usize)> {
    let mut needs: Vec<_> = a.classes.iter().map(|c| c.goals.clone()).collect();
    for l in &a.lessons {
        needs[l.c][l.s] = needs[l.c][l.s].saturating_sub(1);
    }
    let mut v = vec![];
    for (c, counts) in needs.into_iter().enumerate() {
        for (s, n) in counts.into_iter().enumerate() {
            if n > 0 {
                v.push((c, s, n));
            }
        }
    }
    v
}
pub(crate) fn reasons(a: &School, c: usize, s: usize) -> String {
    let mut grid = Grid::new(a);
    for &l in &a.lessons {
        grid.put(l)
    }
    let ts = a.qualifies(c, s);
    if ts.is_empty() {
        return "لا يوجد معلّم مكلّف. راجع تكليف المادة لهذا الصف.".into();
    }
    let mut counts = HashMap::new();
    let mut free = 0;
    for &d in &a.days {
        for p in 0..a.period_limit(c, d) {
            let k = d * 16 + p;
            if grid.slots[c][k].is_some() {
                continue;
            }
            free += 1;
            for &t in &ts {
                match grid.check(
                    Lesson {
                        c,
                        s,
                        t,
                        k,
                        lock: false,
                    },
                    true,
                ) {
                    Ok(()) => {
                        return format!(
                            "موعد متاح مبدئيًا يوم {} في {} مع {}.",
                            DAYS[d], NUM[p], a.teachers[t].name
                        )
                    }
                    Err(r) => *counts.entry(r).or_insert(0usize) += 1,
                }
            }
        }
    }
    if free == 0 {
        return "لا توجد خانة شاغرة في دوام الشعبة. راجع نصابها وأيام الدوام.".into();
    }
    let mut top: Vec<_> = counts.into_iter().collect();
    top.sort_by_key(|(r, n)| (std::cmp::Reverse(*n), *r));
    let labels = top
        .iter()
        .take(2)
        .map(|(r, _)| *r)
        .collect::<Vec<_>>()
        .join("، ");
    format!("عند فحص الخانات الشاغرة ظهر أن {labels}. جرّب نقل حصة أو مراجعة القيد.")
}

#[derive(Default)]
pub(crate) struct Endgame {
    best: Option<usize>,
    since: usize,
    pub passes: usize,
    scope: Option<(School, Tree)>,
}
impl Endgame {
    pub fn threshold(n: usize) -> usize {
        n.div_ceil(20).clamp(3, 12)
    }
    pub fn advance(&mut self, a: &School, round: usize, seed: u32) -> Option<School> {
        let missing = shortage(a);
        if missing == 0 || missing > Self::threshold(a.want()) || a.lessons.is_empty() {
            return None;
        }
        if self.best.is_none_or(|v| missing < v) {
            self.best = Some(missing);
            self.since = round;
            self.scope = None;
        }
        if round.saturating_sub(self.since) < 6 || round % 3 != 0 {
            return None;
        }
        if self.scope.is_none() {
            let mut trial = a.clone();
            let needs = deficits(a);
            let mut rng = seed.max(1);
            let radius = self.passes % 5;
            self.passes += 1;
            let mut free_classes = HashSet::new();
            let mut teachers = HashSet::new();
            let mut windows = HashSet::new();
            for (c, s, _) in needs {
                free_classes.insert(c);
                teachers.extend(a.qualifies(c, s));
                for &d in &a.days {
                    for p in 0..a.period_limit(c, d) {
                        let k = d * 16 + p;
                        if a.at(c, k).is_none() {
                            windows.insert(k);
                        }
                    }
                }
            }
            // A teacher occupying a hole can need an exchange with a third class.
            let mut unlocked = HashSet::new();
            for l in &a.lessons {
                if teachers.contains(&l.t) && windows.contains(&l.k) {
                    unlocked.insert(l.c);
                }
            }
            for l in &mut trial.lessons {
                let adjacent = free_classes.contains(&l.c) || teachers.contains(&l.t);
                let change = windows.contains(&l.k) && adjacent
                    || adjacent && (radius >= 2 || rand(&mut rng) % 4 <= radius as u32)
                    || radius >= 1 && unlocked.contains(&l.c) && rand(&mut rng) % 4 < radius as u32
                    || radius >= 3 && rand(&mut rng) % 5 == 0;
                if !change {
                    l.lock = true;
                }
            }
            let mut tree = Tree::default();
            tree.diversify(seed);
            self.scope = Some((trial, tree));
        }
        let (source, tree) = self.scope.as_mut().unwrap();
        let solution = tree.advance_with_limit(source, 72, 1400);
        if tree.done {
            self.scope = None;
        }
        let mut answer = a.clone();
        answer.lessons = solution?;
        let locks: HashSet<_> = a.lessons.iter().copied().filter(|l| l.lock).collect();
        for l in &mut answer.lessons {
            l.lock = locks.contains(&Lesson { lock: true, ..*l });
        }
        if shortage(&answer) > 0
            || !conflicts(&answer, false).is_empty()
            || locks.iter().any(|l| !answer.lessons.contains(l))
        {
            return None;
        }
        Some(answer)
    }
}

fn signature(a: &School) -> Vec<(usize, usize, usize, usize)> {
    let mut week: Vec<_> = a.lessons.iter().map(|l| (l.c, l.k, l.s, l.t)).collect();
    week.sort_unstable();
    week
}
/// If two priorities converge, explore legal swaps/moves/reassignments.
/// Do not fill unused comparison slots with copies dressed as new solutions.
pub(crate) fn diversify_options(
    choices: &mut [Option<(School, bool)>; 3],
    source: &School,
    weights: [usize; 3],
) {
    let mut seen = HashSet::new();
    let mut reserve = Vec::new();
    for m in 0..3 {
        let Some((a, _)) = &choices[m] else { continue };
        if shortage(a) != 0 || seen.insert(signature(a)) {
            continue;
        }
        if reserve.is_empty() {
            let mut trial = a.clone();
            let mut probes = 0;
            'search: for (i, &l) in a.lessons.iter().enumerate() {
                if l.lock {
                    continue;
                }
                let mut changes: Vec<_> = a
                    .qualifies(l.c, l.s)
                    .into_iter()
                    .filter(|&t| t != l.t)
                    .map(|t| (Lesson { t, ..l }, None))
                    .collect();
                for &d in &a.days {
                    for p in 0..a.period_limit(l.c, d) {
                        let k = 16 * d + p;
                        if k == l.k {
                            continue;
                        }
                        let swap = a.lessons.iter().position(|x| x.c == l.c && x.k == k);
                        if swap.is_some_and(|j| {
                            a.lessons[j].lock
                                || j < i
                                || (a.lessons[j].t == l.t && a.lessons[j].s == l.s)
                        }) {
                            continue;
                        }
                        changes.push((Lesson { k, ..l }, swap));
                    }
                }
                for (new, other) in changes {
                    probes += 1;
                    trial.lessons[i] = new;
                    if let Some(j) = other {
                        trial.lessons[j].k = l.k
                    }
                    if conflicts(&trial, false).is_empty() {
                        reserve.push(trial.clone());
                    }
                    trial.lessons[i] = l;
                    if let Some(j) = other {
                        trial.lessons[j] = a.lessons[j]
                    }
                    if probes >= 360 || reserve.len() >= 18 {
                        break 'search;
                    }
                }
            }
        }
        if let Some((idx, _)) = reserve
            .iter()
            .enumerate()
            .filter(|(_, s)| !seen.contains(&signature(s)))
            .min_by_key(|(_, s)| preference_score(s, source, m, weights))
        {
            let selected = reserve.swap_remove(idx);
            seen.insert(signature(&selected));
            choices[m] = Some((selected, false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rescue_multiple_missing_after_stall_preserves_locks() {
        assert_eq!(Endgame::threshold(181), 10);
        let mut a = School::sample();
        let pin = a.lessons[0];
        assert!(pin.lock);
        a.lessons.truncate(177);
        assert_eq!(shortage(&a), 3);
        assert_eq!(deficits(&a).iter().map(|e| e.2).sum::<usize>(), 3);
        let mut state = Endgame::default();
        for i in 0..6 {
            assert!(state.advance(&a, i, 897).is_none());
        }
        assert_eq!(state.passes, 0);
        let solved = (6..700)
            .find_map(|i| state.advance(&a, i, 897 + i as u32))
            .unwrap();
        assert!(state.passes > 0);
        assert!(solved.lessons.contains(&pin));
        assert_eq!(shortage(&solved), 0);
        assert!(conflicts(&solved, false).is_empty());
        assert_eq!(
            solved.lessons.iter().filter(|l| l.lock).count(),
            a.lessons.iter().filter(|l| l.lock).count()
        );
    }
    #[test]
    fn comparison_variants_are_all_real_and_distinct() {
        let a = School::sample();
        let mut v = std::array::from_fn(|_| Some((a.clone(), false)));
        diversify_options(&mut v, &a, [1, 1, 1]);
        let mut seen = HashSet::new();
        for entry in v {
            let s = entry.unwrap().0;
            assert!(seen.insert(signature(&s)));
            assert!(conflicts(&s, false).is_empty());
            assert_eq!(shortage(&s), 0);
            assert!(a
                .lessons
                .iter()
                .filter(|l| l.lock)
                .all(|l| s.lessons.contains(l)));
        }
    }
}
