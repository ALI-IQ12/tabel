//! Quality pass only. Each alternative is a whole teacher day. Equality
//! links preserve the actual lessons and every constraint in the base model.
use super::*;
use quality::Quality;
fn gaps(m: u16) -> u32 {
    if m == 0 {
        0
    } else {
        16 - m.leading_zeros() - m.trailing_zeros() - m.count_ones()
    }
}
pub(super) fn build(
    a: &School,
    cols: &[Lesson],
    best: &HashSet<Lesson>,
    hint: &mut Vec<i32>,
) -> Result<Quality, Stop> {
    if a.periods > 9 || a.teachers.len() > 48 || best.len() != a.want() {
        return Err(Stop::Size);
    }
    let mut q = Quality::empty(cols.len());
    let mut slots = vec![[0u16; 7]; a.teachers.len()];
    let mut fixed = slots.clone();
    let mut current = slots.clone();
    let mut index = vec![vec![Vec::new(); 112]; a.teachers.len()];
    for (j, l) in cols.iter().enumerate() {
        let d = l.k / 16;
        let b = 1 << (l.k % 16);
        index[l.t][l.k].push(j as i32);
        slots[l.t][d] |= b;
        if l.lock {
            fixed[l.t][d] |= b
        }
        if best.contains(l) {
            current[l.t][d] |= b
        }
    }
    let peak = current
        .iter()
        .flatten()
        .map(|&m| gaps(m))
        .max()
        .unwrap_or_default();
    // Every teacher with a domain at a saturated period must be present.
    for &d in &a.days {
        for p in 0..a.periods {
            let need = (0..a.classes.len())
                .filter(|&c| layout::full_week(a, c) && a.period_limit(c, d) > p)
                .count();
            if slots.iter().filter(|v| v[d] & (1 << p) != 0).count() == need {
                for (v, f) in slots.iter().zip(&mut fixed) {
                    f[d] |= v[d] & (1 << p);
                }
            }
        }
    }
    let exact = a.teachers.iter().all(|v| v.load > 0)
        && a.teachers.iter().map(|v| v.load).sum::<usize>() == a.want();
    let mut warm = vec![];
    for (t, teacher) in a.teachers.iter().enumerate() {
        let limits = slots[t].map(|m| crate::capacity::usable(teacher, m));
        let slack = if exact {
            limits.iter().sum::<usize>().saturating_sub(teacher.load)
        } else {
            usize::MAX
        };
        for &d in &a.days {
            let min = limits[d].saturating_sub(slack);
            let mut choices = vec![];
            let mut at = vec![vec![]; a.periods];
            let free = slots[t][d] & !fixed[t][d];
            let mut sub = free;
            loop {
                let m = sub | fixed[t][d];
                let n = m.count_ones() as usize;
                let holes = gaps(m);
                if n >= min && holes <= peak && n == crate::capacity::usable(teacher, m) {
                    let id = q.variable((holes * 10000 + holes * holes) as f64, 1);
                    choices.push(id);
                    if m == current[t][d] {
                        warm.push(id);
                    }
                    for (p, ids) in at.iter_mut().enumerate() {
                        if m & (1 << p) != 0 {
                            ids.push(id);
                        }
                    }
                }
                if sub == 0 {
                    break;
                }
                sub = (sub - 1) & free;
            }
            if choices.is_empty() {
                return Err(Stop::Size);
            }
            q.constraint(choices, vec![], 1., 1.)?;
            for (p, ids) in at.into_iter().enumerate() {
                let tasks = std::mem::take(&mut index[t][d * 16 + p]);
                if !tasks.is_empty() {
                    q.constraint(tasks, ids, 0., 0.)?;
                }
            }
        }
    }
    hint.extend(warm);
    Ok(q)
}
#[test]
fn attendance_cost_ignores_edges() {
    assert_eq!(gaps(0), 0);
    assert_eq!(gaps(0b0111100), 0);
    assert_eq!(gaps(0b0101001), 3);
}

