//! Constraint checks and bounded local timetable search. Shared with manual moves.
use crate::model::*;
mod endgame;
#[cfg(any(target_os = "android", feature = "host-highs"))]
pub(crate) mod exchange;
pub(crate) mod portfolio;
mod rescue;
pub(crate) use endgame::{deficits, diversify_options, reasons, Endgame};
pub use rescue::{rebuild_area, Tree};
#[derive(Clone)]
struct Rule {
    denied: [u16; 7],
    late: bool,
    max: usize,
    days: Vec<usize>,
    teachers: Vec<usize>,
}
struct Grid<'a> {
    a: &'a School,
    rules: Vec<Vec<Rule>>,
    busy: Vec<[u16; 7]>,
    rooms: Vec<[u16; 7]>,
    loads: Vec<usize>,
    counts: Vec<Vec<usize>>,
    daily: Vec<Vec<[usize; 7]>>,
    slots: Vec<[Option<Lesson>; 112]>,
}
fn chain(bits: u16) -> usize {
    let mut n = 0;
    let mut m = bits;
    while m != 0 {
        n += 1;
        m &= m << 1
    }
    n
}
impl<'a> Grid<'a> {
    fn new(a: &'a School) -> Self {
        let (c, s, t) = (a.classes.len(), a.subjects.len(), a.teachers.len());
        let mut rules: Vec<Vec<Rule>> = (0..c)
            .map(|cl| {
                (0..s)
                    .map(|su| {
                        let teachers = a.qualifies(cl, su);
                        let (max, days, late) = a.rule_for(cl, su, &teachers);
                        Rule {
                            denied: [0; 7],
                            late,
                            max,
                            days,
                            teachers,
                        }
                    })
                    .collect()
            })
            .collect();
        // Compile wildcard bans once per grid. Apply cell exceptions last.
        for (su, sub) in a.subjects.iter().enumerate() {
            let common = sub
                .blocked
                .iter()
                .filter(|&&p| p < 16)
                .fold(0u16, |m, &p| m | (1 << p));
            for row in &mut rules {
                row[su].denied.fill(common);
            }
            for &(p, cl, d) in &sub.bans {
                if p >= 16 {
                    continue;
                }
                let mut mark = |i: usize| {
                    if let Some(r) = rules.get_mut(i) {
                        let mask = &mut r[su].denied;
                        if let Some(day) = d {
                            if day < 7 {
                                mask[day] |= 1 << p;
                            }
                        } else {
                            for x in mask {
                                *x |= 1 << p;
                            }
                        }
                    }
                };
                if let Some(i) = cl {
                    mark(i)
                } else {
                    for i in 0..c {
                        mark(i)
                    }
                }
            }
            for &(p, i, d) in &sub.exceptions {
                if p < 16 && d < 7 && i < c {
                    rules[i][su].denied[d] &= !(1 << p);
                }
            }
        }
        Self {
            a,
            rules,
            busy: vec![[0; 7]; t],
            rooms: vec![[0; 7]; c],
            loads: vec![0; t],
            counts: vec![vec![0; s]; c],
            daily: vec![vec![[0; 7]; s]; c],
            slots: vec![[None; 112]; c],
        }
    }
    fn put(&mut self, l: Lesson) {
        let Lesson { c, t, s, k, .. } = l;
        let d = k / 16;
        let b = 1 << (k % 16);
        self.slots[c][k] = Some(l);
        self.rooms[c][d] |= b;
        self.busy[t][d] |= b;
        self.loads[t] += 1;
        self.counts[c][s] += 1;
        self.daily[c][s][d] += 1;
    }
    fn pop(&mut self, l: Lesson) {
        let Lesson { c, t, s, k, .. } = l;
        let d = k / 16;
        let b = 1 << (k % 16);
        self.slots[c][k] = None;
        self.rooms[c][d] &= !b;
        self.busy[t][d] &= !b;
        self.loads[t] -= 1;
        self.counts[c][s] -= 1;
        self.daily[c][s][d] -= 1;
    }
    fn check(&self, l: Lesson, coverage: bool) -> Result<(), &'static str> {
        let Lesson { c, t, s, k, .. } = l;
        let d = k / 16;
        let p = k % 16;
        let b = 1 << p;
        let a = self.a;
        let r = &self.rules[c][s];
        let teacher = &a.teachers[t];
        let g = a.classes[c].goals[s];
        let busy = self.busy[t][d];
        if !a.days.contains(&d) || p >= a.period_limit(c, d) {
            return Err("خارج حصص دوام الشعبة");
        }
        if self.rooms[c][d] & b != 0 {
            return Err("الشعبة مشغولة");
        }
        if self.rooms[c][d].count_ones() as usize >= a.cap(c, d) {
            return Err("اكتمل الحد اليومي للشعبة");
        }
        if r.denied[d] & b != 0 {
            return Err("الفترة ممنوعة للمادة");
        }
        if !r.teachers.contains(&t) {
            return Err("المعلّم غير مكلّف بهذه المادة أو الشعبة");
        }
        if !teacher.available(c, s, k) {
            return Err("المعلّم ممنوع في هذه الفترة");
        }
        if busy & b != 0 {
            return Err("المعلّم مشغول في شعبة أخرى");
        }
        if self.counts[c][s] >= g {
            return Err("اكتمل نصاب المادة لهذه الشعبة");
        }
        if self.daily[c][s][d] >= r.max {
            return Err("تجاوز حد تكرار المادة في اليوم");
        }
        if r.late
            && self.daily[c][s][d] > 0
            && !(5..=6).contains(&p)
            && !(5..=6).any(|q| self.slots[c][d * 16 + q].is_some_and(|b| b.s == s))
        {
            return Err("يجب أن تكون الحصة الاستثنائية في السادسة أو السابعة المسموحة");
        }
        if teacher.load > 0 && self.loads[t] >= teacher.load {
            return Err("اكتمل نصاب المعلّم");
        }
        if teacher.max > 0 && busy.count_ones() as usize >= teacher.max {
            return Err("تجاوز حد حصص المعلّم في اليوم");
        }
        if teacher.chain > 0 && chain(busy | b) > teacher.chain {
            return Err("تجاوز حد الحصص المتتالية");
        }
        if coverage
            && !r.days.is_empty()
            && self.daily[c][s][d] > 0
            && r.days.iter().filter(|&&j| self.daily[c][s][j] == 0).count() >= g - self.counts[c][s]
        {
            return Err("تحتاج المادة إلى حصة في يوم آخر");
        }
        Ok(())
    }
    fn list(&self) -> Vec<Lesson> {
        self.slots
            .iter()
            .flat_map(|s| s.iter().flatten().copied())
            .collect()
    }
    fn candidates(&self, c: usize, s: usize, seed: &mut u32, mode: usize) -> Vec<(i32, Lesson)> {
        let mut cand = vec![];
        for &d in &self.a.days {
            for p in 0..self.a.period_limit(c, d) {
                let k = d * 16 + p;
                if self.slots[c][k].is_some() {
                    continue;
                }
                for &t in &self.rules[c][s].teachers {
                    let l = Lesson {
                        c,
                        s,
                        t,
                        k,
                        lock: false,
                    };
                    if self.check(l, true).is_err() {
                        continue;
                    }
                    let busy = self.busy[t][d];
                    let near = (busy & ((1 << p << 1) | (1 << p >> 1))) != 0;
                    let repeated = self
                        .a
                        .days
                        .windows(2)
                        .filter_map(|days| {
                            if d == days[0] {
                                Some(days[1])
                            } else if d == days[1] {
                                Some(days[0])
                            } else {
                                None
                            }
                        })
                        .any(|other| self.slots[c][other * 16 + p].is_some_and(|x| x.s == s));
                    let adjacent = (p > 0 && self.slots[c][k - 1].is_some_and(|x| x.s == s))
                        || self.slots[c][k + 1].is_some_and(|x| x.s == s);
                    let score = (if repeated { 36 } else { 0 })
                        + (if adjacent { 42 } else { 0 })
                        + self.daily[c][s][d] as i32 * 150
                        + self.rooms[c][d].count_ones() as i32 * 6
                        + if self.a.subjects[s].morning > 1 && mode != 2 {
                            p as i32 * (1 + 6 * (self.a.subjects[s].morning as i32 - 1))
                        } else {
                            p as i32
                        }
                        + if near && mode == 2 { -32 } else { 0 }
                        + self.loads[t] as i32 * 2
                        + busy.count_ones() as i32 * 4
                        + (rand(seed) % 39) as i32;
                    cand.push((score, l))
                }
            }
        }
        cand.sort_unstable_by_key(|x| x.0);
        cand
    }
    fn place(
        &mut self,
        c: usize,
        s: usize,
        seed: &mut u32,
        mode: usize,
        depth: usize,
        budget: &mut usize,
        avoid: &mut Vec<usize>,
    ) -> bool {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        if let Some((_, l)) = self.candidates(c, s, seed, mode).first() {
            self.put(*l);
            return true;
        }
        if depth == 0 {
            return false;
        }
        let mut movable: Vec<_> = self.slots[c]
            .iter()
            .flatten()
            .copied()
            .filter(|l| !l.lock && l.s != s && !avoid.contains(&l.k))
            .collect();
        shuffle(&mut movable, seed);
        for old in movable {
            if *budget == 0 {
                break;
            }
            self.pop(old);
            for i in 0..self.rules[c][s].teachers.len() {
                let t = self.rules[c][s].teachers[i];
                let new = Lesson {
                    c,
                    s,
                    t,
                    k: old.k,
                    lock: false,
                };
                if self.check(new, true).is_err() {
                    continue;
                }
                self.put(new);
                avoid.push(old.k);
                let moved = self.place(c, old.s, seed, mode, depth - 1, budget, avoid);
                avoid.pop();
                if moved {
                    return true;
                }
                self.pop(new);
            }
            self.put(old);
        }
        false
    }
}
fn rand(seed: &mut u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed
}
pub(crate) fn shuffle<T>(v: &mut [T], seed: &mut u32) {
    for i in (1..v.len()).rev() {
        v.swap(i, rand(seed) as usize % (i + 1))
    }
}
/// The destination test and the final edit must use exactly the same pair.
pub(crate) fn checked_move(a: &School, src: Lesson, dest: usize) -> Result<Vec<Lesson>, String> {
    let c = src.c;
    if src.k == dest || dest >= 112 || a.at(c, src.k) != Some(src) {
        return Err("اختر وجهة أخرى للحصة".into());
    }
    let mut add = vec![Lesson { k: dest, ..src }];
    if let Some(other) = a.at(c, dest) {
        add.push(Lesson { k: src.k, ..other });
    }
    check_change(a, &[(c, src.k), (c, dest)], &add)?;
    Ok(add)
}
pub fn check_change(
    a: &School,
    removed: &[(usize, usize)],
    added: &[Lesson],
) -> Result<(), String> {
    if removed.len() == 2
        && added.len() == 2
        && added[0].c == added[1].c
        && added[0].s == added[1].s
    {
        return Err("اختر مادة مختلفة. لا يمكن تبديل المادة مع نفسها حتى في يوم آخر.".into());
    }
    let mut g = Grid::new(a);
    for &l in &a.lessons {
        if removed.contains(&(l.c, l.k)) {
            if l.lock {
                return Err("حرّر تثبيت الحصة أولًا".into());
            }
        } else {
            g.put(l)
        }
    }
    for &l in added {
        g.check(l, true).map_err(str::to_string)?;
        g.put(l)
    }
    Ok(())
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct MoveSuggestion {
    pub dest: usize,
    pub partner: Option<Lesson>,
    pub options: usize,
    pub before: [u64; 4],
    pub after: [u64; 4],
}

/// Score every direct move or two-way swap with the same constraints and
/// weighted gap, balance and spacing objective as distribution. No other
/// lesson is touched, so the number of unplaced lessons is constant.
pub(crate) fn best_move(a: &School, src: Lesson, weights: [usize; 3]) -> Option<MoveSuggestion> {
    if src.lock || a.at(src.c, src.k) != Some(src) {
        return None;
    }
    let mut grid = Grid::new(a);
    let mut trial = a.clone();
    let index = a.lessons.iter().position(|&l| l == src)?;
    let mut pos = [None; 112];
    let mut occupied = vec![[0u16; 112]; a.teachers.len()];
    for (i, &l) in a.lessons.iter().enumerate() {
        if i != index {
            grid.put(l);
            occupied[l.t][l.k] += 1;
            if l.c == src.c {
                pos[l.k] = Some(i);
            }
        }
    }
    let mut best = None;
    let mut options = 0;
    for &d in &a.days {
        for p in 0..a.period_limit(src.c, d) {
            let dest = 16 * d + p;
            if dest == src.k {
                continue;
            }
            let partner = pos[dest].map(|i| a.lessons[i]);
            if let Some(l) = partner {
                if l.lock || l.s == src.s || occupied[l.t][dest] > 1 {
                    continue;
                }
                grid.pop(l);
            }
            let next = Lesson { k: dest, ..src };
            let valid = grid.check(next, true).is_ok()
                && partner.is_none_or(|l| {
                    grid.put(next);
                    let ok = grid.check(Lesson { k: src.k, ..l }, true).is_ok();
                    grid.pop(next);
                    ok
                });
            if let Some(l) = partner {
                grid.put(l);
            }
            if !valid {
                continue;
            }
            trial.lessons[index].k = dest;
            if let Some(j) = pos[dest] {
                trial.lessons[j].k = src.k;
            }
            let (score, after, _, _) = evaluate(&trial, a, 2, weights);
            options += 1;
            if best.as_ref().is_none_or(|&(rank, _, _, _)| score < rank) {
                best = Some((score, dest, partner, after));
            }
            if let Some(j) = pos[dest] {
                trial.lessons[j].k = dest;
            }
        }
    }
    best.map(|(_, dest, partner, after)| MoveSuggestion {
        dest,
        partner,
        options,
        before: indicators(a),
        after,
    })
}

/// Close early and internal holes within a class without changing the
/// teacher, subject, day or any lock. Each change strictly shortens the
/// occupied prefix. Keep unavoidable holes if constraints prevent a move.
pub(crate) fn settle_class_gaps(a: &mut School) {
    if a.lessons.len() >= a.capacity() || shortage(a) != 0 {
        return;
    }
    let mut grid = Grid::new(a);
    for &l in &a.lessons {
        grid.put(l);
    }
    let mut updates = Vec::new();
    for (c, _) in a.classes.iter().enumerate() {
        for &d in &a.days {
            let end = a.period_limit(c, d);
            for p in 0..end {
                let dst = d * 16 + p;
                if grid.slots[c][dst].is_some() {
                    continue;
                }
                for q in (p + 1..end).rev() {
                    let Some(old) = grid.slots[c][d * 16 + q] else {
                        continue;
                    };
                    if old.lock {
                        continue;
                    }
                    grid.pop(old);
                    let new = Lesson { k: dst, ..old };
                    if grid.check(new, false).is_ok() {
                        grid.put(new);
                        updates.push((old, new));
                        break;
                    }
                    grid.put(old);
                }
            }
        }
    }
    drop(grid);
    for (old, new) in updates {
        if let Some(l) = a.lessons.iter_mut().find(|l| **l == old) {
            *l = new;
        }
    }
}
pub fn gaps(a: &School, t: usize) -> usize {
    let mut gaps = 0;
    for &d in &a.days {
        let mut xs: Vec<_> = a
            .lessons
            .iter()
            .filter(|l| l.t == t && l.k / 16 == d)
            .map(|l| l.k % 16)
            .collect();
        xs.sort();
        xs.dedup();
        if let (Some(&u), Some(&v)) = (xs.first(), xs.last()) {
            gaps += v + 1 - u - xs.len()
        }
    }
    gaps
}
pub fn conflicts(a: &School, locks: bool) -> Vec<String> {
    let mut g = Grid::new(a);
    let mut out = vec![];
    for &l in a.lessons.iter().filter(|l| !locks || l.lock) {
        if let Err(e) = g.check(l, false) {
            out.push(format!(
                "{}، {} · {}، {}، {} — {e}",
                a.classes[l.c].name,
                a.subjects[l.s].name,
                a.teachers[l.t].name,
                DAYS[l.k / 16],
                NUM[l.k % 16]
            ))
        }
        g.put(l)
    }
    if !locks {
        for (c, cl) in a.classes.iter().enumerate() {
            for (s, &n) in cl.goals.iter().enumerate() {
                let r = &g.rules[c][s];
                if n > 0 && g.counts[c][s] >= n {
                    for &d in &r.days {
                        if g.daily[c][s][d] == 0 {
                            out.push(format!(
                                "{} · {} — تنقص حصة يوم {}",
                                cl.name, a.subjects[s].name, DAYS[d]
                            ))
                        }
                    }
                }
            }
        }
    }
    out
}
pub fn preflight(a: &School) -> Vec<String> {
    let mut out = conflicts(a, true);
    if a.want() == 0 {
        out.push("أضف شعبة ومادة وحدّد عدد الحصص المطلوبة.".into())
    }
    for (c, cl) in a.classes.iter().enumerate() {
        let goal = cl.goals.iter().sum::<usize>();
        let space = a.section_capacity(c);
        if goal > space {
            let missing = match goal - space {
                1 => "تنقصها خانة واحدة".to_owned(),
                2 => "تنقصها خانتان".to_owned(),
                n @ 3..=10 => format!("تنقصها {n} خانات"),
                n => format!("تنقصها {n} خانة"),
            };
            out.push(format!(
                "{} · المطلوب {goal} حصة، والمتاح {space} فقط. {missing}.",
                cl.name
            ))
        }
        for (s, &n) in cl.goals.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let ts = a.qualifies(c, s);
            let sub = &a.subjects[s];
            if ts.is_empty() {
                out.push(format!("{} · {} — أضف معلّمًا مؤهّلًا.", cl.name, sub.name));
                continue;
            }
            let (max, days, _) = a.rule_for(c, s, &ts);
            if days.len() > n {
                out.push(format!(
                    "{} · {} — النصاب {n} حصص وتغطية الأيام المتاحة تتطلب {} حصص.",
                    cl.name,
                    sub.name,
                    days.len()
                ));
            }
            let mut possible = 0;
            for &d in &a.days {
                let space = (0..a.period_limit(c, d))
                    .filter(|p| {
                        !sub.forbidden(c, d, *p)
                            && ts
                                .iter()
                                .any(|&t| a.teachers[t].available(c, s, d * 16 + p))
                    })
                    .count()
                    .min(max)
                    .min(a.cap(c, d));
                possible += space;
                if days.contains(&d) && space == 0 {
                    out.push(format!(
                        "{} · {} — لا توجد فترة مناسبة يوم {}.",
                        cl.name, sub.name, DAYS[d]
                    ))
                }
            }
            if possible < n {
                out.push(format!(
                    "{} · {} — المطلوب {n} والمتاح {possible}. راجع الإتاحة وحدّ التكرار.",
                    cl.name, sub.name
                ))
            }
        }
    }
    let slots = crate::capacity::availability(a);
    for (teacher, window) in a.teachers.iter().zip(&slots) {
        if let Some(message) = window.shortage(teacher) {
            out.push(message);
        }
    }
    if out.is_empty() {
        out.extend(crate::capacity::inspect_with(a, &slots))
    }
    if out.is_empty() && a.days.len() > 1 {
        out.extend(crate::capacity::joint_window(a));
    }
    out
}
pub fn shortage(a: &School) -> usize {
    let mut n = 0;
    for (c, cl) in a.classes.iter().enumerate() {
        let mut left = cl.goals.clone();
        for l in a.lessons.iter().filter(|l| l.c == c) {
            left[l.s] = left[l.s].saturating_sub(1)
        }
        n += left.iter().sum::<usize>()
    }
    n
}
/// Try to fill actual deficits starting at the best valid partial timetable.
/// A teacher may have to move a lesson in another class before the missing
/// lesson fits. Only commit a chain if it puts the displaced lesson back.
pub fn repair_partial(best: &School, seed: u32, mode: usize) -> Vec<Lesson> {
    repair_chain(best, seed, mode, 5)
}
pub(crate) fn repair_chain(best: &School, mut seed: u32, mode: usize, depth: usize) -> Vec<Lesson> {
    let mut grid = Grid::new(best);
    for &l in &best.lessons {
        grid.put(l)
    }
    let mut missing = Vec::new();
    for (c, cl) in best.classes.iter().enumerate() {
        for (s, &goal) in cl.goals.iter().enumerate() {
            if grid.counts[c][s] < goal {
                missing.push((c, s))
            }
        }
    }
    shuffle(&mut missing, &mut seed);
    let mut work = 600;
    // Revisit successful pairs at the end of the queue. One subject may
    // have several missing periods. Give every other pair its turn first.
    let mut missing = std::collections::VecDeque::from(missing);
    while let Some((c, s)) = missing.pop_front() {
        if work == 0 {
            break;
        }
        let mut first = work.min(100);
        let allowed = first;
        let added = grid.place(c, s, &mut seed, mode, depth, &mut first, &mut Vec::new());
        work -= allowed - first;
        if added {
            if grid.counts[c][s] < best.classes[c].goals[s] {
                missing.push_back((c, s));
            }
            continue;
        }
        let mut blocked = Vec::new();
        for &d in &best.days {
            for p in 0..best.period_limit(c, d) {
                let k = d * 16 + p;
                if grid.slots[c][k].is_some() || best.subjects[s].forbidden(c, d, p) {
                    continue;
                }
                for &t in &grid.rules[c][s].teachers {
                    if grid.busy[t][d] & (1 << p) == 0 || !best.teachers[t].available(c, s, k) {
                        continue;
                    }
                    if let Some(l) = grid
                        .slots
                        .iter()
                        .filter_map(|slot| slot[k])
                        .find(|l| l.t == t && !l.lock)
                    {
                        blocked.push(l)
                    }
                }
            }
        }
        shuffle(&mut blocked, &mut seed);
        for other in blocked {
            if work == 0 {
                break;
            }
            work -= 1;
            grid.pop(other);
            let new = Lesson {
                c,
                s,
                k: other.k,
                t: other.t,
                lock: false,
            };
            if grid.check(new, true).is_ok() {
                grid.put(new);
                if grid.place(
                    other.c,
                    other.s,
                    &mut seed,
                    mode,
                    depth.saturating_sub(1),
                    &mut work,
                    &mut Vec::new(),
                ) {
                    break;
                }
                grid.pop(new);
            }
            grid.put(other);
        }
    }
    grid.list()
}
pub fn attempt(a: &School, mut seed: u32, mode: usize, deep: bool) -> Vec<Lesson> {
    let mut grid = Grid::new(a);
    for &l in a.lessons.iter().filter(|l| l.lock) {
        grid.put(l)
    }
    if mode == 0 {
        for &l in a.lessons.iter().filter(|l| !l.lock) {
            if grid.check(l, true).is_ok() {
                grid.put(l)
            }
        }
    }
    let mut tasks = vec![];
    for (c, cl) in a.classes.iter().enumerate() {
        for (s, &n) in cl.goals.iter().enumerate() {
            let r = &grid.rules[c][s];
            if n == 0 || r.teachers.is_empty() {
                continue;
            }
            let scarcity = r
                .teachers
                .iter()
                .map(|&t| a.teachers[t].off.len())
                .min()
                .unwrap_or(0)
                + (a.subjects[s].blocked.len()
                    + a.subjects[s]
                        .bans
                        .iter()
                        .filter(|e| e.1.is_none_or(|k| k == c))
                        .count()
                        .min(12))
                    * 5;
            let priority = n * 4
                + scarcity * 3
                + if !r.days.is_empty() { 25 } else { 0 }
                + if r.teachers.len() == 1 { 12 } else { 0 };
            for _ in grid.counts[c][s]..n {
                tasks.push((priority + rand(&mut seed) as usize % 20, c, s))
            }
        }
    }
    tasks.sort_unstable_by_key(|x| std::cmp::Reverse(x.0));
    let mut missed = vec![];
    for (_, c, s) in tasks {
        if !grid.place(c, s, &mut seed, mode, 0, &mut 1, &mut vec![]) {
            missed.push((c, s))
        }
    }
    let mut budget = if deep { 2000 } else { 400 };
    for (c, s) in missed {
        if budget == 0 {
            break;
        }
        grid.place(
            c,
            s,
            &mut seed,
            mode,
            if deep { 4 } else { 2 },
            &mut budget,
            &mut vec![],
        );
    }
    grid.list()
}
/// Reduce gaps by moving or exchanging lessons inside the same day and section.
/// The teacher, subject, day, pins, staffing counts and required coverage are
/// invariant. Only exchanges with a strict improvement are committed.
pub fn compact_day(a: &School) -> Vec<Lesson> {
    if !conflicts(a, false).is_empty() {
        return a.lessons.clone();
    }
    fn holes(mask: u16) -> u32 {
        if mask == 0 {
            0
        } else {
            16 - mask.leading_zeros() - mask.trailing_zeros() - mask.count_ones()
        }
    }
    let mut g = Grid::new(a);
    for &l in &a.lessons {
        g.put(l)
    }
    for _ in 0..4 {
        let mut changed = false;
        for &day in &a.days {
            for c in 0..a.classes.len() {
                let period = a.period_limit(c, day);
                for p in 0..period {
                    for q in p + 1..period {
                        let i = day * 16 + p;
                        let j = day * 16 + q;
                        let x = g.slots[c][i];
                        let y = g.slots[c][j];
                        if x.is_some_and(|l| l.lock)
                            || y.is_some_and(|l| l.lock)
                            || x.map(|l| l.t) == y.map(|l| l.t)
                        {
                            continue;
                        }
                        let old = x.into_iter().chain(y);
                        let before: u32 = old.clone().map(|l| holes(g.busy[l.t][day])).sum();
                        if before == 0 {
                            continue;
                        }
                        for l in old.clone() {
                            g.pop(l)
                        }
                        let mut placed = vec![];
                        let mut ok = true;
                        for mut l in old.clone() {
                            l.k = if l.k == i { j } else { i };
                            if g.check(l, false).is_err() {
                                ok = false;
                                break;
                            }
                            g.put(l);
                            placed.push(l);
                        }
                        let after: u32 = old.clone().map(|l| holes(g.busy[l.t][day])).sum();
                        if ok && after < before {
                            changed = true
                        } else {
                            for l in placed {
                                g.pop(l)
                            }
                            for l in old {
                                g.put(l)
                            }
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    g.list()
}

/// Match Jadwali 1.31.16 ScheduleComparisonService.evaluate and
/// ScheduleImprovementService.score. Rank unmet demand first.
pub fn preference_score(
    a: &School,
    orig: &School,
    mode: usize,
    weights: [usize; 3],
) -> (usize, u64) {
    evaluate(a, orig, mode, weights).0
}
pub fn indicators(a: &School) -> [u64; 4] {
    evaluate(a, a, 0, [1; 3]).1
}
pub(crate) fn profile_metrics(a: &School, before: &School) -> ([u64; 4], u64, u64) {
    let (_, metrics, spread, changed) = evaluate(a, before, 0, [1; 3]);
    (metrics, spread, changed)
}
fn evaluate(
    a: &School,
    orig: &School,
    mode: usize,
    weights: [usize; 3],
) -> ((usize, u64), [u64; 4], u64, u64) {
    use std::collections::HashSet;
    let old = orig
        .lessons
        .iter()
        .map(|l| (l.c, l.s, l.t, l.k))
        .collect::<HashSet<_>>();
    let mut groups = vec![vec![(0usize, 0usize); a.subjects.len()]; a.classes.len()];
    let mut section_days = vec![[0u64; 7]; a.classes.len()];
    let mut teachers = vec![[0u16; 7]; a.teachers.len()];
    let mut subject_days = vec![vec![[0u16; 7]; a.subjects.len()]; a.classes.len()];
    let mut balance = 0u64;
    let mut spacing = 0u64;
    let mut same = 0usize;
    for l in &orig.lessons {
        groups[l.c][l.s].0 += 1
    }
    for l in &a.lessons {
        groups[l.c][l.s].1 += 1;
        same += usize::from(old.contains(&(l.c, l.s, l.t, l.k)));
        let d = l.k / 16;
        let p = l.k % 16;
        teachers[l.t][d] |= 1 << p;
        section_days[l.c][d] += 1;
        subject_days[l.c][l.s][d] |= 1 << p;
    }
    let changes = (groups
        .iter()
        .flatten()
        .map(|&(o, n)| o.max(n))
        .sum::<usize>()
        - same) as u64;
    let mut worst = 0u64;
    let mut total = 0u64;
    for &v in teachers.iter().flatten().filter(|&&x| x != 0) {
        let n = (16 - v.leading_zeros() - v.trailing_zeros() - v.count_ones()) as u64;
        worst = worst.max(n);
        total += n;
    }
    let mut spread = 0;
    for (c, subjects) in subject_days.iter().enumerate() {
        let loads = a.days.iter().map(|&d| section_days[c][d]);
        spread = spread.max(loads.clone().max().unwrap_or(0) - loads.min().unwrap_or(0));
        for (s, days) in subjects.iter().enumerate() {
            let weight = (1 + a.classes[c].goals[s] / 5) as u64;
            let mut counts = [0u64; 12];
            let mut prev = 0u16;
            for &day in &a.days {
                let mask = days[day];
                balance += (prev & mask).count_ones() as u64 * 4 * weight;
                prev = mask;
                let mut bits = mask;
                while bits != 0 {
                    let p = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    balance += counts[p] * weight;
                    counts[p] += 1;
                    let mut later = bits;
                    while later != 0 {
                        let q = later.trailing_zeros() as usize;
                        later &= later - 1;
                        if p <= 2 && (5..=6).contains(&q) {
                            continue;
                        }
                        spacing += 40 + 6u64.saturating_sub((q - p) as u64);
                    }
                }
            }
        }
    }
    let metrics = [total, worst, balance, spacing];
    let gap = (worst * worst * 100 + total * 10) * weights[1] as u64;
    balance = (spread * spread * 50 + balance) * weights[2] as u64;
    spacing *= weights[0] as u64;
    let score = match mode {
        2 => gap * 100 + balance + spacing + changes,
        1 => balance * 30 + spacing * 30 + gap + changes,
        _ => changes * 1000000 + gap + balance + spacing,
    };
    ((shortage(a), score), metrics, spread, changes)
}

/// Swap the connected set of lessons that must move together between two
/// times. Components are closed under shared teacher or shared section.
/// Run in short batches so the review/stop button remains usable on phones.
pub fn improve_range(
    a: &mut School,
    orig: &School,
    mode: usize,
    weights: [usize; 3],
    offset: usize,
    end: usize,
) {
    if a.lessons.is_empty() || shortage(a) != 0 || !conflicts(a, false).is_empty() {
        return;
    }
    // Visit all sections in each period before moving to the next period.
    // Sort once at the beginning only, so slicing the search cannot bias it.
    if mode == 2 && offset == 0 {
        a.lessons.sort_by_key(|l| (l.k, l.c));
    }
    let cells = a.days.len() * a.periods;
    let n = a.lessons.len();
    let mut score = preference_score(a, orig, mode, weights);
    let mut members = vec![false; n];
    let mut component = Vec::with_capacity(n);
    let mut involved = Vec::with_capacity(n);
    for i in offset..end.min(cells * n * 4) {
        let chosen = (i / cells) % n;
        let origin = a.lessons[chosen].k;
        let dest = a.days[(i % cells) / a.periods] * 16 + (i % a.periods);
        if origin == dest || a.lessons[chosen].lock {
            continue;
        }
        component.clear();
        involved.clear();
        members.fill(false);
        for (j, l) in a.lessons.iter().enumerate() {
            if j != chosen && (l.k == origin || l.k == dest) {
                involved.push(j)
            }
        }
        members[chosen] = true;
        component.push(chosen);
        let mut head = 0;
        let mut pinned = false;
        while head < component.len() && !pinned {
            let x = a.lessons[component[head]];
            head += 1;
            for &j in &involved {
                if members[j] {
                    continue;
                }
                let y = a.lessons[j];
                if x.t == y.t || x.c == y.c {
                    if y.lock {
                        pinned = true;
                        break;
                    }
                    members[j] = true;
                    component.push(j);
                }
            }
        }
        let opposite = |k| if k == origin { dest } else { origin };
        if pinned
            || component.iter().any(|&j| {
                let l = a.lessons[j];
                let k = opposite(l.k);
                k % 16 >= a.period_limit(l.c, k / 16)
                    || a.subjects[l.s].forbidden(l.c, k / 16, k % 16)
                    || !a.teachers[l.t].available(l.c, l.s, k)
            })
        {
            continue;
        }
        for &j in &component {
            a.lessons[j].k = opposite(a.lessons[j].k)
        }
        let value = preference_score(a, orig, mode, weights);
        if value < score && conflicts(a, false).is_empty() {
            score = value;
        } else {
            for &j in &component {
                a.lessons[j].k = opposite(a.lessons[j].k)
            }
        }
    }
}

/// A last local pass can close holes exposed by the longer exchange chains.
/// Do not pay for a lower total with a worse maximum day or an invalid timetable.
pub fn finish_gaps(a: &mut School, orig: &School, weights: [usize; 3]) {
    if shortage(a) != 0 || !conflicts(a, false).is_empty() {
        return;
    }
    let mut b = a.clone();
    b.lessons = compact_day(a);
    let total = |a: &School| (0..a.teachers.len()).map(|t| gaps(a, t)).sum::<usize>();
    if total(&b) < total(a)
        && preference_score(&b, orig, 2, weights) <= preference_score(a, orig, 2, weights)
        && conflicts(&b, false).is_empty()
        && orig
            .lessons
            .iter()
            .filter(|l| l.lock)
            .all(|l| b.lessons.contains(l))
    {
        *a = b
    }
}
