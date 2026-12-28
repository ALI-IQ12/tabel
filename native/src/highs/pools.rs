//! Exact per-period assignment model. The expanded model creates a separate
//! binary for each class × subject × time × teacher combination. Here, two
//! lesson options share a pool only when they have the same time AND exactly
//! the same available, qualified teachers after applying locks and bans.
//! For overlapping lists we first use exact matching by period.
//! If its subset family gets too large, keep the original formulation.
//! For a pool P, sum(selected lessons) + sum(unused teachers) = |P|.
//! Every selected lesson can therefore be matched to a distinct selected
//! teacher. Teacher limits couple the pools and the different times.
//! All coefficients remain +1, including for the Android CP-SAT bridge.
use super::*;
mod matching;

pub(crate) fn use_pools(a: &School) -> bool {
    a.classes.iter().enumerate().any(|(c, cl)| {
        cl.goals.iter().enumerate().any(|(s, &g)| {
            g > 0
                && a.teachers
                    .iter()
                    .filter(|t| t.qualified(c, s))
                    .nth(1)
                    .is_some()
        })
    })
}

#[derive(Default)]
struct Matrix {
    lo: Vec<f64>,
    hi: Vec<f64>,
    start: Vec<i32>,
    index: Vec<i32>,
}
impl Matrix {
    fn bound(&mut self, idx: &[i32], lo: usize, hi: usize) -> Result<(), Stop> {
        if lo > idx.len() || lo > hi {
            return Err(Stop::Infeasible);
        }
        if lo == 0 && hi >= idx.len() {
            return Ok(());
        }
        if self.lo.len() >= 30000 || self.index.len() + idx.len() > 350000 {
            return Err(Stop::Size);
        }
        self.start.push(self.index.len() as i32);
        self.lo.push(lo as f64);
        self.hi.push(hi.min(idx.len()) as f64);
        self.index.extend_from_slice(idx);
        Ok(())
    }
}