// Re-optimise one day at a time, then allow exchanges between two days.
// The temporary bounds exist only inside the worker, never in its result.
pub(super) fn refine(
    a: &School,
    warm: &[Lesson],
    engine: &Engine,
    ms: i32,
    goal: Goal,
    nodes: i32,
    stop: &std::sync::atomic::AtomicBool,
) -> Result<School, Stop> {
    use crate::solver::indicators;
    let start = std::time::Instant::now();
    let left = || ms.saturating_sub(start.elapsed().as_millis() as i32);
    let mut best = a.clone();
    best.lessons = warm.to_vec();
    best.approved = false;
    if ms < 500
        || a.days.len() < 3
        || a.classes.len() > 18
        || !best.verify()
        || shortage(&best) != 0
        || a.lessons.iter().any(|l| l.lock && !warm.contains(l))
        || !conflicts(&best, false).is_empty()
    {
        return run(a, warm, engine, left(), goal, nodes);
    }
    let mut score = indicators(&best);
    let mut days = a.days.clone();
    let mut loads = [0; 7];
    let mut free = 0;
    for t in &a.teachers {
        for &d in &days {
            for p in 0..a.periods {
                free += usize::from(!t.off.contains(&(d * 16 + p)));
            }
        }
    }
    // If even the maximum number of openings is close to the load, make
    // the whole week available for rare multi-day cycles immediately.
    if free * 5 <= a.want() * 7 {
        return run(a, warm, engine, left(), goal, nodes);
    }
    let until = start + std::time::Duration::from_millis((ms as u64 / 3).min(500));
    let mut candidate = best.clone();
    candidate.lessons = crate::solver::exchange::walk(&best, until, stop);
    let next = indicators(&candidate);
    if next[0] < score[0]
        && next[1] <= score[1]
        && shortage(&candidate) == 0
        && conflicts(&candidate, false).is_empty()
    {
        best = candidate;
        score = next;
    }
    for t in 0..a.teachers.len() {
        let mut busy = [0; 7];
        for l in best.lessons.iter().filter(|l| l.t == t) {
            busy[l.k / 16] |= 1 << (l.k % 16);
        }
        for &d in &days {
            loads[d] += gaps(busy[d]);
        }
    }
    days.sort_by_key(|&d| std::cmp::Reverse(loads[d]));
    let mut pairs = days.iter().map(|&d| (d, d)).collect::<Vec<_>>();
    for step in 1..=(days.len() / 2) {
        for (i, &d) in days.iter().enumerate() {
            let e = days[(i + step) % days.len()];
            if !pairs.contains(&(e, d)) {
                pairs.push((d, e));
            }
        }
    }
    let locks = a
        .lessons
        .iter()
        .filter(|l| l.lock)
        .copied()
        .collect::<HashSet<_>>();
    for (d, e) in pairs {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(Stop::Limit);
        }
        let remain = left();
        if remain < ms / 4 || score[0] == 0 {
            break;
        }
        let mut trial = best.clone();
        for l in &mut trial.lessons {
            l.lock |= l.k / 16 != d && l.k / 16 != e;
        }
        let slice = if d == e { 32 } else { 105 };
        if let Ok(mut out) = run(
            &trial,
            &trial.lessons,
            engine,
            slice.min(remain),
            goal,
            nodes,
        ) {
            for l in &mut out.lessons {
                l.lock = locks.contains(l);
            }
            let s = indicators(&out);
            if s[0] < score[0] && s[1] <= score[1] {
                best = out;
                score = s;
            }
        }
    }
    if left() > 90 && score[0] > 0 {
        if let Ok(out) = run(a, &best.lessons, engine, left(), goal, nodes) {
            let s = indicators(&out);
            if s[0] < score[0] && s[1] <= score[1] {
                best = out;
            }
        }
    }
    if locks.iter().any(|l| !best.lessons.contains(l))
        || !conflicts(&best, false).is_empty()
        || shortage(&best) > 0
    {
        return Err(Stop::Invalid);
    }
    Ok(best)
}
