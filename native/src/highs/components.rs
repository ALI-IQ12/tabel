//! Components only separate if no teacher is eligible for demanded work in both.
//! Keep subject IDs and actual day IDs unchanged, including any scoped exceptions.
use super::*;

fn groups(a: &School) -> Vec<Vec<usize>> {
    let mut labels: Vec<_> = (0..a.classes.len()).collect();
    for t in &a.teachers {
        let mut first = None;
        for (c, cl) in a.classes.iter().enumerate() {
            if !cl
                .goals
                .iter()
                .enumerate()
                .any(|(s, &n)| n > 0 && t.qualified(c, s))
            {
                continue;
            }
            let root = *first.get_or_insert(labels[c]);
            let old = labels[c];
            if root != old {
                for x in &mut labels {
                    if *x == old {
                        *x = root;
                    }
                }
            }
        }
    }
    let mut map = BTreeMap::new();
    for (c, &id) in labels.iter().enumerate() {
        if a.classes[c].goals.iter().any(|n| *n > 0) {
            map.entry(id).or_insert_with(Vec::new).push(c);
        }
    }
    let mut groups: Vec<_> = map.into_values().collect();
    groups.sort_by_key(|v| std::cmp::Reverse(v.len()));
    groups
}
pub(super) fn split(
    a: &School,
    warm: &[Lesson],
    engine: &Engine,
    ms: i32,
    nodes: i32,
) -> Option<Result<School, Stop>> {
    if a.classes.len() < 8 {
        return None;
    }
    let gs = groups(a);
    if gs.len() < 2 {
        return None;
    }
    let start = std::time::Instant::now();
    let mut out = a.clone();
    out.lessons.clear();
    out.approved = false;
    for cs in gs {
        let left = ms.saturating_sub(start.elapsed().as_millis() as i32);
        if left < 1 {
            return Some(Err(Stop::Limit));
        }
        let cid = |c: usize| cs.binary_search(&c).ok();
        let ts: Vec<_> = (0..a.teachers.len())
            .filter(|&t| {
                cs.iter().any(|&c| {
                    a.classes[c]
                        .goals
                        .iter()
                        .enumerate()
                        .any(|(s, &n)| n > 0 && a.teachers[t].qualified(c, s))
                })
            })
            .collect();
        let mut sub = a.clone();
        sub.classes = cs.iter().map(|&i| a.classes[i].clone()).collect();
        sub.teachers = ts.iter().map(|&i| a.teachers[i].clone()).collect();
        let scope = |c: Option<usize>| match c {
            Some(j) => cid(j).map(Some),
            None => Some(None),
        };
        for s in &mut sub.subjects {
            s.bans = s
                .bans
                .iter()
                .filter_map(|&(p, c, d)| Some((p, scope(c)?, d)))
                .collect();
            s.exceptions = s
                .exceptions
                .iter()
                .filter_map(|&(p, c, d)| Some((p, cid(c)?, d)))
                .collect();
        }
        for (j, t) in sub.teachers.iter_mut().enumerate() {
            let old = &a.teachers[ts[j]];
            t.classes.clear();
            t.allowed.clear();
            t.all_grades.clear();
            t.restricted = true;
            for (c, &oc) in cs.iter().enumerate() {
                for &s in &old.subjects {
                    if old.qualified(oc, s) {
                        t.allowed.push((c, s));
                    }
                }
            }
            t.scoped = old
                .scoped
                .iter()
                .filter_map(|&(k, c, s)| Some((k, scope(c)?, s)))
                .collect();
        }
        let map = |l: &Lesson| {
            Some(Lesson {
                c: cid(l.c)?,
                t: ts.binary_search(&l.t).ok()?,
                ..*l
            })
        };
        sub.lessons = a.lessons.iter().filter_map(map).collect();
        let hint = warm.iter().filter_map(map).collect::<Vec<_>>();
        match run(
            &sub,
            &hint,
            engine,
            left,
            Goal::Feasible { max_changes: None },
            nodes,
        ) {
            Ok(part) => out.lessons.extend(part.lessons.into_iter().map(|l| Lesson {
                c: cs[l.c],
                t: ts[l.t],
                ..l
            })),
            // Fall back to whole-school model before certifying impossibility.
            Err(Stop::Infeasible | Stop::Invalid) => return None,
            Err(e) => return Some(Err(e)),
        }
    }
    if out.verify()
        && shortage(&out) == 0
        && conflicts(&out, false).is_empty()
        && a.lessons
            .iter()
            .filter(|l| l.lock)
            .all(|l| out.lessons.contains(l))
    {
        Some(Ok(out))
    } else {
        None
    }
}
