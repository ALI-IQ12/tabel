//! Necessary bounds only. A full matching is not a proof of schedule feasibility.
use crate::model::{School, DAYS, NUM};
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
pub fn inspect(a: &School) -> Vec<String> {
    let mut out = vec![];
    let mut required = vec![];
    let mut whole = Flow::new(2 + a.teachers.len() + a.subjects.len() * a.classes.len());
    let mut weekly_ok = true;
    let mut edges = 0;
    for (t, teacher) in a.teachers.iter().enumerate() {
        let mut capacity = 0;
        for &d in &a.days {
            let mut run = 0;
            let mut n = 0;
            for p in 0..a.periods {
                if teacher.off.contains(&(d * 16 + p))
                    || (teacher.chain > 0 && run == teacher.chain)
                {
                    run = 0
                } else {
                    run += 1;
                    n += 1
                }
            }
            capacity += if teacher.max == 0 {
                n
            } else {
                n.min(teacher.max)
            };
        }
        whole.edge(
            t + 2,
            1,
            if teacher.load > 0 {
                capacity.min(teacher.load)
            } else {
                capacity
            },
        );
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
                    if !a.subjects[s].blocked.contains(&p)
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
                                && !a.subjects[s].blocked.contains(&p)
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