pub(super) fn solve(
    a: &School,
    warm: &HashSet<Lesson>,
    engine: &Engine,
    started: std::time::Instant,
    millis: i32,
    nodes: i32,
) -> Result<School, Stop> {
    match build(a, warm, engine, started, millis, nodes, true) {
        Err(Stop::Size) => build(a, warm, engine, started, millis, nodes, false),
        result => result,
    }
}
fn build(
    a: &School,
    warm: &HashSet<Lesson>,
    engine: &Engine,
    started: std::time::Instant,
    millis: i32,
    nodes: i32,
    matching: bool,
) -> Result<School, Stop> {
    let mut cells = BTreeMap::new();
    let mut busy = HashSet::new();
    for &l in a.lessons.iter().filter(|l| l.lock) {
        cells.insert((l.c, l.k), l);
        busy.insert((l.t, l.k));
    }
    let mut rows = Rows::default();
    let mut groups = BTreeMap::<(usize, Vec<usize>), Vec<i32>>::new();
    let mut staff_columns = 0;
    let mut options = Vec::new();
    let mut lower = Vec::new();
    let mut hint = Vec::new();
    let allow_hint = matches!(engine, Engine::CpSat(..));
    let preferred: BTreeMap<_, _> = warm.iter().map(|l| ((l.c, l.s, l.k), l.t)).collect();
    for (c, cl) in a.classes.iter().enumerate() {
        let must = usize::from(layout::full_week(a, c));
        for (s, &goal) in cl.goals.iter().enumerate().filter(|(_, n)| **n > 0) {
            let qualified = a.qualifies(c, s);
            let (cap, coverage) = a.rule(c, s);
            let late = a.late_repeat(c, s);
            let first = options.len();
            for &d in &a.days {
                let begin = options.len();
                let covered = coverage.contains(&d);
                for p in 0..a.period_limit(c, d) {
                    if a.subjects[s].forbidden(c, d, p) {
                        continue;
                    }
                    let k = 16 * d + p;
                    let pin = cells.get(&(c, k));
                    let teachers = if let Some(l) = pin {
                        if l.s != s {
                            continue;
                        }
                        vec![l.t]
                    } else {
                        qualified
                            .iter()
                            .copied()
                            .filter(|&t| {
                                !busy.contains(&(t, k)) && a.teachers[t].available(c, s, k)
                            })
                            .collect()
                    };
                    if teachers.is_empty() {
                        continue;
                    }
                    let i = options.len() as i32;
                    if i >= 30000 || rows.nnz > 350000 || rows.map.len() > 30000 {
                        return Err(Stop::Size);
                    }
                    let l = Lesson {
                        c,
                        s,
                        k,
                        t: teachers[0],
                        lock: pin.is_some(),
                    };
                    if allow_hint && preferred.contains_key(&(c, s, k)) {
                        hint.push(i);
                    }
                    // Enforce the column limit as we build the keys, before
                    // allocating all distinct teacher sets on a small device.
                    let width = teachers.len();
                    groups
                        .entry((k, teachers))
                        .or_insert_with(|| {
                            staff_columns += width;
                            Vec::new()
                        })
                        .push(i);
                    if staff_columns + options.len() + 1 > 30000 {
                        return Err(Stop::Size);
                    }
                    options.push(l);
                    lower.push(if l.lock { 1.0 } else { 0.0 });
                    rows.lesson(a, &l, i, must, cap, covered, late);
                }
                if covered && begin == options.len() {
                    return Err(Stop::Infeasible);
                }
            }
            if options.len() - first < goal {
                return Err(Stop::Infeasible);
            }
        }
    }
    let mut matrix = Matrix::default();
    for (_, (min, max, idx)) in rows.map {
        matrix.bound(&idx, min, max)?;
    }
    let mut staff = Rows::default();
    let mut pools = Vec::with_capacity(groups.len());
    let periods = if matching {
        Some(matching::hall(
            groups,
            a,
            &mut matrix,
            &mut staff,
            &mut lower,
        )?)
    } else {
        for ((k, teachers), mut idx) in groups {
            let offset = lower.len();
            if offset + teachers.len() > 30000 {
                return Err(Stop::Size);
            }
            let lessons = idx.len();
            for &t in &teachers {
                let j = lower.len() as i32;
                staff.teacher(a, t, k, j);
                lower.push(0.);
                idx.push(j);
            }
            matrix.bound(&idx, teachers.len(), teachers.len())?;
            idx.truncate(lessons);
            pools.push((idx, teachers, offset));
        }
        None
    };
    // Transform bounds on teaching assignments to bounds on their complements.
    let exact = a.teachers.iter().all(|t| t.load > 0)
        && a.teachers.iter().map(|t| t.load).sum::<usize>() == a.want();
    if matching && exact {
        matching::tighten(a, &mut staff)?;
    }
    for (key, (min, max, idx)) in staff.map {
        let min = if exact && matches!(key, Key::Week(_)) {
            max
        } else {
            min
        };
        if min > idx.len() {
            return Err(Stop::Infeasible);
        }
        matrix.bound(&idx, idx.len().saturating_sub(max), idx.len() - min)?;
    }
    if let Some(periods) = &periods {
        matching::occupancy(a, &mut matrix, periods, &options)?;
    }
    matrix.start.push(matrix.index.len() as i32);
    let answer = invoke(
        engine,
        started,
        millis,
        nodes,
        true,
        &vec![0.; lower.len()],
        &lower,
        &vec![1.; lower.len()],
        &matrix.lo,
        &matrix.hi,
        &matrix.start,
        &matrix.index,
        &vec![1.; matrix.index.len()],
        &hint,
    )?;
    let mut result = a.clone();
    result.approved = false;
    result.lessons.clear();
    if let Some(periods) = periods {
        matching::decode(periods, &answer, &options, &preferred, &mut result)?;
    }
    for (idx, teachers, offset) in pools {
        let mut selected = teachers
            .into_iter()
            .enumerate()
            .filter_map(|(j, t)| (answer[offset + j] < 0.5).then_some(t))
            .collect::<Vec<_>>();
        let mut pending = vec![];
        for i in idx
            .into_iter()
            .map(|i| i as usize)
            .filter(|&i| answer[i] > 0.5)
        {
            let mut l = options[i];
            if let Some(pos) = preferred
                .get(&(l.c, l.s, l.k))
                .and_then(|t| selected.iter().position(|v| v == t))
            {
                l.t = selected.swap_remove(pos);
                result.lessons.push(l);
            } else {
                pending.push(l);
            }
        }
        if selected.len() != pending.len() {
            return Err(Stop::Invalid);
        }
        for (mut l, t) in pending.into_iter().zip(selected) {
            l.t = t;
            result.lessons.push(l);
        }
    }
    if result.lessons.len() != a.want()
        || shortage(&result) != 0
        || cells.values().any(|p| !result.lessons.contains(p))
        || !conflicts(&result, false).is_empty()
    {
        return Err(Stop::Invalid);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> School {
        let mut a = School::sample();
        a.lessons.clear();
        a.days = vec![0];
        a.periods = 2;
        a.times.clear();
        a.classes.truncate(3);
        for c in &mut a.classes {
            c.goals.fill(0);
            c.goals[1] = 2;
            c.limits.fill(2);
        }
        a.teachers.truncate(3);
        for t in &mut a.teachers {
            t.subjects = vec![1];
            t.classes.clear();
            t.load = 2;
            t.max = 2;
            t.chain = 2;
            t.off.clear();
        }
        assert!(a.verify() && use_pools(&a));
        a
    }

    fn solve_with(a: &School, cp: bool) -> Result<School, Stop> {
        let job = if cp {
            Job::cp_sat(a.clone(), a.lessons.clone(), 3000, 0)
        } else {
            Job::launch(
                a.clone(),
                a.lessons.clone(),
                3000,
                Goal::Feasible { max_changes: None },
                30000,
            )
        }
        .unwrap();
        job.rx.recv().unwrap()
    }

    #[test]
    fn identical_and_overlapping_sets_respect_scoped_bans_and_pins() {
        let mut a = fixture();
        let pin = Lesson {
            c: 0,
            s: 1,
            k: 0,
            t: 1,
            lock: true,
        };
        a.lessons.push(pin);
        a.teachers[0].scoped.push((1, Some(1), Some(1)));
        a.teachers[1].scoped.push((1, Some(1), Some(1)));
        a.teachers[2].scoped.push((0, Some(2), Some(1)));
        for cp in [false, true] {
            let b = solve_with(&a, cp).unwrap();
            assert_eq!(b.lessons.len(), 6);
            assert!(b.lessons.contains(&pin));
            assert_eq!(b.at(2, 0).unwrap().t, 0);
            assert_eq!(b.at(1, 1).unwrap().t, 2);
            assert!(conflicts(&b, false).is_empty());
        }
    }

    #[test]
    fn different_pools_cannot_both_spend_the_same_teacher() {
        let mut a = fixture();
        // Three classes share two teachers in the first period, with
        // overlapping eligibility sets {0}, {0,1}, {1}.
        a.teachers[2].off.push(0);
        a.teachers[1].scoped.push((0, Some(0), None));
        a.teachers[0].scoped.push((0, Some(2), None));
        for t in &mut a.teachers {
            t.load = 0;
        }
        for cp in [false, true] {
            assert!(matches!(solve_with(&a, cp), Err(Stop::Infeasible)));
        }
    }

    #[test]
    fn optional_slots_and_chain_limits_do_not_force_a_full_load() {
        let mut a = fixture();
        a.classes.truncate(2);
        a.classes[1].goals[1] = 1;
        a.teachers[0].chain = 1;
        a.teachers[0].load = 0;
        a.teachers[1].max = 1;
        a.teachers[2].off.push(1);
        a.subjects[1].bans.push((1, Some(1), Some(0)));
        for cp in [false, true] {
            let out = solve_with(&a, cp).unwrap();
            assert_eq!(out.lessons.len(), 3);
            assert!(out.at(1, 1).is_none());
            assert_eq!(
                out.lessons
                    .iter()
                    .map(|l| l.t)
                    .collect::<HashSet<_>>()
                    .len(),
                3
            );
        }
    }
}
