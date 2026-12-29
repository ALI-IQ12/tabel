//! Session-local coordination. No partial assignment can prove infeasibility
//! of the complete timetable. Checkpoints restore an incumbent, not solver memory.
use super::*;
use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};
#[derive(Default)]
pub(crate) struct Boost {
    pub hints: VecDeque<Vec<Lesson>>,
    pub rejects: VecDeque<Vec<Lesson>>,
    pub recent: Option<Instant>,
    pub started: Option<Instant>,
    pub misses: [u32; 2],
    pub worker: Option<highs::Job>,
    pub attempts: usize,
    pub frozen: Option<Vec<Lesson>>,
    pub next: usize,
    pub extra: usize,
    pub quality: bool,
    pub cores: usize,
    pub distributed: bool,
}
impl Boost {
    pub fn remember(&mut self, s: &School) {
        if self.hints.front() == Some(&s.lessons) {
            return;
        }
        self.hints.push_front(s.lessons.clone());
        self.hints.truncate(4);
        self.recent = Some(Instant::now());
    }
    pub fn hint(&self, current: &[Lesson], turn: usize) -> Vec<Lesson> {
        let prior = if self.hints.len() > 1 && turn % 3 == 2 {
            &self.hints[1]
        } else {
            current
        };
        let mut busy = HashSet::new();
        let mut cells = HashSet::new();
        let mut out = vec![];
        for &l in prior
            .iter()
            .chain(current)
            .chain(self.hints.iter().flatten())
        {
            if !busy.contains(&(l.t, l.k)) && !cells.contains(&(l.c, l.k)) {
                busy.insert((l.t, l.k));
                cells.insert((l.c, l.k));
                out.push(l);
            }
        }
        out
    }
    pub fn budget(&self, base: i32, left: u128, cp: bool, hot: bool) -> i32 {
        if hot {
            return base.min(3500);
        }
        let idx = cp as usize;
        let progressing = self
            .recent
            .is_some_and(|at| at.elapsed() < Duration::from_secs(2));
        let stalled = self.misses[idx] > self.misses[1 - idx] + 1;
        let offer = if stalled {
            (base / 2).max(250)
        } else if progressing && left > 45000 && self.misses[idx] > 0 {
            base.saturating_mul(2).min(45000)
        } else if self.misses[idx] >= 3 && left > 90000 {
            (base + 10000).min(45000)
        } else {
            base
        };
        offer
            .min((left * 2 / 3).min(i32::MAX as u128) as i32)
            .max(1)
    }
    pub fn rejected(&self, fixed: &[Lesson]) -> bool {
        let selected: HashSet<_> = fixed.iter().copied().collect();
        self.rejects
            .iter()
            .any(|dead| dead.iter().all(|x| selected.contains(x)))
    }
}
// Free lessons associated with the deficit and widen to shared teachers.
// Other placements become temporary equalities, never permanent locks.
fn zone(best: &School, radius: usize) -> Option<(School, Vec<Lesson>)> {
    let mut cs = HashSet::new();
    let mut ts = HashSet::new();
    let mut slots = HashSet::new();
    for (c, s, _) in deficits(best) {
        cs.insert(c);
        ts.extend(best.qualifies(c, s));
        for &d in &best.days {
            for p in 0..best.period_limit(c, d) {
                let k = d * 16 + p;
                if best.at(c, k).is_none() {
                    slots.insert(k);
                }
            }
        }
    }
    let mut sub = best.clone();
    let mut frozen = Vec::new();
    for l in &mut sub.lessons {
        if l.lock {
            continue;
        }
        let free = cs.contains(&l.c)
            || ts.contains(&l.t) && (radius > 0 || slots.contains(&l.k))
            || radius > 1 && slots.contains(&l.k);
        if !free {
            frozen.push(*l);
            l.lock = true;
        }
    }
    if frozen.is_empty() {
        return None;
    }
    sub.lessons.retain(|l| l.lock);
    Some((sub, frozen))
}
impl App {
    pub(super) fn boost_tick(&mut self) {
        if self.manager.throttled || self.refinement > 0 || !self.needs_more_search() {
            self.boost.worker = None;
            self.boost.frozen = None;
            return;
        }
        if let Some(job) = &self.boost.worker {
            let Some(out) = job.poll() else { return };
            let fixed = self.boost.frozen.take();
            self.boost.worker = None;
            match out {
                Ok(mut sol) => {
                    let base = self
                        .pending
                        .as_ref()
                        .map(|s| &s.school)
                        .unwrap_or(&self.db.school);
                    sol.days.clone_from(&base.days);
                    let locks: HashSet<_> =
                        base.lessons.iter().filter(|l| l.lock).copied().collect();
                    for l in &mut sol.lessons {
                        l.lock = locks.contains(l);
                    }
                    self.accept_complete(sol, true);
                }
                Err(highs::Stop::Limit)
                    if fixed.is_none()
                        && self.boost.extra == 1
                        && self.boost.distributed
                        && self.native_job.is_none() =>
                {
                    // One fresh ordering after the independent full search.
                    // Real day IDs, locks, scoped availability and bans are unchanged.
                    let base = self
                        .pending
                        .as_ref()
                        .map(|x| &x.school)
                        .unwrap_or(&self.db.school);
                    let ms = self.time_left().as_millis();
                    if base.classes.len() >= 18 && ms >= 1400 && base.days.len() > 1 {
                        let mut trial = base.clone();
                        trial.days.reverse();
                        self.boost.worker =
                            highs::Job::cp_sat(trial, Vec::new(), (ms / 3).min(1750) as i32, 0);
                        self.boost.extra += usize::from(self.boost.worker.is_some());
                    }
                }
                Err(highs::Stop::Infeasible) => {
                    if let Some(f) = fixed {
                        if self.boost.rejects.len() == 24 {
                            self.boost.rejects.pop_front();
                        }
                        self.boost.rejects.push_back(f);
                    }
                }
                _ => {}
            }
            return;
        }
        let left = self.time_left().as_millis();
        if left < 350
            || self.schedule_plan.blocked
            || self.highs_skipped.is_some()
                && self.native_job.is_none()
                && self.retry_after.is_none()
        {
            return;
        }
        let base = self
            .pending
            .as_ref()
            .map(|s| &s.school)
            .unwrap_or(&self.db.school);
        if self.boost.cores < 2
            || (self.boost.cores == 2 && self.native_job.is_some())
            || base.want() < 40
        {
            return;
        }
        let elapsed = self.boost.started.map_or(0, |v| v.elapsed().as_millis());
        if !self.boost.distributed
            && !self.schedule_plan.nearly_complete
            && (base.classes.len() >= 18 && highs::pools_available(base)
                || self.round > 0 && elapsed > 115)
            && self.cp_runs == 0
        {
            self.boost.distributed = true;
            // An independent feasibility pass: no partial hint or LP relaxation.
            // Limit the independent pass on two-core devices to leave time for the next strategy.
            self.boost.worker = highs::Job::cp_sat(
                base.clone(),
                Vec::new(),
                (left * 2 / 3).min(if self.boost.cores == 2 { 3900 } else { 7500 }) as i32,
                0,
            );
            self.boost.extra += usize::from(self.boost.worker.is_some());
            return;
        }
        if self.round < self.boost.next || self.boost.attempts >= 12 || self.round < 6 {
            return;
        }
        let Some(best) = self.candidate.as_ref() else {
            return;
        };
        let n = shortage(best);
        if n == 0 || n > Endgame::threshold(best.want()) {
            return;
        }
        let r = self.boost.attempts;
        self.boost.attempts += 1;
        self.boost.next = self.round + (10 << r.min(6));
        let Some((sub, fixed)) = zone(best, r % 3) else {
            return;
        };
        if self.boost.rejected(&fixed) {
            return;
        }
        self.boost.worker = highs::Job::cp_sat(
            sub,
            best.lessons.clone(),
            (left / 3).min(400 + 200 * r as u128) as i32,
            0,
        );
        if self.boost.worker.is_some() {
            self.boost.frozen = Some(fixed);
            self.boost.extra += 1;
        }
    }
}

