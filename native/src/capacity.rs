//! Necessary bounds only. A full matching is not a proof of schedule feasibility.
use crate::model::{School, Teacher, DAYS, NUM};
use std::collections::VecDeque;
#[derive(Clone, Copy)]
struct Edge {
    to: usize,
    rev: usize,
    cap: usize,
}
struct Flow(Vec<Vec<Edge>>);
impl Flow {
    fn new(n: usize) -> Self {
        Self(vec![vec![]; n])
    }
    fn edge(&mut self, u: usize, v: usize, cap: usize) {
        let (a, b) = (self.0[u].len(), self.0[v].len());
        self.0[u].push(Edge { to: v, rev: b, cap });
        self.0[v].push(Edge {
            to: u,
            rev: a,
            cap: 0,
        });
    }
    fn push(&mut self, u: usize, f: usize, d: &[usize], next: &mut [usize]) -> usize {
        if u == 1 {
            return f;
        }
        while next[u] < self.0[u].len() {
            let i = next[u];
            let e = self.0[u][i];
            if e.cap > 0 && d[u] + 1 == d[e.to] {
                let amount = self.push(e.to, f.min(e.cap), d, next);
                if amount > 0 {
                    self.0[u][i].cap -= amount;
                    self.0[e.to][e.rev].cap += amount;
                    return amount;
                }
            }
            next[u] += 1;
        }
        0
    }
    fn count(&mut self) -> usize {
        let mut total = 0;
        loop {
            let mut q = VecDeque::from([0]);
            let mut d = vec![usize::MAX; self.0.len()];
            d[0] = 0;
            while let Some(u) = q.pop_front() {
                for e in &self.0[u] {
                    if e.cap > 0 && d[e.to] == usize::MAX {
                        q.push_back(e.to);
                        d[e.to] = d[u] + 1
                    }
                }
            }
            if d[1] == usize::MAX {
                return total;
            }
            let mut next = vec![0; d.len()];
            loop {
                let n = self.push(0, usize::MAX, &d, &mut next);
                if n == 0 {
                    break;
                }
                total += n
            }
        }
    }
}
// Upper bounds on usable slots, not the length of the school's longest day.
// Keep a separate mask for assignments that have no alternative teacher.
#[derive(Default, Clone)]
pub(crate) struct Availability {
    all: [u16; 7],
    sole: [u16; 7],
    required: usize,
}
pub(crate) fn usable(teacher: &Teacher, mask: u16) -> usize {
    // Earliest-first fits the maximum number in each uninterrupted run.
    let (mut n, mut run) = (0, 0);
    for p in 0..12 {
        if mask & (1 << p) == 0 || (teacher.chain > 0 && run == teacher.chain) {
            run = 0;
        } else {
            n += 1;
            run += 1;
        }
    }
    if teacher.max > 0 {
        n.min(teacher.max)
    } else {
        n
    }
}
impl Availability {
    fn limit(&self, teacher: &Teacher, slots: &[u16; 7]) -> usize {
        let n = slots.iter().map(|&m| usable(teacher, m)).sum::<usize>();
        if teacher.load > 0 {
            n.min(teacher.load)
        } else {
            n
        }
    }
    pub(crate) fn shortage(&self, teacher: &Teacher) -> Option<String> {
        let need = self.required;
        let have = self.limit(teacher, &self.sole);
        (have < need).then(|| format!(
            "المعلّم {} مكلّف وحده بـ {need} حصة، والمتاح {have} فقط. العجز {}. راجع الإتاحة وحدّ التتابع والنصاب.",
            teacher.name,
            match need - have {
                1 => "حصة واحدة".to_owned(),
                2 => "حصتان".to_owned(),
                n => format!("{n} حصص"),
            }
        ))
    }
}
pub(crate) fn availability(a: &School) -> Vec<Availability> {
    let mut result = vec![Availability::default(); a.teachers.len()];
    for (c, class) in a.classes.iter().enumerate() {
        for (s, &goal) in class.goals.iter().enumerate().filter(|(_, n)| **n > 0) {
            let eligible = a.qualifies(c, s);
            for &t in &eligible {
                let slots = &mut result[t];
                if eligible.len() == 1 {
                    slots.required += goal;
                }
                for &d in &a.days {
                    if a.cap(c, d) == 0 {
                        continue;
                    }
                    for p in 0..a.period_limit(c, d) {
                        let bit = 1 << p;
                        if slots.all[d] & bit != 0
                            && (eligible.len() > 1 || slots.sole[d] & bit != 0)
                        {
                            continue;
                        }
                        if !a.subjects[s].forbidden(c, d, p)
                            && a.teachers[t].available(c, s, d * 16 + p)
                        {
                            slots.all[d] |= bit;
                            if eligible.len() == 1 {
                                slots.sole[d] |= bit;
                            }
                        }
                    }
                }
            }
        }
    }
    result
}
pub fn inspect(a: &School) -> Vec<String> {
    inspect_with(a, &availability(a))
}
pub(crate) fn inspect_with(a: &School, slots: &[Availability]) -> Vec<String> {
    let mut out = vec![];
    let mut required = vec![];
    let mut whole = Flow::new(2 + a.teachers.len() + a.subjects.len() * a.classes.len());
    let mut weekly_ok = true;
    let mut edges = 0;
    for (t, teacher) in a.teachers.iter().enumerate() {
        whole.edge(t + 2, 1, slots[t].limit(teacher, &slots[t].all));
    }
    for (c, cl) in a.classes.iter().enumerate() {
        let need = cl.goals.iter().sum::<usize>();
        if need == 0 {
            continue;
        }
        if need == a.days.iter().map(|&d| a.cap(c, d)).sum::<usize>() {
            required.push(c)
        }
        // Source -> subject -> weekday quota -> section period -> sink.
        let day_node = 114 + cl.goals.len() * 8;
        let mut flow = Flow::new(day_node + 7);
        for &d in &a.days {
            flow.edge(day_node + d, 1, a.cap(c, d));
            for p in 0..a.period_limit(c, d) {
                flow.edge(2 + d * 16 + p, day_node + d, 1)
            }
        }
        for (s, &n) in cl.goals.iter().enumerate().filter(|(_, g)| **g > 0) {
            let eligible = a.qualifies(c, s);
            let root = 114 + s * 8;
            let k = 2 + a.teachers.len() + c * a.subjects.len() + s;
            if weekly_ok {
                whole.edge(0, k, n);
                edges += eligible.len();
                if edges > 150000 {
                    weekly_ok = false
                } else {
                    for &t in &eligible {
                        whole.edge(k, 2 + t, n)
                    }
                }
            }
            flow.edge(0, root, n);
            let max = a.rule(c, s).0;
            for &d in &a.days {
                flow.edge(root, root + 1 + d, max);
                for p in 0..a.period_limit(c, d) {
                    let slot = d * 16 + p;
                    if !a.subjects[s].forbidden(c, d, p)
                        && eligible
                            .iter()
                            .any(|&t| a.teachers[t].available(c, s, slot))
                    {
                        flow.edge(root + 1 + d, slot + 2, 1)
                    }
                }
            }
        }
        let capacity = flow.count();
        if capacity < need {
            out.push(format!(
                "{} · تحتاج المواد إلى {need} حصة، ولا تتسع الفترات المشتركة لأكثر من {capacity}.",
                cl.name
            ))
        }
    }
    if weekly_ok {
        let available = whole.count();
        if available < a.want() {
            out.push(format!(
                "نصاب المعلمين المؤهّلين وإتاحتهم يسمحان بما لا يزيد على {available} من {} حصة.",
                a.want()
            ))
        }
    }
    if required.len() > 1 {
        for &d in &a.days {
            for p in 0..a.periods {
                let mut simultaneous = Flow::new(2 + required.len() + a.teachers.len());
                let mut total = 0;
                for (i, &c) in required.iter().enumerate() {
                    if p >= a.cap(c, d) || a.period_limit(c, d) > a.cap(c, d) {
                        continue;
                    }
                    total += 1;
                    simultaneous.edge(0, 2 + i, 1);
                    for (t, teacher) in a.teachers.iter().enumerate() {
                        if teacher.subjects.iter().any(|&s| {
                            a.classes[c].goals[s] > 0
                                && teacher.qualified(c, s)
                                && teacher.available(c, s, d * 16 + p)
                                && !a.subjects[s].forbidden(c, d, p)
                        }) {
                            simultaneous.edge(2 + i, 2 + required.len() + t, 1)
                        }
                    }
                }
                for t in 0..a.teachers.len() {
                    simultaneous.edge(2 + required.len() + t, 1, 1)
                }
                let possible = simultaneous.count();
                if possible < total {
                    out.push(format!("{}، الحصة {} · تتطلب {total} شعب معلّمين في الوقت نفسه، والمتاح {possible}.",DAYS[d],NUM[p]))
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn school_max_does_not_create_seventh_period_on_short_days() {
        let mut a = School::demo();
        a.lessons.clear();
        a.classes[5].goals[1] += 1;
        a.teachers.truncate(1);
        for c in &mut a.classes {
            c.goals.fill(0);
        }
        for c in 0..5 {
            a.classes[c].goals[0] = 4;
        }
        a.classes[5].explicit_limits = true;
        let t = &mut a.teachers[0];
        t.classes.clear();
        t.load = 20;
        t.max = 6;
        t.chain = 4;
        t.off = vec![0, 1, 2, 3, 4, 5, 6, 32, 33, 64, 65];
        let q = &availability(&a)[0];
        assert_eq!(
            a.days
                .iter()
                .map(|&d| usable(&a.teachers[0], q.all[d]))
                .collect::<Vec<_>>(),
            [0, 5, 4, 5, 4]
        );
        assert!(q.shortage(&a.teachers[0]).unwrap().contains("حصتان"));
        a.teachers[0].chain = 6;
        assert!(availability(&a)[0].shortage(&a.teachers[0]).is_none());
        a.teachers[0].off.clear();
        assert_eq!(availability(&a)[0].all[0], 63);
        a.classes[5].goals[0] = 1;
        assert_eq!(availability(&a)[0].all[0], 127);
        a.teachers[0].scoped.push((6, Some(5), Some(0)));
        assert_eq!(availability(&a)[0].all[0], 63);
    }
}

// Relaxation: required lessons -> subject/day -> teacher/period -> teacher/day
// -> teacher/week. Ignoring clashes between different teachers in a class can
// only overestimate capacity. A deficit therefore certifies a real bottleneck.
pub(crate) fn joint_window(a: &School) -> Option<String> {
    let nt = a.teachers.len();
    let requests = a
        .classes
        .iter()
        .enumerate()
        .flat_map(|(c, cl)| {
            cl.goals
                .iter()
                .enumerate()
                .filter(|(_, n)| **n > 0)
                .map(move |(s, n)| (c, s, *n))
        })
        .collect::<Vec<_>>();
    if requests.len() > 1800 || requests.len() * nt > 75000 {
        return None;
    }
    let base = 2 + requests.len() * 8;
    let teacher = |t: usize| base + t * 120;
    let mut f = Flow::new(base + nt * 120);
    let mut fixed = vec![[None; 112]; a.classes.len()];
    let mut occ = vec![[None; 112]; nt];
    for l in a.lessons.iter().filter(|l| l.lock) {
        fixed[l.c][l.k] = Some((l.t, l.s));
        occ[l.t][l.k] = Some((l.c, l.s));
    }
    let mut masks = vec![[0u16; 7]; nt];
    let mut edges = 0;
    for (j, &(c, s, n)) in requests.iter().enumerate() {
        let root = 2 + j * 8;
        f.edge(0, root, n);
        let max = a.rule(c, s).0;
        let ts = a.qualifies(c, s);
        for &d in &a.days {
            let day = root + 1 + d;
            f.edge(root, day, max);
            for p in 0..a.period_limit(c, d) {
                if a.subjects[s].forbidden(c, d, p) {
                    continue;
                }
                let k = 16 * d + p;
                for &t in &ts {
                    if fixed[c][k].is_some_and(|x| x != (t, s))
                        || occ[t][k].is_some_and(|x| x != (c, s))
                        || !a.teachers[t].available(c, s, k)
                    {
                        continue;
                    }
                    edges += 1;
                    if edges > 80000 {
                        return None;
                    }
                    masks[t][d] |= 1 << p;
                    f.edge(day, teacher(t) + 8 + k, 1);
                }
            }
        }
    }
    for (t, v) in a.teachers.iter().enumerate() {
        let node = teacher(t);
        f.edge(node, 1, if v.load == 0 { 84 } else { v.load });
        for &d in &a.days {
            let day = node + 1 + d;
            f.edge(day, node, usable(v, masks[t][d]));
            for p in 0..a.periods {
                if masks[t][d] & (1 << p) != 0 {
                    f.edge(node + 8 + d * 16 + p, day, 1);
                }
            }
        }
    }
    let available = f.count();
    if available >= a.want() {
        return None;
    }
    let mut seen = vec![false; f.0.len()];
    let mut q = VecDeque::from([0]);
    seen[0] = true;
    while let Some(i) = q.pop_front() {
        for e in &f.0[i] {
            if e.cap > 0 && !seen[e.to] {
                seen[e.to] = true;
                q.push_back(e.to);
            }
        }
    }
    let affected = requests
        .iter()
        .enumerate()
        .filter(|(j, _)| seen[2 + 8 * j])
        .take(4)
        .map(|(_, &(c, s, _))| format!("{} · {}", a.classes[c].name, a.subjects[s].name))
        .collect::<Vec<_>>()
        .join("، ");
    let staff = a
        .teachers
        .iter()
        .enumerate()
        .filter(|(t, _)| seen[teacher(*t)..teacher(*t) + 120].iter().any(|b| *b))
        .take(4)
        .map(|(_, v)| v.name.as_str())
        .collect::<Vec<_>>()
        .join("، ");
    Some(format!("عجز مشترك لا يقل عن {} حصة عند جمع الإتاحة والمنع والتثبيت عبر الأسبوع. راجع {}. المعلمون المعنيون {}.",a.want()-available,affected,staff))
}
