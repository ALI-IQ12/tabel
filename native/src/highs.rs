//! Shared sparse model for HiGHS (MIP) and OR-Tools (CP-SAT).
//! Keep the expanded assignment model for move budgets and quality costs.
//! The pooled feasibility model factors staff choices out of lesson columns.
//! Hard pins are fixed bounds. The incumbent is a hint, not a constraint.
mod components;
mod forced;
mod layout;
mod pools;
pub(crate) use pools::use_pools as pools_available;
mod patterns;
mod quality;
use crate::{
    model::*,
    solver::{conflicts, shortage},
};
use std::{
    collections::{BTreeMap, HashSet},
    sync::{mpsc, Arc},
};

#[link(name = "jadwali_highs")]
extern "C" {
    fn jadwali_highs_version() -> i32;
    fn jadwali_highs_session() -> u64;
    fn jadwali_highs_close(session: u64);
    fn jadwali_highs_solve(
        model: *const Model,
        session: u64,
        millis: i32,
        nodes: i32,
        first: i32,
    ) -> i32;
}
#[link(name = "jadwali_cpsat")]
extern "C" {
    fn jadwali_cp_new() -> *mut std::ffi::c_void;
    fn jadwali_cp_cancel(token: *mut std::ffi::c_void);
    fn jadwali_cp_free(token: *mut std::ffi::c_void);
    fn jadwali_cp_solve(
        model: *const Model,
        token: *mut std::ffi::c_void,
        ms: i32,
        seed: i32,
    ) -> i32;
}