// Store in app-private storage, independently of the approved school. A stale
// checkpoint cannot introduce changes to teachers, locks, limits or credentials.
#[derive(serde::Serialize, serde::Deserialize)]
struct Checkpoint {
    version: u8,
    original: School,
    incumbent: Vec<Lesson>,
    remaining: u64,
    seed: u32,
    pass: usize,
    budget: usize,
    mode: usize,
    method: usize,
    deep: bool,
    weights: [usize; 3],
}
impl Native {
    pub fn engine_checkpoint(&self) -> Option<Vec<u8>> {
        let x = &self.app;
        if !matches!(x.modal.as_str(), "running" | "paused")
            || x.page != "distribute"
            || x.comparing
            || x.search_source.as_ref() != Some(x.a())
        {
            return None;
        }
        let best = x.candidate.as_ref()?;
        let mut check = x.a().clone();
        check.lessons = best.lessons.clone();
        check.approved = best.approved;
        if check != *best {
            return None;
        }
        serde_json::to_vec(&Checkpoint {
            version: 1,
            original: x.a().clone(),
            incumbent: best.lessons.clone(),
            remaining: x.time_left().as_millis() as u64,
            seed: x.seed,
            pass: x.round,
            budget: x.seconds,
            mode: x.strategy,
            method: x.method,
            deep: x.deep,
            weights: x.search_weights,
        })
        .ok()
    }
    pub fn resume_engine_checkpoint(&mut self, bytes: &[u8]) -> bool {
        if bytes.len() > 8 * 1024 * 1024 || self.busy() || !self.app.modal.is_empty() {
            return false;
        }
        let Ok(c) = serde_json::from_slice::<Checkpoint>(bytes) else {
            return false;
        };
        if c.version != 1
            || c.original != *self.app.a()
            || c.mode > 2
            || c.method > 2
            || ![30, 60, 180, 600].contains(&c.budget)
            || c.remaining == 0
            || c.remaining > 1000 * c.budget as u64
            || c.pass > 100_000_000
            || !c.weights.iter().all(|x| (1..=3).contains(x))
        {
            return false;
        }
        let mut a = c.original.clone();
        a.lessons = c.incumbent;
        a.approved = false;
        if !a.verify()
            || !conflicts(&a, false).is_empty()
            || a.lessons.iter().filter(|l| l.lock).collect::<HashSet<_>>()
                != c.original
                    .lessons
                    .iter()
                    .filter(|l| l.lock)
                    .collect::<HashSet<_>>()
        {
            return false;
        }
        let mut recovered = App::default();
        recovered.db = self.app.db.clone();
        recovered.go("distribute");
        recovered.method = c.method;
        recovered.budget = match c.budget {
            600 => 2,
            180 => 1,
            _ => 0,
        };
        recovered.modal = if c.deep { "deep" } else { "preflight" }.into();
        let form = [
            ("seconds".into(), c.budget.to_string()),
            ("mode".into(), c.mode.to_string()),
            ("depth".into(), "12".into()),
            ("spacing".into(), c.weights[0].to_string()),
            ("gaps".into(), c.weights[1].to_string()),
            ("balance".into(), c.weights[2].to_string()),
        ]
        .into();
        if recovered
            .act(&Event {
                act: "start".into(),
                form,
                ..Default::default()
            })
            .is_err()
            || recovered.modal != "running"
        {
            return false;
        }
        recovered.search_weights = c.weights;
        recovered.seed = c.seed;
        recovered.round = c.pass;
        recovered.rounds = c.pass.saturating_add(recovered.initial_rounds);
        recovered.deadline = Some(Instant::now() + Duration::from_millis(c.remaining));
        recovered.consider(a, c.mode, false);
        recovered.history = std::mem::take(&mut self.app.history);
        recovered.redo = std::mem::take(&mut self.app.redo);
        self.app = recovered;
        self.invalidate_page();
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_budget_respects_heat_deadline_and_per_engine_history() {
        let mut state = Boost::default();
        state.misses = [4, 1];
        state.recent = Some(Instant::now());
        assert!(state.budget(20000, 250000, true, false) > 20000);
        assert_eq!(state.budget(20000, 250000, false, false), 10000);
        assert!(state.budget(20000, 250000, true, true) <= 3500);
        assert!(state.budget(20000, 780, true, false) <= 780);
    }
    #[test]
    fn restore_keeps_pins_and_rejects_changed_school() {
        let mut ui = Native::default();
        let mut a = School::sample();
        a.lessons.truncate(173);
        a.approved = false;
        ui.app.db.school = a.clone();
        ui.app.go("distribute");
        ui.app.method = 2;
        ui.app.modal = "preflight".into();
        ui.app
            .act(&Event {
                act: "start".into(),
                form: [("depth".into(), "12".into())].into(),
                ..Default::default()
            })
            .unwrap();
        ui.app.pause_search();
        let bytes = ui.engine_checkpoint().unwrap();
        let mut fresh = Native::default();
        fresh.app.db.school = a.clone();
        fresh.app.db.school.teachers[0].off.push(0);
        assert!(!fresh.resume_engine_checkpoint(&bytes));
        fresh.app.db.school = a.clone();
        assert!(fresh.resume_engine_checkpoint(&bytes));
        assert_eq!(fresh.app.a(), &a);
        assert_eq!(shortage(fresh.app.candidate.as_ref().unwrap()), 7);
        assert!(fresh.app.time_left() <= ui.app.time_left());
        assert!(!fresh.resume_engine_checkpoint(&bytes));
    }
    #[test]
    fn two_day_teacher_cut_without_a_single_oversubscribed_class() {
        let mut a = School::sample();
        a.lessons.clear();
        a.days = vec![0, 1];
        a.classes.truncate(3);
        a.teachers.truncate(1);
        a.teachers[0].classes.clear();
        a.teachers[0].subjects = vec![0, 1];
        a.teachers[0].load = 9;
        for c in &mut a.classes {
            c.goals.fill(0);
            c.goals[0] = 1;
            c.limits = [3; 7];
        }
        a.subjects[0].blocked = vec![1, 2];
        a.classes[2].goals[1] = 1;
        assert!(a.verify());
        assert!(capacity::joint_window(&a).is_some());
        a.subjects[0].blocked = vec![2];
        assert!(capacity::joint_window(&a).is_none());
    }
    #[test]
    fn local_cp_rescue_unfreezes_only_synthetic_locks() {
        let mut a = School::sample();
        a.lessons.truncate(176);
        let (trial, fixed) = zone(&a, 0).unwrap();
        let mut ans = highs::Job::cp_sat(trial, a.lessons.clone(), 3000, 0)
            .unwrap()
            .wait()
            .unwrap();
        let mut state = Boost::default();
        state.rejects.push_back(fixed.clone());
        assert!(state.rejected(&fixed));
        assert!(!state.rejected(&fixed[1..]));
        for l in &mut ans.lessons {
            l.lock = a.lessons.iter().any(|p| p.lock && p.c == l.c && p.k == l.k);
        }
        assert_eq!(ans.lessons.iter().filter(|l| l.lock).count(), 1);
        assert!(conflicts(&ans, false).is_empty());
        assert_eq!(shortage(&ans), 0);
    }
    #[test]
    fn cp_optimizes_signed_rows_and_restores_pinned_assignments() {
        let mut a = School::sample();
        a.classes.truncate(1);
        a.lessons.retain(|l| l.c == 0);
        for t in &mut a.teachers {
            t.classes.clear();
        }
        let out = highs::Job::optimize_cp(a.clone(), a.lessons.clone(), 1800, 2, [2; 3])
            .unwrap()
            .wait()
            .unwrap();
        assert!(out.lessons.contains(&a.lessons[0]));
        assert_eq!(shortage(&out), 0);
        assert!(conflicts(&out, false).is_empty());
    }
    #[test]
    fn one_cell_suggestion_is_scoped_and_not_applied() {
        let mut a = School::sample();
        a.days = vec![0, 1];
        a.lessons.clear();
        a.classes.truncate(1);
        for t in &mut a.teachers {
            t.classes.clear();
        }
        a.classes[0].goals.fill(0);
        a.classes[0].goals[0] = 1;
        a.classes[0].limits = [1; 7];
        a.subjects[0].blocked = vec![0];
        let before = a.clone();
        let mut plan = relief::Trial::new(&a);
        assert!(plan.step(&a, 0));
        let proposal = plan.answer.unwrap();
        assert_eq!(a, before);
        assert_eq!(proposal.subjects[0].exceptions.len(), 1);
        assert_eq!(proposal.subjects[0].blocked, vec![0]);
        assert!(!plan.approved);
    }
    #[test]
    fn hints_combine_without_duplicating_a_teacher_or_class() {
        let a = School::sample();
        let mut b = Boost::default();
        b.remember(&a);
        let mut alt = a.lessons[0];
        alt.t = a.lessons[1].t;
        let hint = b.hint(&[alt], 1);
        assert_eq!(hint[0], alt);
        assert_eq!(
            hint.iter().filter(|l| l.k == alt.k && l.t == alt.t).count(),
            1
        );
    }
}
