//! Short opportunistic search on nonnegative binary cardinality rows.
//! Only a validated witness can short-circuit the portfolio. Failure never
//! proves anything, changes a bound or restricts either backend.
use std::time::Instant;
struct Row {
    need: i32,
    room: i32,
    free: i32,
}
struct Work<'a> {
    rows: Vec<Row>,
    start: &'a [i32],
    cols: &'a [i32],
    incidence: Vec<Vec<usize>>,
    x: Vec<i8>,
    trail: Vec<usize>,
    queue: Vec<(usize, i8)>,
}
impl Work<'_> {
    fn infer(&mut self, r: usize) -> bool {
        let a = &self.rows[r];
        if a.room < 0 || a.need > a.free {
            return false;
        }
        if a.free > 0 && (a.need == a.free || a.room == 0) {
            for &v in &self.cols[self.start[r] as usize..self.start[r + 1] as usize] {
                if self.x[v as usize] < 0 {
                    self.queue.push((v as usize, i8::from(a.room > 0)));
                }
            }
        }
        true
    }
    fn propagate(&mut self) -> bool {
        while let Some((v, b)) = self.queue.pop() {
            if self.x[v] >= 0 {
                if self.x[v] != b {
                    return false;
                }
                continue;
            }
            self.x[v] = b;
            self.trail.push(v);
            for &r in &self.incidence[v] {
                let a = &mut self.rows[r];
                a.free -= 1;
                a.need -= b as i32;
                a.room -= b as i32;
            }
            for i in 0..self.incidence[v].len() {
                if !self.infer(self.incidence[v][i]) {
                    return false;
                }
            }
        }
        true
    }
    fn rewind(&mut self, len: usize) {
        self.queue.clear();
        while self.trail.len() > len {
            let v = self.trail.pop().unwrap();
            for &r in &self.incidence[v] {
                let a = &mut self.rows[r];
                a.free += 1;
                a.need += self.x[v] as i32;
                a.room += self.x[v] as i32;
            }
            self.x[v] = -1;
        }
    }
    fn branch(&self) -> Option<usize> {
        let mut best = None;
        let mut priority = i32::MAX;
        for (r, a) in self.rows.iter().enumerate() {
            if a.need <= 0 {
                continue;
            }
            let score = (a.free - a.need) * 4 + a.free;
            if score < priority {
                priority = score;
                best = Some(r);
                if a.free == 2 {
                    break;
                }
            }
        }
        let r = best?;
        self.cols[self.start[r] as usize..self.start[r + 1] as usize]
            .iter()
            .map(|&i| i as usize)
            .filter(|&v| self.x[v] < 0)
            .max_by_key(|&v| {
                self.incidence[v]
                    .iter()
                    .map(|&r| {
                        let a = &self.rows[r];
                        if a.need > 0 {
                            128 * a.need / a.free
                        } else {
                            0
                        }
                    })
                    .sum::<i32>()
            })
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) fn witness(
    lower: &[f64],
    upper: &[f64],
    lo: &[f64],
    hi: &[f64],
    start: &[i32],
    cols: &[i32],
    values: &[f64],
    deadline: Instant,
) -> Option<Vec<f64>> {
    if upper.iter().any(|&x| x != 1.)
        || lower.iter().any(|&x| x != 0. && x != 1.)
        || values.iter().any(|&x| x != 1.)
    {
        return None;
    }
    let mut work = Work {
        rows: vec![],
        start,
        cols,
        incidence: vec![vec![]; lower.len()],
        x: vec![-1; lower.len()],
        trail: vec![],
        queue: vec![],
    };
    for (v, &b) in lower.iter().enumerate() {
        if b == 1. {
            work.queue.push((v, 1));
        }
    }
    for r in 0..lo.len() {
        let row = &cols[start[r] as usize..start[r + 1] as usize];
        work.rows.push(Row {
            need: lo[r].max(0.).ceil() as i32,
            room: hi[r].floor() as i32,
            free: row.len() as i32,
        });
        if !work.infer(r) {
            return None;
        }
        for &v in row {
            work.incidence[v as usize].push(r);
        }
    }
    let mut stack = vec![];
    for n in 0..2400 {
        if n % 16 == 0 && Instant::now() >= deadline {
            return None;
        }
        if work.propagate() {
            if let Some(v) = work.branch() {
                stack.push((work.trail.len(), v));
                work.queue.push((v, 1));
            } else {
                let answer = work.x.iter().map(|&x| x.max(0) as f64).collect::<Vec<_>>();
                for r in 0..lo.len() {
                    let n = cols[start[r] as usize..start[r + 1] as usize]
                        .iter()
                        .map(|&i| answer[i as usize])
                        .sum::<f64>();
                    if n < lo[r] || n > hi[r] {
                        return None;
                    }
                }
                return Some(answer);
            }
        } else {
            let (len, v) = stack.pop()?;
            work.rewind(len);
            work.queue.push((v, 0));
        }
    }
    None
}
#[test]
fn forced_bounds_and_conflicts() {
    let solve = |lo: &[f64], lb: &[f64]| {
        witness(
            lb,
            &[1.; 3],
            lo,
            &[1.; 3],
            &[0, 2, 4, 6],
            &[0, 1, 1, 2, 0, 2],
            &[1.; 6],
            Instant::now() + std::time::Duration::from_millis(100),
        )
    };
    assert_eq!(solve(&[1., 1., 0.], &[0.; 3]), Some(vec![0., 1., 0.]));
    assert!(solve(&[1., 1., 1.], &[0.; 3]).is_none());
    assert!(solve(&[1., 1., 0.], &[1., 0., 0.]).is_none());
}
#[test]
fn witnesses_satisfy_every_row_in_small_binary_systems() {
    for b in 0..64 {
        let mut lo = [0.; 3];
        let mut hi = [0.; 3];
        for r in 0..3 {
            lo[r] = ((b >> (2 * r)) & 1) as f64;
            hi[r] = lo[r] + ((b >> (2 * r + 1)) & 1) as f64;
        }
        let solved = witness(
            &[0.; 3],
            &[1.; 3],
            &lo,
            &hi,
            &[0, 2, 4, 6],
            &[0, 1, 1, 2, 2, 0],
            &[1.; 6],
            Instant::now() + std::time::Duration::from_secs(1),
        );
        let ok = |x: &[f64]| {
            (0..3).all(|r| {
                let v = x[r] + x[(r + 1) % 3];
                (lo[r]..=hi[r]).contains(&v)
            })
        };
        assert_eq!(
            solved.is_some(),
            (0..8).any(|i| ok(&[(i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64]))
        );
        if let Some(x) = solved {
            assert!(ok(&x));
        }
    }
}