// The worker owns a reference until SolveCpModel has stopped looking at the
// atomic. Dropping the UI job only signals cancellation and never blocks it.
struct Token(*mut std::ffi::c_void);
// SAFETY: the C++ pointer refers only to an atomic<bool>. Its lifetime is
// governed by Arc, and no thread gets a Rust reference to the pointee.
unsafe impl Send for Token {}
unsafe impl Sync for Token {}
impl Drop for Token {
    fn drop(&mut self) {
        unsafe { jadwali_cp_free(self.0) }
    }
}
#[derive(Clone)]
enum Engine {
    Highs(u64),
    CpSat(Arc<Token>, i32),
}
pub fn version() -> i32 {
    unsafe { jadwali_highs_version() }
}
#[repr(C)]
struct Model {
    columns: i32,
    rows: i32,
    nonzeros: i32,
    warm_count: i32,
    start: *const i32,
    index: *const i32,
    value: *const f64,
    cost: *const f64,
    lower: *const f64,
    upper: *const f64,
    row_lower: *const f64,
    row_upper: *const f64,
    warm_index: *const i32,
    solution: *mut f64,
}
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Retained,
    Need(usize, usize),
    Day(usize, usize, usize),
    Early(usize, usize, usize),
    Class(usize, usize),
    ClassDay(usize, usize),
    Teacher(usize, usize),
    Week(usize),
    Daily(usize, usize),
    Chain(usize, usize, usize),
}
#[derive(Default)]
struct Rows {
    map: BTreeMap<Key, (usize, usize, Vec<i32>)>,
    nnz: usize,
}
impl Rows {
    #[allow(clippy::too_many_arguments)]
    fn lesson(
        &mut self,
        a: &School,
        l: &Lesson,
        i: i32,
        required_cell: usize,
        cap: usize,
        covered: bool,
        late: bool,
    ) {
        let (c, s, k) = (l.c, l.s, l.k);
        let d = k / 16;
        let goal = a.classes[c].goals[s];
        self.add(Key::Need(c, s), goal, goal, i);
        self.add(Key::Class(c, k), required_cell, 1, i);
        if a.classes[c].flexible[d] {
            self.add(Key::ClassDay(c, d), 0, a.cap(c, d), i);
        }
        self.add(Key::Day(c, s, d), usize::from(covered), cap, i);
        if late && !(5..=6).contains(&(k % 16)) {
            self.add(Key::Early(c, s, d), 0, 1, i)
        }
    }
    fn teacher(&mut self, a: &School, t: usize, k: usize, i: i32) {
        let (d, p) = (k / 16, k % 16);
        let teacher = &a.teachers[t];
        self.add(Key::Teacher(t, k), 0, 1, i);
        if teacher.load > 0 {
            self.add(Key::Week(t), 0, teacher.load, i)
        }
        if teacher.max > 0 {
            self.add(Key::Daily(t, d), 0, teacher.max, i)
        }
        let m = teacher.chain;
        if m > 0 && m < a.periods {
            for start in p.saturating_sub(m)..=p.min(a.periods - m - 1) {
                self.add(Key::Chain(t, d, start), 0, m, i)
            }
        }
    }
    fn add(&mut self, key: Key, min: usize, max: usize, col: i32) {
        self.map
            .entry(key)
            .or_insert_with(|| (min, max, Vec::new()))
            .2
            .push(col);
        self.nnz += 1;
    }
}
#[derive(Debug, PartialEq)]
pub enum Stop {
    Size,
    Infeasible,
    Limit,
    Error,
    Invalid,
}
#[derive(Clone, Copy)]
pub(crate) enum Goal {
    Feasible {
        max_changes: Option<usize>,
    },
    /// Alternate unrestricted attempts with the original order and hints.
    Retry,
    Improve(usize, [usize; 3]),
}
fn run(
    a: &School,
    warm: &[Lesson],
    engine: &Engine,
    millis: i32,
    goal_kind: Goal,
    nodes: i32,
) -> Result<School, Stop> {
    let started = std::time::Instant::now();
    if matches!(goal_kind, Goal::Feasible { max_changes: None })
        && a.classes.len() >= 8
        && (warm.is_empty() || matches!(engine, Engine::Highs(_)))
        && a.verify()
        && conflicts(a, true).is_empty()
    {
        if let Some(result) = components::split(a, warm, engine, millis, nodes) {
            return result;
        }
    }
    let minimum = match goal_kind {
        Goal::Feasible {
            max_changes: Some(n),
        } => a.lessons.len().saturating_sub(n),
        _ => 0,
    };
    let warm = warm.iter().copied().collect::<HashSet<_>>();
    let mut retained_count = 0;
    if !a.verify() || a.want() == 0 || !conflicts(a, true).is_empty() {
        return Err(Stop::Invalid);
    }
    if matches!(goal_kind, Goal::Feasible { max_changes: None }) && pools::use_pools(a) {
        match pools::solve(a, &warm, engine, started, millis, nodes) {
            Err(Stop::Size) => {}
            r => return r,
        }
    }
    let pinned: HashSet<_> = a
        .lessons
        .iter()
        .filter(|l| l.lock)
        .map(|l| (l.c, l.k))
        .collect();
    let saved: HashSet<_> = a.lessons.iter().copied().collect();
    let mut rows = Rows::default();
    let mut columns = Vec::new();
    let mut costs = Vec::new();
    let mut lower = Vec::new();
    let mut hint = Vec::new();
    // A partial hint can send HiGHS into a long MIP repair before it
    // explores the full model. Start cold for new timetables. Never strip
    // bounds, including locked lessons or a nearby repair's move budget.
    let cold = matches!(engine, Engine::Highs(_))
        && matches!(goal_kind, Goal::Feasible { max_changes: None })
        && a.lessons.iter().all(|l| l.lock);
    let grouped = cold && pools::use_pools(a);
    let order = layout::Order::new(a, grouped);
    for &c in &order.classes {
        let cl = &a.classes[c];
        let required_cell = usize::from(layout::full_week(a, c));
        for &s in &order.subjects {
            let goal = cl.goals[s];
            if goal == 0 {
                continue;
            }
            let mut teachers = a.qualifies(c, s);
            let (cap, cover, late) = a.rule_for(c, s, &teachers);
            if grouped {
                teachers.sort_by_key(|&t| order.teacher_rank[t]);
            }
            let offset = columns.len();
            for &d in &a.days {
                let dayoffset = columns.len();
                for p in 0..a.period_limit(c, d) {
                    if a.subjects[s].forbidden(c, d, p) {
                        continue;
                    }
                    let k = d * 16 + p;
                    for &t in &teachers {
                        let teacher = &a.teachers[t];
                        if !teacher.available(c, s, k) {
                            continue;
                        }
                        let l = Lesson {
                            c,
                            s,
                            t,
                            k,
                            lock: pinned.contains(&(c, k)),
                        };
                        let was = saved.contains(&l);
                        if l.lock && !was {
                            continue;
                        }
                        let i = columns.len() as i32;
                        if i >= 30000 || rows.map.len() > 30000 || rows.nnz > 350000 {
                            return Err(Stop::Size);
                        }
                        if !cold && warm.contains(&l) {
                            hint.push(i)
                        }
                        if was && minimum > 0 {
                            retained_count += 1;
                            rows.add(Key::Retained, minimum, saved.len(), i);
                        }
                        columns.push(l);
                        lower.push(if l.lock { 1. } else { 0. });
                        let retained = if !was {
                            0.
                        } else if matches!(goal_kind, Goal::Improve(0, _)) {
                            -1_000_000.
                        } else {
                            -1.
                        };
                        let morning = if matches!(goal_kind, Goal::Improve(1, _)) {
                            let weight = (a.subjects[s].morning - 1) as f64 * 2.
                                + if goal >= 5 { 0.6 } else { 0. };
                            p as f64 * weight
                        } else {
                            0.
                        };
                        costs.push(retained + morning);
                        rows.lesson(a, &l, i, required_cell, cap, cover.contains(&d), late);
                        rows.teacher(a, t, k, i);
                    }
                }
                if columns.len() == dayoffset && cover.contains(&d) {
                    return Err(Stop::Infeasible);
                }
            }
            if columns.len() - offset < goal {
                return Err(Stop::Infeasible);
            }
        }
    }
    if a.teachers.iter().all(|t| t.load > 0)
        && a.teachers.iter().map(|t| t.load).sum::<usize>() == a.want()
    {
        pools::matching::tighten(a, &mut rows)?;
        for (key, (lo, hi, _)) in &mut rows.map {
            if matches!(key, Key::Week(_)) {
                *lo = *hi;
            }
        }
    }
    if retained_count < minimum {
        return Err(Stop::Infeasible);
    }
    if rows.map.len() > 30000 || rows.nnz > 350000 {
        return Err(Stop::Size);
    }
    let mut start = vec![0i32];
    let mut index = Vec::new();
    let mut lo = Vec::new();
    let mut hi = Vec::new();
    let mut entries = rows.map.into_iter().collect::<Vec<_>>();
    if grouped {
        entries.sort_unstable_by_key(|(key, (_, _, idx))| {
            layout::grouped_key(key, idx, &order.teacher_rank)
        });
    }
    for (key, (min, max, mut idx)) in entries {
        // A single variable cannot collide with another lesson. When a
        // class is full, its sole option is already implied by weekly totals.
        if grouped && idx.len() == 1 && matches!(key, Key::Class(..) | Key::Teacher(..)) {
            continue;
        }
        lo.push(if grouped && min == 0 && !matches!(key, Key::Day(..)) {
            -1e30
        } else {
            min as f64
        });
        hi.push(max as f64);
        index.append(&mut idx);
        start.push(index.len() as i32);
    }
    let mut value = vec![1.0; index.len()];
    let mut upper = vec![1.0; columns.len()];
    if let Goal::Improve(mode, weights) = goal_kind {
        let quality = if mode == 2 && matches!(engine, Engine::CpSat(..)) {
            patterns::build(a, &columns, &warm, &mut hint)
                .or_else(|_| quality::Quality::build(a, &columns, mode, weights))?
        } else {
            quality::Quality::build(a, &columns, mode, weights)?
        };
        for (cost, max) in quality.variables {
            costs.push(cost);
            lower.push(0.);
            upper.push(max);
        }
        for (mut pos, mut neg, min, max) in quality.bounds {
            index.append(&mut pos);
            value.resize(index.len(), 1.);
            index.append(&mut neg);
            value.resize(index.len(), -1.);
            lo.push(min);
            hi.push(max);
            start.push(index.len() as i32);
        }
        if costs.len() > 30000 || lo.len() > 30000 || index.len() > 350000 {
            return Err(Stop::Size);
        }
    }
    let answer = invoke(
        engine,
        started,
        millis,
        nodes,
        !matches!(goal_kind, Goal::Improve(..)),
        &costs,
        &lower,
        &upper,
        &lo,
        &hi,
        &start,
        &index,
        &value,
        &hint,
    )?;
    let mut result = a.clone();
    result.approved = false;
    result.lessons = columns
        .into_iter()
        .zip(answer)
        .filter_map(|(l, x)| (x > 0.5).then_some(l))
        .collect();
    if result.lessons.iter().filter(|l| saved.contains(l)).count() < minimum
        || result.lessons.len() != a.want()
        || shortage(&result) > 0
        || a.lessons
            .iter()
            .any(|l| l.lock && !result.lessons.contains(l))
        || !conflicts(&result, false).is_empty()
    {
        return Err(Stop::Invalid);
    }
    Ok(result)
}
#[allow(clippy::too_many_arguments)]
fn invoke(
    engine: &Engine,
    started: std::time::Instant,
    millis: i32,
    nodes: i32,
    feasibility: bool,
    costs: &[f64],
    lower: &[f64],
    upper: &[f64],
    lo: &[f64],
    hi: &[f64],
    start: &[i32],
    index: &[i32],
    value: &[f64],
    hint: &[i32],
) -> Result<Vec<f64>, Stop> {
    if costs.len() > 30000 || lo.len() > 30000 || index.len() > 350000 {
        return Err(Stop::Size);
    }
    if feasibility && millis > 30 && started.elapsed().as_millis() < millis as u128 {
        let end = (std::time::Instant::now() + std::time::Duration::from_millis(6))
            .min(started + std::time::Duration::from_millis(millis as u64));
        if let Some(x) = forced::witness(lower, upper, lo, hi, start, index, value, end) {
            return Ok(x);
        }
    }
    let mut answer = vec![0.0; costs.len()];
    let model = Model {
        columns: costs.len() as i32,
        rows: lo.len() as i32,
        nonzeros: index.len() as i32,
        warm_count: hint.len() as i32,
        start: start.as_ptr(),
        index: index.as_ptr(),
        value: value.as_ptr(),
        cost: costs.as_ptr(),
        lower: lower.as_ptr(),
        upper: upper.as_ptr(),
        row_lower: lo.as_ptr(),
        row_upper: hi.as_ptr(),
        warm_index: hint.as_ptr(),
        solution: answer.as_mut_ptr(),
    };
    let remaining = millis.saturating_sub(started.elapsed().as_millis() as i32);
    if remaining <= 0 {
        return Err(Stop::Limit);
    }
    let first = i32::from(feasibility);
    let rc = match engine {
        Engine::Highs(session) => unsafe {
            // The Android HiGHS bridge rejects any single call above 20 s.
            // Only cap this call, leaving the search deadline and CP-SAT budget intact.
            jadwali_highs_solve(&model, *session, remaining.min(20_000), nodes, first)
        },
        Engine::CpSat(token, seed) => unsafe {
            jadwali_cp_solve(
                &model,
                token.0,
                remaining,
                if first == 1 { (*seed).max(0) } else { -1 },
            )
        },
    };
    match rc {
        1 | 2 => {}
        0 => return Err(Stop::Limit),
        3 => return Err(Stop::Infeasible),
        _ => return Err(Stop::Error),
    }
    Ok(answer)
}
pub struct Job {
    stopped: Arc<std::sync::atomic::AtomicBool>,
    engine: Engine,
    rx: mpsc::Receiver<Result<School, Stop>>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stopped
            .store(true, std::sync::atomic::Ordering::Relaxed);
        match &self.engine {
            Engine::Highs(session) => unsafe { jadwali_highs_close(*session) },
            Engine::CpSat(token, _) => unsafe { jadwali_cp_cancel(token.0) },
        }
    }
}
impl Job {
    pub fn start(a: School, ms: i32, mode: usize) -> Option<Self> {
        let goal = if shortage(&a) == 0 {
            Goal::Improve(mode, [2; 3])
        } else {
            Goal::Feasible { max_changes: None }
        };
        Self::launch(a.clone(), a.lessons, ms, goal, 600_000)
    }
    pub(crate) fn launch(
        a: School,
        warm: Vec<Lesson>,
        ms: i32,
        goal: Goal,
        nodes: i32,
    ) -> Option<Self> {
        let session = unsafe { jadwali_highs_session() };
        if session == 0 {
            return None;
        }
        Self::spawn(Engine::Highs(session), a, warm, ms, goal, nodes)
    }
    pub(crate) fn cp_sat(a: School, warm: Vec<Lesson>, ms: i32, seed: i32) -> Option<Self> {
        let token = unsafe { jadwali_cp_new() };
        if token.is_null() {
            return None;
        }
        Self::spawn(
            Engine::CpSat(Arc::new(Token(token)), seed),
            a,
            warm,
            ms,
            Goal::Feasible { max_changes: None },
            0,
        )
    }
    pub(crate) fn optimize_cp(
        a: School,
        warm: Vec<Lesson>,
        ms: i32,
        mode: usize,
        weights: [usize; 3],
    ) -> Option<Self> {
        let token = unsafe { jadwali_cp_new() };
        if token.is_null() {
            return None;
        }
        Self::spawn(
            Engine::CpSat(Arc::new(Token(token)), 0),
            a,
            warm,
            ms,
            Goal::Improve(mode, weights),
            0,
        )
    }
    pub(crate) fn is_cp(&self) -> bool {
        matches!(self.engine, Engine::CpSat(..))
    }
    fn spawn(
        engine: Engine,
        a: School,
        warm: Vec<Lesson>,
        ms: i32,
        goal: Goal,
        nodes: i32,
    ) -> Option<Self> {
        let (tx, rx) = mpsc::channel();
        let stopped = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let job = Self {
            stopped: stopped.clone(),
            engine: engine.clone(),
            rx,
        };
        std::thread::Builder::new()
            .name(
                if job.is_cp() {
                    "jadwali-cpsat"
                } else {
                    "jadwali-highs"
                }
                .into(),
            )
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let res =
                    if matches!(engine, Engine::CpSat(..)) && matches!(goal, Goal::Improve(2, _)) {
                        patterns::refine(&a, &warm, &engine, ms, goal, nodes, &stopped)
                    } else {
                        run(&a, &warm, &engine, ms, goal, nodes)
                    };
                let _ = tx.send(res);
            })
            .ok()?;
        Some(job)
    }
    pub fn poll(&self) -> Option<Result<School, Stop>> {
        match self.rx.try_recv() {
            Ok(x) => Some(x),
            Err(mpsc::TryRecvError::Empty) => None,
            _ => Some(Err(Stop::Error)),
        }
    }
    pub fn wait(self) -> Option<School> {
        self.rx.recv().ok()?.ok()
    }
}
#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn long_session_accepts_a_quality_round_above_the_highs_call_limit() {
        let mut a = School::sample();
        a.classes.truncate(1);
        a.lessons.retain(|l| l.c == 0);
        for t in &mut a.teachers {
            t.classes.clear();
        }
        let solved = Job::start(a.clone(), 30_000, 2)
            .unwrap()
            .wait()
            .expect("a long search must still invoke HiGHS with an accepted time limit");
        assert_eq!(shortage(&solved), 0);
        assert!(conflicts(&solved, false).is_empty());
        assert!(solved.lessons.contains(&a.lessons[0]));
    }
    #[test]
    fn quality_and_retention_on_the_native_solver() {
        let mut a = School::sample();
        a.classes.truncate(1);
        a.lessons.retain(|l| l.c == 0);
        for t in &mut a.teachers {
            t.classes.clear();
        }
        assert!(a.verify());
        for mode in 0..3 {
            let b = Job::launch(
                a.clone(),
                a.lessons.clone(),
                2500,
                Goal::Improve(mode, [1, 2, 3]),
                3000,
            )
            .unwrap()
            .wait()
            .expect("valid warm start");
            assert!(conflicts(&b, false).is_empty());
            assert_eq!(shortage(&b), 0);
            assert!(b.lessons.contains(&a.lessons[0]));
        }
        let mut partial = a.clone();
        partial.lessons.truncate(26);
        let b = Job::launch(
            partial.clone(),
            a.lessons.clone(),
            2000,
            Goal::Feasible {
                max_changes: Some(0),
            },
            30000,
        )
        .unwrap()
        .wait()
        .unwrap();
        assert!(partial.lessons.iter().all(|l| b.lessons.contains(l)));
        assert_eq!(shortage(&b), 0);
    }
    #[test]
    fn cp_sat_fills_missing_lessons_and_obeys_pins() {
        let mut a = School::sample();
        let pin = a.lessons[0];
        assert!(pin.lock);
        a.lessons.truncate(173);
        for seed in [0, 1] {
            let job = Job::cp_sat(a.clone(), a.lessons.clone(), 10000, seed).unwrap();
            assert!(job.is_cp());
            let result = job
                .wait()
                .expect("CP-SAT must complete the 180-lesson test case");
            assert_eq!(result.lessons.len(), 180);
            assert!(result.lessons.contains(&pin));
            assert!(conflicts(&result, false).is_empty());
        }
    }
    #[test]
    fn native_models_obey_day_class_and_combined_bans() {
        let mut a = School::sample();
        a.lessons.clear();
        a.days = vec![0, 1];
        a.periods = 2;
        a.times.clear();
        a.classes.truncate(1);
        a.classes[0].goals.fill(0);
        a.classes[0].goals[3] = 1;
        a.classes[0].limits.fill(2);
        for t in &mut a.teachers {
            t.classes.clear();
        }
        a.subjects[3].bans = vec![(0, None, Some(0)), (1, Some(0), None)];
        for cp in [false, true] {
            let job = if cp {
                Job::cp_sat(a.clone(), vec![], 5000, 2)
            } else {
                Job::start(a.clone(), 5000, 0)
            };
            let out = job.unwrap().wait().expect("one slot remains");
            assert_eq!(out.lessons.len(), 1);
            assert_eq!(out.lessons[0].k, 16);
            assert!(conflicts(&out, false).is_empty());
        }
        a.subjects[3].bans.push((0, Some(0), Some(1)));
        assert!(Job::start(a.clone(), 5000, 0).unwrap().wait().is_none());
        assert!(Job::cp_sat(a, vec![], 5000, 3).unwrap().wait().is_none());
    }
    #[test]
    fn native_ip() {
        assert!(version() > 10000);
        let mut a = School::sample();
        a.lessons.retain(|l| l.lock);
        let b = Job::start(a.clone(), 10000, 1)
            .unwrap()
            .wait()
            .expect("complete schedule");
        assert!(conflicts(&b, false).is_empty());
        assert_eq!(b.lessons.len(), 180);
        assert!(b.lessons.contains(&a.lessons[0]));
    }
}
