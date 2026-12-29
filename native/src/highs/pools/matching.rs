use super::*;

// Every maximum here is an upper bound: we ignore competition with other
// teachers for the same lessons. Only turn a slot into a requirement if even
// that optimistic weekly capacity would fall short without it.
pub(in crate::highs) fn tighten(a: &School, staff: &mut Rows) -> Result<(), Stop> {
    let mut slots = vec![[0u16; 7]; a.teachers.len()];
    for key in staff.map.keys() {
        if let Key::Teacher(t, k) = *key {
            slots[t][k / 16] |= 1 << (k % 16);
        }
    }
    for (t, teacher) in a.teachers.iter().enumerate() {
        let limits = slots[t].map(|mask| crate::capacity::usable(teacher, mask));
        let weekly = limits.iter().sum::<usize>();
        if weekly < teacher.load {
            return Err(Stop::Infeasible);
        }
        let slack = weekly - teacher.load;
        for &d in &a.days {
            let min = limits[d].saturating_sub(slack);
            if let Some(row) = staff.map.get_mut(&Key::Daily(t, d)) {
                row.0 = min;
                row.1 = limits[d];
            }
            if min == 0 {
                continue;
            }
            for p in 0..a.periods {
                if slots[t][d] & (1 << p) == 0 {
                    continue;
                }
                let key = Key::Teacher(t, 16 * d + p);
                if let Some(row) = staff.map.get_mut(&key) {
                    if crate::capacity::usable(teacher, slots[t][d] & !(1 << p)) < min {
                        row.0 = 1;
                    }
                }
            }
        }
    }
    Ok(())
}

type Group = (Vec<usize>, Vec<i32>);
// Hall's condition: among the selected lessons, at most |U| minus the
// unavailable staff can have their entire teacher list inside U. It suffices
// to check unions of whole lists. Disjoint components never
// interfere, which also keeps the union families small.
pub(super) struct Period {
    groups: Vec<Group>,
    cols: BTreeMap<usize, i32>,
}
pub(super) fn hall(
    groups: BTreeMap<(usize, Vec<usize>), Vec<i32>>,
    a: &School,
    matrix: &mut Matrix,
    staff: &mut Rows,
    lower: &mut Vec<f64>,
) -> Result<Vec<Period>, Stop> {
    let mut periods: BTreeMap<usize, Vec<Group>> = BTreeMap::new();
    for ((k, teachers), ids) in groups {
        periods.entry(k).or_default().push((teachers, ids));
    }
    let mut matches = vec![];
    for (k, mut pending) in periods {
        let mut cols = BTreeMap::new();
        let mut all = vec![];
        for (teachers, _) in &pending {
            for &t in teachers {
                if cols.contains_key(&t) {
                    continue;
                }
                if lower.len() >= 30000 {
                    return Err(Stop::Size);
                }
                let j = lower.len() as i32;
                lower.push(0.);
                staff.teacher(a, t, k, j);
                cols.insert(t, j);
            }
        }
        while let Some((ts, idx)) = pending.pop() {
            let mut connected = ts
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>();
            let mut part = vec![(ts, idx)];
            while let Some(i) = pending
                .iter()
                .position(|(q, _)| q.iter().any(|t| connected.contains(t)))
            {
                let g = pending.swap_remove(i);
                connected.extend(g.0.iter().copied());
                part.push(g);
                if part.len() > 64 {
                    return Err(Stop::Size);
                }
            }
            let mut sets = std::collections::BTreeSet::<Vec<usize>>::new();
            for (teachers, _) in &part {
                let mut unions = Vec::new();
                for u in &sets {
                    let mut joint = u.clone();
                    joint.extend_from_slice(teachers);
                    joint.sort_unstable();
                    joint.dedup();
                    unions.push(joint);
                }
                sets.insert(teachers.clone());
                sets.extend(unions);
                if sets.len() > 128 {
                    return Err(Stop::Size);
                }
            }
            for u in sets {
                let mut ids = u.iter().map(|t| cols[t]).collect::<Vec<_>>();
                for (q, x) in &part {
                    if q.iter().all(|t| u.binary_search(t).is_ok()) {
                        ids.extend_from_slice(x);
                    }
                }
                matrix.bound(
                    &ids,
                    if u.len() == connected.len() {
                        u.len()
                    } else {
                        0
                    },
                    u.len(),
                )?;
            }
            all.append(&mut part);
        }
        matches.push(Period { groups: all, cols });
    }
    Ok(matches)
}
fn augment(i: usize, adj: &[Vec<usize>], owner: &mut [Option<usize>], seen: &mut [bool]) -> bool {
    for &t in &adj[i] {
        if seen[t] {
            continue;
        }
        seen[t] = true;
        if owner[t].is_none_or(|other| augment(other, adj, owner, seen)) {
            owner[t] = Some(i);
            return true;
        }
    }
    false
}

