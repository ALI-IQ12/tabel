//! Extra integer variables for the soft constraints in the reference HiGHS
//! model. Never decode these variables as lesson placements.
use super::*;
#[derive(Default)]
pub(super) struct Quality {
    first: usize,
    pub variables: Vec<(f64, f64)>,
    pub bounds: Vec<(Vec<i32>, Vec<i32>, f64, f64)>,
    nnz: usize,
}
impl Quality {
    pub(super) fn empty(first: usize) -> Self {
        Self {
            first,
            ..Self::default()
        }
    }
    pub(super) fn variable(&mut self, cost: f64, max: usize) -> i32 {
        let id = self.first + self.variables.len();
        self.variables.push((cost, max as f64));
        id as i32
    }
    pub(super) fn constraint(
        &mut self,
        positive: Vec<i32>,
        negative: Vec<i32>,
        low: f64,
        high: f64,
    ) -> Result<(), Stop> {
        self.nnz += positive.len() + negative.len();
        if self.bounds.len() >= 30000
            || self.nnz > 350000
            || self.first + self.variables.len() > 30000
        {
            return Err(Stop::Size);
        }
        self.bounds.push((positive, negative, low, high));
        Ok(())
    }
    pub fn build(
        a: &School,
        placements: &[Lesson],
        mode: usize,
        weights: [usize; 3],
    ) -> Result<Self, Stop> {
        let mut q = Self {
            first: placements.len(),
            ..Default::default()
        };
        let mut occupied = BTreeMap::new();
        let mut sections = BTreeMap::new();
        let mut periods = BTreeMap::new();
        for (i, l) in placements.iter().enumerate() {
            occupied
                .entry((l.t, l.k))
                .or_insert_with(Vec::new)
                .push(i as i32);
            sections
                .entry((l.c, l.k / 16))
                .or_insert_with(Vec::new)
                .push(i as i32);
            periods
                .entry((l.c, l.s, l.k))
                .or_insert_with(Vec::new)
                .push(i as i32);
        }
        let scale = if mode == 1 { 30. } else { 1. };
        let gaps = weights[1] as f64 * if mode == 2 { 100. } else { 1. };
        let spacing = scale * weights[0] as f64;
        let balance = scale * weights[2] as f64;
        let worst = q.variable(100. * gaps, a.periods);
        let weekly = q.variable(
            if mode == 2 { 8. * balance } else { 0. },
            a.periods * a.days.len(),
        );
        let late = q.variable(if mode == 2 { 6. * balance } else { 0. }, a.days.len());
        let mut ends = vec![Vec::new(); a.teachers.len()];
        for (i, l) in placements.iter().enumerate() {
            if l.k % 16 + 1 == a.period_limit(l.c, l.k / 16) {
                ends[l.t].push(i as i32);
            }
        }
        for t in 0..a.teachers.len() {
            let mut weekly_holes = vec![];
            for &d in &a.days {
                let at = |p| occupied.get(&(t, d * 16 + p));
                let mut holes = vec![];
                for p in 1..a.periods.saturating_sub(1) {
                    let left: Vec<_> = (0..p).filter_map(at).collect();
                    let right: Vec<_> = (p + 1..a.periods).filter_map(at).collect();
                    if left.is_empty() || right.is_empty() {
                        continue;
                    }
                    let gap = q.variable(10. * gaps, 1);
                    holes.push(gap);
                    weekly_holes.push(gap);
                    let mut minus = at(p).cloned().unwrap_or_default();
                    minus.push(gap);
                    for l in &left {
                        for r in &right {
                            q.constraint(
                                l.iter().chain(r.iter()).copied().collect(),
                                minus.clone(),
                                -2.,
                                1.,
                            )?;
                        }
                    }
                }
                if !holes.is_empty() {
                    q.constraint(holes, vec![worst], -(a.periods as f64), 0.)?;
                }
            }
            if mode == 2 {
                q.constraint(
                    weekly_holes,
                    vec![weekly],
                    -((a.days.len() * a.periods) as f64),
                    0.,
                )?;
                q.constraint(
                    std::mem::take(&mut ends[t]),
                    vec![late],
                    -(a.days.len() as f64),
                    0.,
                )?;
            }
        }
        for c in 0..a.classes.len() {
            let max = q.variable(50. * balance, a.periods);
            let min = q.variable(-50. * balance, a.periods);
            for &d in &a.days {
                let items = sections.get(&(c, d)).cloned().unwrap_or_default();
                q.constraint(items.clone(), vec![max], -(a.periods as f64), 0.)?;
                q.constraint(items, vec![min], 0., a.periods as f64)?;
            }
        }
        let next: BTreeMap<_, _> = a.days.windows(2).map(|p| (p[0], p[1])).collect();
        for (&(c, s, k), items) in &periods {
            let (d, p) = (k / 16, k % 16);
            let mut repeat = |other: usize, cost: f64| -> Result<(), Stop> {
                if let Some(later) = periods.get(&(c, s, other)) {
                    let var = q.variable(cost, 1);
                    q.constraint(
                        items.iter().chain(later).copied().collect(),
                        vec![var],
                        -1.,
                        1.,
                    )?;
                }
                Ok(())
            };
            if let Some(day) = next.get(&d) {
                repeat(day * 16 + p, spacing)?;
            }
            if mode == 1 {
                for later in p + 1..a.periods {
                    if p <= 2 && matches!(later, 5 | 6) {
                        continue;
                    }
                    repeat(
                        d * 16 + later,
                        spacing * (40 + 6usize.saturating_sub(later - p)) as f64,
                    )?;
                }
            }
        }
        Ok(q)
    }
}
