//! Bounded walk on complete schedules. A two-period component is closed
//! under teacher and class collisions. Only a strictly better snapshot
//! leaves this worker, even when the walk temporarily accepts a worse one.
use super::*;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

fn metric(grid: &Grid<'_>) -> (i32, i32, i32) {
    let (mut total, mut peak, mut spread) = (0, 0, 0);
    for v in &grid.busy {
        let mut weekly = 0;
        for &m in v {
            if m == 0 {
                continue;
            }
            let gap = 16 - (m.leading_zeros() + m.trailing_zeros() + m.count_ones()) as i32;
            weekly += gap;
            peak = peak.max(gap);
        }
        spread += weekly * weekly;
        total += weekly;
    }
    (total, peak, spread)
}
pub(crate) fn walk(a: &School, until: Instant, stop: &AtomicBool) -> Vec<Lesson> {
    let mut by_teacher = vec![vec![None; 112]; a.teachers.len()];
    let mut best = a.lessons.clone();
    let mut rng = 77171u32;
    let mut component = Vec::<Lesson>::with_capacity(a.classes.len() * 2);
    let mut targets = Vec::with_capacity(a.days.len() * a.periods);
    for &d in &a.days {
        for p in 0..a.periods {
            targets.push(16 * d + p);
        }
    }
    if targets.len() < 2 || best.is_empty() {
        return best;
    }
    let mut record = (i32::MAX, 0, 0);
    let last = |ls: &[Lesson]| {
        let mut counts = vec![0; a.teachers.len()];
        for v in ls {
            if v.k % 16 + 1 == a.period_limit(v.c, v.k / 16) {
                counts[v.t] += 1;
            }
        }
        counts.into_iter().max().unwrap_or_default()
    };
    let mut end_peak = last(&best);
    let ceiling = a.days.len().max(end_peak);
    for _ in 0..22 {
        if Instant::now() >= until || stop.load(Ordering::Relaxed) {
            break;
        }
        let mut g = Grid::new(a);
        for row in &mut by_teacher {
            row.fill(None);
        }
        for &l in &best {
            g.put(l);
            by_teacher[l.t][l.k] = Some(l);
        }
        let mut current = metric(&g);
        record = record.min(current);
        'moves: for step in 0..75000 {
            if step % 512 == 0
                && (Instant::now() >= until || stop.load(Ordering::Relaxed) || record.0 == 0)
            {
                return best;
            }
            let first = targets[rand(&mut rng) as usize % targets.len()];
            let c = rand(&mut rng) as usize % a.classes.len();
            let Some(l) = g.slots[c][first] else { continue };
            if l.lock {
                continue;
            }
            let second = if step % 2 == 0 {
                first / 16 * 16 + rand(&mut rng) as usize % a.period_limit(c, first / 16)
            } else {
                targets[rand(&mut rng) as usize % targets.len()]
            };
            if first == second {
                continue;
            }
            let opposite = |k| if k == first { second } else { first };
            component.clear();
            component.push(l);
            let mut head = 0;
            while head < component.len() {
                let v = component[head];
                head += 1;
                let k = opposite(v.k);
                if v.lock
                    || k % 16 >= a.period_limit(v.c, k / 16)
                    || g.rules[v.c][v.s].denied[k / 16] & (1 << (k % 16)) != 0
                    || !a.teachers[v.t].available(v.c, v.s, k)
                {
                    continue 'moves;
                }
                for w in [g.slots[v.c][k], by_teacher[v.t][k]].into_iter().flatten() {
                    if !component.contains(&w) {
                        component.push(w)
                    }
                }
            }
            for &v in &component {
                g.pop(v);
            }
            let mut placed = 0;
            for &v in &component {
                let new = Lesson {
                    k: opposite(v.k),
                    ..v
                };
                if g.check(new, false).is_err() {
                    break;
                }
                g.put(new);
                placed += 1;
            }
            if placed == component.len()
                && component.iter().all(|v| {
                    g.daily[v.c][v.s][v.k / 16] > 0 || !g.rules[v.c][v.s].days.contains(&(v.k / 16))
                })
            {
                let next = metric(&g);
                let delta = (next.0 - current.0) as f64
                    + 0.12 * (next.1 - current.1) as f64
                    + 0.012 * (next.2 - current.2) as f64;
                let temperature = 0.08 + 1.05 * (1. - step as f64 / 75000.).powi(2);
                if delta <= 0.
                    || (rand(&mut rng) as f64 / u32::MAX as f64) < (-delta / temperature).exp()
                {
                    for &v in &component {
                        by_teacher[v.t][v.k] = None;
                    }
                    for &v in &component {
                        let k = opposite(v.k);
                        by_teacher[v.t][k] = Some(Lesson { k, ..v });
                    }
                    current = next;
                    if next.1 <= record.1 && next.0 <= record.0 && next < record {
                        let ls = g.list();
                        let ends = last(&ls);
                        if ends <= ceiling
                            && (next.0, next.1, ends, next.2)
                                < (record.0, record.1, end_peak, record.2)
                        {
                            record = next;
                            end_peak = ends;
                            best = ls;
                        }
                    }
                    continue;
                }
            }
            for &v in &component[..placed] {
                g.pop(Lesson {
                    k: opposite(v.k),
                    ..v
                })
            }
            for &v in &component {
                g.put(v);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compiled_periods_match_direct_constraints() {
        let mut a = School::sample();
        let sub = &mut a.subjects[0];
        sub.blocked = vec![2];
        sub.bans = vec![
            (1, None, Some(0)),
            (3, Some(1), None),
            (4, Some(2), Some(1)),
            (0, None, None),
        ];
        sub.exceptions = vec![(2, 0, 1), (1, 1, 0), (0, 2, 1)];
        let g = Grid::new(&a);
        for (c, row) in g.rules.iter().enumerate() {
            for (s, r) in row.iter().enumerate() {
                for d in 0..7 {
                    for p in 0..12 {
                        assert_eq!(
                            a.subjects[s].forbidden(c, d, p),
                            r.denied[d] & (1 << p) != 0
                        );
                    }
                }
                assert_eq!(r.late, a.late_repeat(c, s));
            }
        }
    }
    #[test]
    fn bounded_walk_preserves_teacher_constraints_locks_and_quota() {
        let mut a = School::sample();
        a.lessons[0].lock = true;
        let stop = AtomicBool::new(false);
        let mut x = a.clone();
        x.lessons = walk(
            &a,
            Instant::now() + std::time::Duration::from_millis(40),
            &stop,
        );
        assert!(conflicts(&x, false).is_empty() && shortage(&x) == 0);
        assert!(x.lessons.contains(&a.lessons[0]));
        assert!(indicators(&x)[0] <= indicators(&a)[0]);
        stop.store(true, Ordering::Relaxed);
        assert_eq!(
            walk(
                &a,
                Instant::now() + std::time::Duration::from_secs(1),
                &stop
            ),
            a.lessons
        );
    }
}