// The number of staff teaching at a time equals the number of occupied
// sections. Only full sections force a lower bound, even for flexible days.
pub(super) fn occupancy(
    a: &School,
    matrix: &mut Matrix,
    periods: &[Period],
    options: &[Lesson],
) -> Result<(), Stop> {
    let mut bounds = [(0usize, 0usize); 112];
    for (c, cl) in a.classes.iter().enumerate() {
        if cl.goals.iter().all(|&n| n == 0) {
            continue;
        }
        let full = layout::full_week(a, c);
        for &d in &a.days {
            for p in 0..a.period_limit(c, d) {
                bounds[d * 16 + p].0 += usize::from(full);
                bounds[d * 16 + p].1 += 1;
            }
        }
    }
    let mut columns = vec![Vec::new(); 112];
    for period in periods {
        let k = options[period.groups[0].1[0] as usize].k;
        columns[k].extend(period.cols.values().copied());
    }
    for &d in &a.days {
        for p in 0..a.periods {
            let k = d * 16 + p;
            let (min, max) = bounds[k];
            let ids = &columns[k];
            if min > ids.len() {
                return Err(Stop::Infeasible);
            }
            matrix.bound(ids, ids.len().saturating_sub(max), ids.len() - min)?;
        }
    }
    Ok(())
}

pub(super) fn decode(
    pools: Vec<Period>,
    answer: &[f64],
    options: &[Lesson],
    preferred: &BTreeMap<(usize, usize, usize), usize>,
    result: &mut School,
) -> Result<(), Stop> {
    for Period { groups: part, cols } in pools {
        let mut chosen = vec![];
        let mut adj = vec![];
        for (teachers, idx) in part {
            let eligible: Vec<_> = teachers
                .into_iter()
                .filter(|t| answer[cols[t] as usize] < 0.5)
                .collect();
            for j in idx
                .into_iter()
                .map(|i| i as usize)
                .filter(|&i| answer[i] > 0.5)
            {
                let l = options[j];
                let mut choices = eligible.clone();
                if let Some(pos) = preferred
                    .get(&(l.c, l.s, l.k))
                    .and_then(|want| choices.iter().position(|t| t == want))
                {
                    choices.swap(0, pos);
                }
                chosen.push(l);
                adj.push(choices);
            }
        }
        let mut owner = vec![None; result.teachers.len()];
        let mut seen = vec![false; result.teachers.len()];
        for i in (0..chosen.len()).rev() {
            seen.fill(false);
            if !augment(i, &adj, &mut owner, &mut seen) {
                return Err(Stop::Invalid);
            }
        }
        for (t, i) in owner.into_iter().enumerate() {
            if let Some(i) = i {
                result.lessons.push(Lesson { t, ..chosen[i] });
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn single_period(n: usize) -> School {
        let mut a = School::sample();
        a.periods = 1;
        a.times.clear();
        a.days = vec![0];
        a.lessons.clear();
        a.classes.resize(n, a.classes[0].clone());
        for cl in &mut a.classes {
            cl.goals.fill(0);
            cl.goals[1] = 1;
            cl.limits.fill(1);
        }
        a.teachers.resize(n, a.teachers[0].clone());
        for t in &mut a.teachers {
            t.classes.clear();
            t.subjects = vec![1];
            t.load = 1;
            t.max = 1;
            t.chain = 1;
            t.off.clear();
            t.restricted = true;
            t.allowed.clear();
        }
        a
    }

    #[test]
    fn all_three_by_three_availability_graphs_agree_with_enumeration() {
        let mut a = single_period(3);
        for graph in 0..512usize {
            for (t, teacher) in a.teachers.iter_mut().enumerate() {
                teacher.allowed = (0..3)
                    .filter(|&c| graph & (1 << (3 * c + t)) != 0)
                    .map(|c| (c, 1))
                    .collect();
            }
            let possible = (0..3).any(|i| {
                (0..3).any(|j| {
                    i != j
                        && (0..3).any(|k| {
                            k != j
                                && k != i
                                && [i, j, k]
                                    .into_iter()
                                    .enumerate()
                                    .all(|(c, t)| graph & (1 << (3 * c + t)) != 0)
                        })
                })
            });
            let token = unsafe { jadwali_cp_new() };
            assert!(!token.is_null());
            let engine = Engine::CpSat(Arc::new(Token(token)), 0);
            let result = build(
                &a,
                &HashSet::new(),
                &engine,
                std::time::Instant::now(),
                3000,
                0,
                true,
            );
            assert_eq!(result.is_ok(), possible, "graph {graph:#b}");
            if let Err(reason) = result {
                assert_eq!(reason, Stop::Infeasible);
            }
        }
    }

    #[test]
    fn broad_overlaps_fall_back_without_rejecting_a_valid_timetable() {
        // Eight lists share teacher 0 and have one unique teacher each.
        // Their 255 possible nonempty unions exceed the matching cut budget.
        let mut a = single_period(8);
        a.teachers.push(a.teachers[0].clone());
        for c in 0..8 {
            a.teachers[0].allowed.push((c, 1));
            a.teachers[c + 1].allowed.push((c, 1));
        }
        let engine = Engine::CpSat(Arc::new(Token(unsafe { jadwali_cp_new() })), 0);
        let warm = HashSet::new();
        assert!(matches!(
            build(&a, &warm, &engine, std::time::Instant::now(), 3000, 0, true),
            Err(Stop::Size)
        ));
        let b = solve(&a, &warm, &engine, std::time::Instant::now(), 3000, 0).unwrap();
        assert_eq!(b.lessons.len(), 8);
        assert!(conflicts(&b, false).is_empty());
    }
}
