#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
mod background;
mod backup;
#[cfg(any(target_os = "android", feature = "host-highs"))]
mod boost;
mod calendar;
pub mod capacity;
pub mod document;
pub mod editor;
mod forms;
#[cfg(any(target_os = "android", feature = "host-highs"))]
pub mod highs;
mod library;
pub mod model;
mod native;
pub mod office;
mod pages;
mod quick;
mod relief;
pub mod render;
pub mod reports;
mod review;
pub mod solver;
mod stages;
pub mod storage;
mod strategy;
mod theme;
mod touch;
pub mod viewport;
use model::*;
pub use native::Native;
use serde::Deserialize;

use solver::*;

use std::collections::BTreeMap;
type Res = Result<(), String>;
type Form = BTreeMap<String, String>;
fn field<'a>(data: &'a Form, k: &str) -> &'a str {
    data.get(k).map(|s| s.trim()).unwrap_or("")
}
fn num(v: &str) -> usize {
    v.parse().unwrap_or(0)
}
fn n(data: &Form, k: &str) -> usize {
    num(field(data, k))
}
fn ban_key(p: usize, c: usize, d: usize) -> String {
    if c == 0 && d == 0 {
        format!("p{p}")
    } else {
        format!("ban-{c}-{d}-{p}")
    }
}
fn ban_scope(f: &Form, p: usize) -> SubjectBan {
    (
        p,
        n(f, "banclass").checked_sub(1),
        n(f, "banday").checked_sub(1),
    )
}
// A general ban can only be removed at the scope where it was set.
fn inherited_ban(f: &Form, selected: impl Fn(usize, usize) -> bool) -> Option<&'static str> {
    let (c, d) = (n(f, "banclass"), n(f, "banday"));
    if selected(c, d) {
        return None;
    }
    if (c > 0 || d > 0) && selected(0, 0) {
        Some("الكل")
    } else if c > 0 && selected(0, d) {
        Some("كل الصفوف")
    } else if d > 0 && selected(c, 0) {
        Some("كل الأيام")
    } else {
        None
    }
}
fn period_label(p: usize, inherited: Option<&str>) -> String {
    if let Some(scope) = inherited {
        format!("{} · {scope}", NUM[p])
    } else {
        format!("الحصة {}", NUM[p])
    }
}
fn parse_ban(k: &str) -> Option<SubjectBan> {
    let mut xs = k.strip_prefix("ban-")?.split('-');
    let c = xs.next()?.parse::<usize>().ok()?.checked_sub(1);
    let d = xs.next()?.parse::<usize>().ok()?.checked_sub(1);
    Some((xs.next()?.parse().ok()?, c, d))
}
fn filter_ids(data: &Form, key: &str, size: usize) -> Vec<usize> {
    (0..size)
        .filter(|i| data.contains_key(&format!("{key}{i}")))
        .collect()
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Event {
    act: String,
    v: String,
    form: Form,
    date: String,
    day: usize,
    seed: u32,
}
#[derive(Default)]
struct App {
    #[cfg(any(target_os = "android", feature = "host-highs"))]
    boost: boost::Boost,
    db: Store,
    page: String,
    modal: String,
    report: String,
    mode: String,
    day: usize,
    c: usize,
    t: usize,
    absent: usize,
    subject: usize,
    search: String,
    swap: Option<(usize, usize)>,
    menu: bool,
    history: Vec<Store>,
    redo: Vec<Store>,
    pending: Option<Store>,
    import_preview: Option<Store>,
    candidate: Option<School>,
    search_source: Option<School>,
    native_won: bool,
    #[cfg(any(target_os = "android", feature = "host-highs"))]
    native_job: Option<highs::Job>,
    #[cfg(any(target_os = "android", feature = "host-highs"))]
    feasibility_started: bool,
    #[cfg(any(target_os = "android", feature = "host-highs"))]
    quality_mode: Option<usize>,
    #[cfg(any(target_os = "android", feature = "host-highs"))]
    quality_start: std::time::Duration,
    tree: Tree,
    manager: portfolio::Portfolio,
    endgames: [Endgame; 3],
    missing_open: bool,
    #[cfg(any(target_os = "android", feature = "host-highs"))]
    retry_after: Option<std::time::Instant>,
    schedule_plan: strategy::Plan,
    search_counts: [usize; 4],
    cp_runs: usize,
    cp_complete: bool,
    highs_runs: usize,
    highs_complete: bool,
    #[cfg(any(target_os = "android", feature = "host-highs"))]
    highs_skipped: Option<&'static str>,
    deep: bool,
    ended_by: &'static str,
    relief: relief::Trial,
    trial_round: usize,
    auto_trial: bool,
    round: usize,
    rounds: usize,
    initial_rounds: usize,
    seconds: usize,
    refinement: usize,
    checks: usize,
    comparing: bool,
    search_weights: [usize; 3],
    deadline: Option<std::time::Instant>,
    paused_remaining: Option<std::time::Duration>,
    elapsed: std::time::Duration,
    alternatives: [Option<(School, bool)>; 3],
    score: (usize, u64),
    strategy: usize,
    seed: u32,
    date: String,
    notice: String,
    effect: String,
    file: String,
    save: bool,
    plan: Vec<Lesson>,
    today: usize,
    trail: Vec<String>,
    seen: bool,
    zoom: usize,
    compact: bool,
    expanded_subject: Option<usize>,
    swap_mode: bool,
    highlight: Option<usize>,
    method: usize,
    priority: usize,
    budget: usize,
    scope_c: usize,
    scope_s: usize,
    experiment: usize,
}
impl App {
    fn a(&self) -> &School {
        &self.db.school
    }
    fn review_school(&self) -> &School {
        self.candidate
            .as_ref()
            .or_else(|| self.pending.as_ref().map(|p| &p.school))
            .unwrap_or(self.a())
    }
    fn fix(&mut self) {
        let a = &self.db.school;
        self.compact = self.db.compact;
        self.c = self.c.min(a.classes.len().saturating_sub(1));
        self.t = self.t.min(a.teachers.len().saturating_sub(1));
        self.absent = self.absent.min(a.teachers.len().saturating_sub(1));
        self.subject = self.subject.min(a.subjects.len().saturating_sub(1));
        if !a.days.contains(&self.day) {
            self.day = a.days[0]
        }
    }
    fn clear_candidates(&mut self) {
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        {
            self.boost.worker = None;
            self.boost.frozen = None;
        }
        self.manager.idle();
        self.search_source = None;
        self.relief = Default::default();
        self.auto_trial = false;
        self.import_preview = None;
        self.pending = None;
        self.candidate = None;
        self.alternatives = Default::default();
        self.comparing = false;
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        {
            self.native_job = None;
        }
    }
    fn go(&mut self, page: &str) {
        if !self.page.is_empty() && self.page != page {
            if self.trail.len() > 24 {
                self.trail.remove(0);
            }
            self.trail.push(self.page.clone());
        }
        if page == "distribute" && self.page != "distribute" {
            self.method = usize::from(!self.a().lessons.is_empty());
            self.priority = 2;
        }
        self.page = page.into();
        self.highlight = None;
        self.expanded_subject = None;
        self.swap_mode = false;
        self.scope_c = 0;
        self.scope_s = 0;
        if page == "home" {
            self.mode = "class".into()
        }
        self.deadline = None;
        self.paused_remaining = None;
        self.clear_candidates();
        self.modal.clear();
        self.menu = false;
        self.search.clear();
        self.swap = None;
        self.plan.clear();
        self.effect = "top".into();
    }
    fn commit(&mut self, mut next: Store, msg: &str) {
        if self.history.len() >= 14 {
            self.history.remove(0);
        }
        if !matches!(self.modal.as_str(), "fresh" | "import" | "confirm:fresh")
            && !next.school.approved
            && self.a().approved
            && next.school != *self.a()
            && self.db.versions.len() == next.versions.len()
        {
            next.versions.insert(
                0,
                Version {
                    title: "المعتمد قبل التعديل".into(),
                    date: self.date.clone(),
                    school: self.a().clone(),
                }
                .into(),
            );
        }
        self.history.push(std::mem::replace(&mut self.db, next));
        self.redo.clear();
        self.modal.clear();
        self.swap_mode &= matches!(self.page.as_str(), "week" | "reports");
        self.swap = None;
        self.plan.clear();
        self.save = true;
        self.notice = msg.into();
        self.fix();
    }
    fn availability_scope(&self) -> Vec<Option<usize>> {
        if let Some(id) = self.scope_c.checked_sub(1) {
            return self
                .a()
                .grade_groups()
                .into_iter()
                .find(|(_, ids)| ids.contains(&id))
                .map(|(_, ids)| ids.into_iter().map(Some).collect())
                .unwrap_or_default();
        }
        vec![None]
    }
    // A broader ban is visible in narrower scopes, but it can only be
    // removed where it was set. Availability of other subjects is unchanged.
    fn availability(&self, k: usize) -> (bool, bool) {
        let Some(t) = self.a().teachers.get(self.t) else {
            return (false, true);
        };
        let c = self.scope_c.checked_sub(1);
        let s = self.scope_s.checked_sub(1);
        let mut blocked = t.off.contains(&k);
        let mut inherited = blocked && (c.is_some() || s.is_some());
        for &(slot, cl, sub) in &t.scoped {
            if k == slot && (cl.is_none() || cl == c) && (sub.is_none() || sub == s) {
                blocked = true;
                inherited |= cl != c || sub != s;
            }
        }
        (blocked, inherited)
    }
    fn consider(&mut self, res: School, mode: usize, native: bool) {
        if !conflicts(&res, false).is_empty() {
            return;
        }
        let source = self
            .pending
            .as_ref()
            .map(|s| &s.school)
            .unwrap_or(&self.db.school);
        let score = preference_score(&res, source, mode, self.search_weights);
        let elapsed =
            std::time::Duration::from_secs(self.seconds as u64).saturating_sub(self.time_left());
        if self.comparing {
            let slot = &mut self.alternatives[mode];
            if slot.as_ref().is_none_or(|(prior, _)| {
                score < preference_score(prior, source, mode, self.search_weights)
            }) {
                self.manager.gained(mode, score.0, self.round / 3, elapsed);
                *slot = Some((res.clone(), native));
            }
        }
        if mode == self.strategy && score < self.score {
            #[cfg(any(target_os = "android", feature = "host-highs"))]
            self.boost.remember(&res);
            if !self.comparing {
                self.manager.gained(mode, score.0, self.round, elapsed);
            }
            self.candidate = Some(res);
            self.native_won = native;
            self.score = score;
        }
    }
    fn time_left(&self) -> std::time::Duration {
        self.paused_remaining
            .or_else(|| {
                self.deadline
                    .map(|end| end.saturating_duration_since(std::time::Instant::now()))
            })
            .unwrap_or_default()
    }
    fn pause_search(&mut self) {
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        {
            self.boost.worker = None;
            self.boost.frozen = None;
        }
        if self.modal != "running" {
            return;
        }
        let remaining = self.time_left();
        if remaining.is_zero() {
            self.ended_by = "انتهى الوقت المحدد";
            self.finish_search();
            return;
        }
        self.paused_remaining = Some(remaining);
        self.deadline = None;
        self.modal = "paused".into();
        self.manager.idle();
        // End the worker as well as the foreground slices. A later session
        // can start from the retained best timetable.
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        {
            if self.native_job.take().is_some() && self.quality_mode.is_none() {
                self.feasibility_started = false;
            }
        }
    }
    fn resume_search(&mut self) {
        if self.modal != "paused" {
            return;
        }
        if let Some(left) = self.paused_remaining.take() {
            self.deadline = Some(std::time::Instant::now() + left);
            self.modal = "running".into();
        }
    }
    fn finish_search(&mut self) {
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        {
            self.boost.worker = None;
            self.boost.frozen = None;
        }
        self.manager.idle();
        let budget = std::time::Duration::from_secs(self.seconds as u64);
        self.elapsed = budget.saturating_sub(self.time_left());
        self.deadline = None;
        self.paused_remaining = None;
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        {
            self.native_job = None;
        }
        for (school, _) in self.alternatives.iter_mut().flatten() {
            settle_class_gaps(school);
        }
        if let Some(school) = self.candidate.as_mut() {
            settle_class_gaps(school);
        }
        if self.ended_by.is_empty() {
            self.ended_by = if self.page == "whatif" {
                "انتهت المعاينة"
            } else {
                "اكتملت الحصص والمراجعة"
            }
        }
        if self.comparing {
            if self.page != "whatif" {
                diversify_options(
                    &mut self.alternatives,
                    self.search_source.as_ref().unwrap_or(&self.db.school),
                    self.search_weights,
                );
            }
            if let Some((mode, Some((best, origin)))) = self
                .alternatives
                .iter()
                .enumerate()
                .filter(|(_, v)| v.is_some())
                .min_by_key(|(_, v)| shortage(&v.as_ref().unwrap().0))
            {
                self.candidate = Some(best.clone());
                self.native_won = *origin;
                self.strategy = mode;
            }
        }
        self.modal = "result".into();
        if self.page == "distribute" && self.candidate.as_ref().is_some_and(|a| shortage(a) > 0) {
            self.relief = relief::Trial::new(self.review_school());
            self.auto_trial = self.relief.len() > 0;
            self.trial_round = 0;
        }
    }
    fn refine(&mut self) {
        let count = if self.comparing { 3 } else { 1 };
        let phase = self.refinement / self.checks;
        if phase >= count {
            self.finish_search();
            return;
        }
        let mode = if self.comparing { phase } else { self.strategy };
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        if self.refinement % self.checks == 0 {
            self.native_job = None;
            self.quality_start = self.time_left();
        }
        let src = self
            .pending
            .as_ref()
            .map(|s| &s.school)
            .unwrap_or(&self.db.school);
        let target = if self.comparing {
            self.alternatives[mode].as_mut().map(|p| &mut p.0)
        } else {
            self.candidate.as_mut()
        };
        let start = self.refinement % self.checks;
        if let Some(school) = target.filter(|b| shortage(b) == 0) {
            let n = school.lessons.len();
            let limit = self.checks.min(n * school.days.len() * school.periods * 4);
            let batch = (36000 / n.max(1)).clamp(5, 200);
            let end = (start + batch).min(limit);
            improve_range(school, src, mode, self.search_weights, start, end);
            if mode == 2 && end >= limit {
                finish_gaps(school, src, self.search_weights)
            }
            self.refinement = phase * self.checks + if end >= limit { self.checks } else { end };
        } else {
            self.refinement = (phase + 1) * self.checks;
        }
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        if self.refinement >= (phase + 1) * self.checks && self.begin_quality(mode) {
            return;
        }
        if self.refinement >= count * self.checks {
            self.finish_search()
        }
    }
    #[cfg(any(target_os = "android", feature = "host-highs"))]
    fn solver_job(&mut self) {
        if let Some(job) = &self.native_job {
            if let Some(outcome) = job.poll() {
                let cp = job.is_cp();
                if outcome.is_err() {
                    self.boost.misses[cp as usize] += 1;
                }
                self.native_job = None;
                use highs::Stop;
                // Relax the proximity objective after an unsuccessful warm start.
                // A time limit is inconclusive. Retry on a new hint with more time.
                let bounded = !cp
                    && self.highs_runs == 1
                    && self.cp_runs == 0
                    && self.schedule_plan.nearly_complete;
                let retry = matches!(outcome, Err(Stop::Limit | Stop::Error))
                    || (bounded && matches!(outcome, Err(Stop::Infeasible)))
                    // A bounded repair or alternate order uses the expanded
                    // matrix. The pooled CP-SAT pass can still fit in memory.
                    || (!cp && (bounded || self.highs_runs % 2 == 0)
                        && matches!(outcome, Err(Stop::Size)));
                if retry && self.time_left().as_millis() > 1250 {
                    let calls = self.highs_runs + self.cp_runs;
                    let remaining = self.time_left().as_millis() as u64;
                    let delay = if calls <= 2 {
                        350
                    } else if matches!(outcome, Err(Stop::Error)) {
                        4000
                    } else if self.manager.throttled {
                        5000
                    } else {
                        (remaining / 26).clamp(450, 6000)
                    };
                    self.retry_after = Some(
                        std::time::Instant::now()
                            + std::time::Duration::from_millis(delay.min(remaining / 3)),
                    );
                }
                // An infeasible neighbourhood is never a proof for the full week.
                if matches!(outcome, Err(Stop::Infeasible)) && !bounded && self.needs_more_search()
                {
                    self.manager.proof = true;
                    self.highs_skipped =
                        Some("تعارض مؤكد في النموذج الكامل. راجع قيود الحصص المتبقية.");
                    self.ended_by = "يتعذّر إكمال الجدول بالقيود الحالية";
                    self.finish_search();
                    return;
                }
                self.highs_skipped = match outcome {
                    Ok(mut answer) => {
                        answer.days = self
                            .pending
                            .as_ref()
                            .map(|p| &p.school)
                            .unwrap_or(self.a())
                            .days
                            .clone();
                        if cp {
                            self.cp_complete = true;
                        } else {
                            self.highs_complete = true;
                        }
                        self.accept_complete(answer, true);
                        None
                    }
                    Err(Stop::Limit) => Some("بلغت المحاولة حد الوقت أو البحث دون حسم"),
                    Err(Stop::Infeasible) if bounded => {
                        Some("تعذّر الحل بنقل ست حصص فقط، سأوسّع البحث")
                    }
                    Err(Stop::Infeasible) => Some("لا يوجد حل ضمن قيود النموذج الرياضي الحالي"),
                    Err(Stop::Size) => Some("تجاوز حجم المسألة حد المحرّك الرياضي"),
                    Err(Stop::Invalid) => Some("رُفضت بيانات غير متوافقة"),
                    Err(Stop::Error) => Some("تعذّر تشغيل المحرّك الرياضي"),
                };
            }
            return;
        }
        if self
            .retry_after
            .is_some_and(|at| std::time::Instant::now() >= at)
        {
            self.retry_after = None;
            self.feasibility_started = false;
            self.highs_skipped = None;
        }
        if self.highs_skipped.is_some() || self.feasibility_started || !self.needs_more_search() {
            return;
        }
        if self.schedule_plan.blocked {
            self.highs_skipped = Some("تخطّى البحث الكامل لوجود مانع في الفحص");
            return;
        }
        let pass = if self.comparing {
            self.round / 3
        } else {
            self.round
        };
        let has_draft = self
            .candidate
            .as_ref()
            .is_some_and(|x| !x.lessons.is_empty());
        let Some(ms) = self.schedule_plan.feasibility_ms(
            self.time_left().as_millis(),
            pass,
            self.deep,
            has_draft,
        ) else {
            return;
        };
        let source = self.pending.as_ref().map(|p| &p.school).unwrap_or(self.a());
        let mut warm = self.candidate.as_ref().unwrap_or(source).lessons.clone();
        let mut model = source.clone();
        let mut ms = ms;
        let round = self.highs_runs + self.cp_runs;
        // Alternate full-model passes until the live deadline. Rust keeps
        // exploring in parallel; at most one additional math worker is active.
        let cp = self.highs_runs > self.cp_runs;
        let reverse_retry = !cp && self.highs_runs == 1 && highs::pools_available(&model);
        if round > 0 {
            let mut seed = self.seed.wrapping_add((round * 733) as u32);
            // A different column order can avoid expensive symmetric branches.
            // Keep actual day ids (and every ban/lock) intact. The UI restores
            // school order when it receives the solution.
            if reverse_retry {
                model.days.reverse();
            } else {
                solver::shuffle(&mut model.days, &mut seed);
            }
            if !cp && self.highs_runs % 2 == 0 {
                warm.retain(|l| l.lock);
            }
            let left = self.time_left().as_millis();
            let reserve = if left > 8000 { left / 3 } else { 150 };
            let ceiling = if self.manager.throttled { 4000 } else { 20000 };
            ms = left
                .saturating_sub(reserve)
                .min(ceiling)
                .min(4000 + 4000 * self.highs_runs as u128) as i32;
        }
        if round > 0 && !warm.is_empty() {
            warm = self.boost.hint(&warm, round);
        }
        ms = self
            .boost
            .budget(ms, self.time_left().as_millis(), cp, self.manager.throttled);
        if self.boost.cores == 2 && !self.schedule_plan.nearly_complete && round == 0 {
            ms = ms.min(if model.classes.len() >= 24 { 950 } else { 380 });
        }
        self.native_job = if cp {
            highs::Job::cp_sat(model, warm, ms, self.cp_runs as i32)
        } else {
            highs::Job::launch(
                model,
                warm,
                ms,
                if self.highs_runs % 2 == 1 && !reverse_retry {
                    highs::Goal::Retry
                } else {
                    highs::Goal::Feasible {
                        max_changes: (self.highs_runs == 0 && self.schedule_plan.nearly_complete)
                            .then_some(strategy::NEARBY_MOVES),
                    }
                },
                if self.highs_runs > 0 {
                    30000
                } else {
                    (self.node_limit() / 10).clamp(1, 30000) as i32
                },
            )
        };
        if self.native_job.is_some() {
            self.feasibility_started = true;
            if cp {
                self.cp_runs += 1;
            } else {
                self.highs_runs += 1;
            }
        } else {
            self.highs_skipped = Some("تعذّر بدء جلسة البحث");
        }
    }
    fn accept_complete(&mut self, sol: School, native: bool) {
        let source = self.pending.as_ref().map(|p| &p.school).unwrap_or(self.a());
        if shortage(&sol) != 0
            || !conflicts(&sol, false).is_empty()
            || source
                .lessons
                .iter()
                .any(|l| l.lock && !sol.lessons.contains(l))
        {
            return;
        }
        for mode in 0..3 {
            if self.comparing || mode == self.strategy {
                let mut result = sol.clone();
                if mode == 2 {
                    result.lessons = compact_day(&sol);
                }
                self.manager.remember(mode, &result.lessons);
                self.consider(result, mode, native);
            }
        }
    }
    fn live_status(&self) -> String {
        let mut engine = if self.refinement > 0 {
            "تحسين التوقيت".to_owned()
        } else {
            portfolio::NAMES[self.manager.route].to_owned()
        };
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        if let Some(job) = &self.native_job {
            let name = if job.is_cp() { "CP-SAT" } else { "HiGHS" };
            engine = if self.quality_mode.is_some() {
                format!("{name} · تحسين التوقيت")
            } else {
                format!("{engine} + {name}")
            };
        }
        if self.manager.active() {
            engine.push_str(" + بحث موازٍ");
        }
        let spent =
            std::time::Duration::from_secs(self.seconds as u64).saturating_sub(self.time_left());
        let since = self
            .manager
            .improved_at
            .map_or("بانتظار أول تحسّن".into(), |at| {
                format!("آخر تحسّن قبل {} ث", spent.saturating_sub(at).as_secs())
            });
        format!("{engine} · {since}")
    }
    fn attempt_progress(&self) -> String {
        let (a, b, c) = (
            self.search_counts[0],
            self.search_counts[1],
            self.search_counts[2],
        );
        let mut parts = vec![format!(
            "نتائج جديدة {} · مكرّرة مستبعدة {}",
            self.manager.unique, self.manager.duplicates
        )];
        if self.manager.throttled && self.modal == "running" {
            parts.push("خفّضنا استهلاك الطاقة بسبب حرارة الجهاز أو وضع التوفير".into());
        }
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        if self.boost.extra > 0 {
            parts.push(format!("جلسات CP-SAT مساندة {}", self.boost.extra));
        }
        if self.manager.parallel > 0 {
            parts.push(format!("محاولات موازية مكتملة {}", self.manager.parallel));
        }
        if self.manager.widening > 0 {
            parts.push(format!("توسيع النطاق {}", self.manager.widening));
        }
        if self.manager.walks > 0 {
            parts.push(format!("تابو {}", self.manager.walks));
        }
        let tries: usize = self.endgames.iter().map(|e| e.passes).sum();
        if tries > 0 {
            parts.push(format!("إنقاذ الحصص المتبقية {tries}"));
        }
        if a > 0 {
            parts.push(format!("بناء {a}"))
        }
        if b > 0 {
            parts.push(format!("إصلاح {b}"))
        }
        if c > 0 {
            parts.push(format!("إعادة توزيع جزئي {c}"))
        }
        if self.search_counts[3] > 0 {
            parts.push(format!("تحسين {}", self.search_counts[3]));
        }
        if let Some(t) = self.schedule_plan.nearby.as_ref().filter(|t| t.nodes > 0) {
            parts.push(format!("إصلاح محدود {} عقدة", t.nodes));
        }
        if self.tree.nodes > 0 {
            parts.push(format!("فحص {} عقدة", self.tree.nodes))
        }
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        if self.native_job.is_some() {
            parts.push(if self.quality_mode.is_some() {
                "HiGHS · تحسين جودة الجدول".into()
            } else if self.native_job.as_ref().is_some_and(highs::Job::is_cp) {
                "CP-SAT · البحث عن توزيع كامل".into()
            } else {
                "HiGHS · البحث عن توزيع كامل".into()
            });
        }
        if self.cp_runs > 0 {
            parts.push(if self.cp_complete {
                "CP-SAT وجد حلاً كاملاً".into()
            } else {
                format!("جلسات CP-SAT {}", self.cp_runs)
            });
        }
        if self.highs_runs > 0 {
            parts.push(if self.highs_complete {
                "HiGHS وجد حلاً كاملاً".into()
            } else {
                format!("جلسات HiGHS {}", self.highs_runs)
            })
        }
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        if let Some(reason) = self.highs_skipped {
            parts.push(reason.to_string())
        }
        parts.join(" · ")
    }
    // The initial number of attempts is a checkpoint, not a time limit.
    // Keep the incumbent and vary the search until coverage or the deadline.
    fn node_limit(&self) -> usize {
        if self.deep {
            2_000_000
        } else {
            600_000
        }
    }
    fn needs_more_search(&self) -> bool {
        if self.page == "whatif" {
            return false;
        }
        if self.comparing {
            self.alternatives
                .iter()
                .any(|item| item.as_ref().is_none_or(|(school, _)| shortage(school) > 0))
        } else {
            self.candidate
                .as_ref()
                .is_none_or(|best| shortage(best) > 0)
        }
    }
    fn extend_if_incomplete(&mut self) {
        if self.round >= self.rounds && self.needs_more_search() {
            self.rounds = self.rounds.saturating_add(self.initial_rounds.max(12));
        }
    }
    fn step(&mut self) {
        if self.modal == "trial" || (self.modal == "result" && self.auto_trial) {
            let base = self
                .candidate
                .as_ref()
                .or_else(|| self.pending.as_ref().map(|p| &p.school))
                .unwrap_or(&self.db.school);
            let found = self.relief.step(base, self.trial_round);
            self.trial_round += 1;
            if found || self.trial_round >= self.relief.len() {
                if self.auto_trial {
                    self.auto_trial = false;
                } else {
                    self.modal = "advice".into()
                }
            }
            return;
        }
        if self.modal != "running" {
            return;
        }
        if self
            .deadline
            .is_some_and(|d| std::time::Instant::now() >= d)
        {
            self.ended_by = "انتهى الوقت المحدد";
            self.finish_search();
            return;
        }
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        if let Some(mode) = self.quality_mode {
            self.poll_quality(mode);
            return;
        }
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        if self.refinement == 0 && self.page != "whatif" {
            self.boost_tick();
            if self.boost.worker.is_none() || self.boost.cores >= 3 || self.native_job.is_some() {
                self.solver_job();
            }
            if self.modal != "running" {
                return;
            }
        }
        if let Some((other, mode)) = self.manager.poll() {
            if shortage(&other) == 0 {
                self.accept_complete(other, false);
            } else if self.manager.remember(mode, &other.lessons) {
                self.consider(other, mode, false);
            }
        }
        self.extend_if_incomplete();
        if self.round >= self.rounds {
            self.refine();
            return;
        }
        let mode = if self.comparing {
            self.round % 3
        } else {
            self.strategy
        };
        let pass = if self.comparing {
            self.round / 3
        } else {
            self.round
        };
        // Keep the decision trail alive across frames. Hitting a node budget
        // yields to input handling, without resetting the running clock.
        let has_draft = self
            .candidate
            .as_ref()
            .is_some_and(|x| !x.lessons.is_empty());
        let chain_first = strategy::Plan::chains_first(self.deep, has_draft, pass);
        let near = self.schedule_plan.near_active()
            && self.needs_more_search()
            && self.page != "whatif"
            && !chain_first;
        if self.tree.done && pass > 0 && pass % 120 == 0 && self.needs_more_search() {
            self.tree = Tree::default();
            self.tree.diversify(self.seed.wrapping_add(pass as u32));
        }
        if near {
            let source = self
                .pending
                .as_ref()
                .map(|s| &s.school)
                .unwrap_or(&self.db.school);
            let start = std::time::Instant::now();
            let nodes = self.node_limit();
            let answer = self
                .schedule_plan
                .nearby
                .as_mut()
                .unwrap()
                .advance_with_limit(source, 48, nodes);
            self.schedule_plan.nearby_elapsed += start.elapsed();
            if let Some(lessons) = answer {
                let mut out = source.clone();
                out.lessons = lessons;
                out.approved = false;
                self.accept_complete(out, false);
            }
        } else if !self.tree.done
            && self.needs_more_search()
            && self.page != "whatif"
            && !self.schedule_plan.blocked
            && !chain_first
            && pass >= 4
            && self.round % 4 == 0
        {
            let source = self
                .pending
                .as_ref()
                .map(|s| &s.school)
                .unwrap_or(&self.db.school);
            if let Some(lessons) = self.tree.advance_with_limit(source, 48, self.node_limit()) {
                let mut answer = source.clone();
                answer.lessons = lessons;
                answer.approved = false;
                self.accept_complete(answer, false);
            }
        }
        let source = self
            .pending
            .as_ref()
            .map(|s| &s.school)
            .unwrap_or(&self.db.school);
        let mut res = source.clone();
        res.approved = false;
        let seed = self
            .seed
            .wrapping_add((self.round as u32).wrapping_mul(719))
            .max(1);
        let current = if self.comparing {
            self.alternatives[mode].as_ref().map(|(a, _)| a)
        } else {
            self.candidate.as_ref()
        };
        let partial = current.filter(|a| shortage(a) > 0);
        if self.page == "distribute" {
            if let Some(solution) =
                partial.and_then(|board| self.endgames[mode].advance(board, pass, seed))
            {
                self.accept_complete(solution, false);
                self.round += 1;
                return;
            }
        }
        let repair = self.method == 2 && self.page == "distribute";
        let improve = self.method == 1 && self.page == "distribute";
        let route = if chain_first || near {
            1
        } else if repair {
            [1, 1, 2, 0][pass % 4]
        } else if self.deep {
            [1, 2, 0, 1][pass % 4]
        } else {
            [0, 1, 0, 2][pass % 4]
        };
        let adaptive = self.page == "distribute" && partial.is_some() && !near && !chain_first;
        let radius = self.manager.radius(mode, pass);
        let route = if adaptive {
            self.manager.choose(
                mode,
                pass,
                route,
                partial.is_some_and(|a| shortage(a) <= Endgame::threshold(a.want())),
            )
        } else if partial.is_none() {
            0
        } else {
            route
        };
        self.manager.route = route;
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        let adaptive = adaptive && (self.boost.cores >= 4 || self.boost.worker.is_none());
        if adaptive && pass >= 10 && self.time_left().as_millis() > 500 {
            if let Some(best) = partial.filter(|b| b.want() >= 60) {
                self.manager.request(best, seed, radius, mode);
            }
        }
        res.lessons = match partial {
            Some(best) if route == portfolio::LNS => {
                self.manager.widening += 1;
                portfolio::neighbourhood(best, seed, radius, mode)
            }
            Some(best) if route == portfolio::TABU => {
                self.manager.walk(best, seed, mode, self.search_weights)
            }
            Some(best) if route == 1 => {
                self.search_counts[1] += 1;
                let depth = if chain_first {
                    if pass == 0 {
                        3
                    } else {
                        8
                    }
                } else if self.deep && pass > 4 {
                    14
                } else {
                    5
                };
                let result = repair_chain(best, seed, mode, depth);
                if near
                    && source
                        .lessons
                        .iter()
                        .filter(|l| {
                            !result
                                .iter()
                                .any(|r| r.c == l.c && r.k == l.k && r.s == l.s)
                        })
                        .count()
                        > strategy::NEARBY_MOVES
                {
                    best.lessons.clone()
                } else {
                    result
                }
            }
            Some(best) if route == 2 => {
                self.search_counts[2] += 1;
                rebuild_area(best, seed)
            }
            _ if improve && partial.is_none() && pass % 2 == 0 && current.is_some() => {
                let mut adjusted = current.unwrap().clone();
                self.search_counts[3] += 1;
                let start = (pass / 2) * 60;
                improve_range(
                    &mut adjusted,
                    source,
                    mode,
                    self.search_weights,
                    start,
                    start + 60,
                );
                adjusted.lessons
            }
            _ => {
                self.search_counts[0] += 1;
                attempt(
                    source,
                    seed,
                    if repair && pass % 8 != 7 { 0 } else { mode },
                    self.rounds > 9,
                )
            }
        };
        if mode == 2 && shortage(&res) == 0 {
            res.lessons = compact_day(&res);
        }
        let novel = self.manager.remember(mode, &res.lessons);
        let prev = self.manager.improved_at;
        if self.comparing && shortage(&res) == 0 {
            // A valid complete week is also feasible for the other objectives.
            // Score each independently before continuing their own refinement.
            self.accept_complete(res, false);
        } else if novel {
            self.consider(res, mode, false);
        }
        if adaptive {
            self.manager
                .feedback(mode, pass, route, novel, self.manager.improved_at != prev);
        }
        self.round += 1;
        let ideal = !self.comparing && self.score == (0, 0);
        let recovered = self.round > self.initial_rounds && !self.needs_more_search();
        self.extend_if_incomplete();
        if self.round >= self.rounds || ideal || recovered {
            if ideal {
                self.finish_search()
            } else {
                self.rounds = self.round;
                self.refine()
            }
        }
    }
    fn act(&mut self, e: &Event) -> Res {
        if e.act == "tick" {
            self.step();
            return Ok(());
        }
        let f = &e.form;
        let parts = e.act.split(':').collect::<Vec<_>>();
        let par = |i: usize| parts.get(i).copied().unwrap_or("");
        let x = num(par(1));
        let y = num(par(2));
        let v = num(&e.v);
        let mut next = self.db.clone();
        let a = &mut next.school;
        let name = field(f, "name").to_string();
        let id = |max: usize| if par(1) == "new" { max } else { x };
        let msg = match par(0) {
            "init" => {
                self.today = e.day.min(6);
                self.day = self.today;
                self.date = e.date.clone();
                self.seed = e.seed.max(1);
                self.report = "library".into();
                self.zoom = 2;
                self.method = 1;
                self.priority = 2;
                self.mode = "class".into();
                self.go("home");
                if !e.v.is_empty() {
                    self.db = backup::load(&e.v)?
                }
                self.fix();
                return Ok(());
            }
            "nav" => {
                if par(1) == "reports" {
                    self.report = "library".into()
                }
                self.go(par(1));
                return Ok(());
            }
            "back" => {
                let dest = self.trail.pop().unwrap_or("home".into());
                let len = self.trail.len();
                self.go(&dest);
                self.trail.truncate(len);
                return Ok(());
            }
            "stage" => {
                let stage = par(1)
                    .parse::<usize>()
                    .ok()
                    .and_then(|id| stages::STAGES.get(id))
                    .ok_or("اختر المرحلة")?;
                self.db.selected_stage = Some(*stage);
                self.save = true;
                return Ok(());
            }
            "collapse" => {
                self.db.collapsed = !self.db.collapsed;
                self.save = true;
                return Ok(());
            }
            "unfold" => {
                self.expanded_subject = if self.expanded_subject == Some(x) {
                    None
                } else {
                    Some(x)
                };
                return Ok(());
            }
            "block" => {
                let rule = ban_scope(f, y);
                if y >= a.periods
                    || rule.1.is_some_and(|k| k >= a.classes.len())
                    || rule.2.is_some_and(|d| !a.days.contains(&d))
                {
                    return Err("تحقّق من الصف واليوم.".into());
                }
                let s = a.subjects.get_mut(x).ok_or("اختر المادة")?;
                if rule.1.is_some() || rule.2.is_some() {
                    if matches!(rule,(p,Some(c),Some(d)) if s.exceptions.contains(&(p,c,d))) {
                        s.reapply(rule);
                    } else if s.selected(rule) {
                        s.bans.retain(|&r| r != rule);
                    } else {
                        s.reapply(rule);
                        s.bans.push(rule)
                    }
                } else if s.blocked.contains(&y) {
                    s.blocked.retain(|p| *p != y)
                } else {
                    s.reapply(rule);
                    s.blocked.push(y)
                }
                s.prune_exceptions();
                "حُفظت الفترات الممنوعة"
            }
            "shortcut" => {
                let list = filter_ids(f, "pick", NAV.len());
                if !(1..=4).contains(&list.len()) {
                    return Err("اختر من بطاقة واحدة إلى أربع بطاقات".into());
                }
                self.db.shortcuts = list;
                self.modal.clear();
                self.save = true;
                return Ok(());
            }
            "compact" => {
                self.compact = !self.compact;
                self.db.compact = self.compact;
                self.save = true;
                return Ok(());
            }
            "zoom" => {
                self.zoom = (if x == 1 {
                    self.zoom + 1
                } else {
                    self.zoom.saturating_sub(1)
                })
                .min(6);
                return Ok(());
            }
            "teachweek" => {
                self.t = x;
                self.mode = "teacher".into();
                self.go("week");
                self.fix();
                return Ok(());
            }
            "teachoff" => {
                self.t = x;
                self.go("availability");
                self.fix();
                return Ok(());
            }
            "reload" => {
                self.notice = "تم تحديث البيانات".into();
                return Ok(());
            }
            "menu" => {
                self.menu = !self.menu;
                return Ok(());
            }
            "theme" | "scale" | "weight" | "motion" | "reset-size" | "stats" => {
                match par(0) {
                    "theme" => {
                        self.db.auto = x == 2;
                        self.db.dark = x == 1 || x == 2 && e.v == "1"
                    }
                    "scale" => self.db.scale = v.clamp(85, 140),
                    "weight" => self.db.font_weight = v.min(4),
                    "motion" => self.db.still = !self.db.still,
                    "stats" => self.db.no_stats = !self.db.no_stats,
                    _ => self.db.scale = default_scale(),
                }
                self.save = true;
                return Ok(());
            }
            "scope-c" => {
                self.scope_c = v;
                return Ok(());
            }
            "scope-s" => {
                self.scope_s = v;
                return Ok(());
            }
            "method" => {
                self.method = x.min(2);
                self.priority = if self.method == 2 { 0 } else { 2 };
                return Ok(());
            }
            "ready" => {
                self.modal = "ready".into();
                return Ok(());
            }
            "checkdist" => {
                self.priority = n(f, "mode").min(3);
                self.budget = n(f, "budget").min(2);
                self.modal = "preflight".into();
                return Ok(());
            }
            "highlight" => {
                self.highlight = if self.highlight == Some(x) || x >= self.a().subjects.len() {
                    None
                } else {
                    Some(x)
                };
                return Ok(());
            }
            "clear-pair" => {
                self.swap = None;
                self.modal.clear();
                return Ok(());
            }
            "toggle-swap" => {
                self.highlight = None;
                self.swap_mode = !self.swap_mode;
                self.swap = None;
                return Ok(());
            }
            "reset-limits" => {
                a.ensure_periods(if a.classes.iter().any(Class::sixth_grade) {
                    7
                } else {
                    6
                })?;
                for c in &mut a.classes {
                    c.explicit_limits = true;
                    c.limits = [6; 7];
                    if c.sixth_grade() {
                        c.limits[0] = 7;
                    }
                    c.flexible = [false; 7];
                }
                "استُعيدت الحصص اليومية. يمكنك التراجع عن التغيير."
            }
            "limits" => {
                let mut peak = a.periods;
                for (i, c) in a.classes.iter_mut().enumerate() {
                    for &d in &a.days {
                        let key = format!("l{i}_{d}");
                        let limit = field(f, &key)
                            .parse::<usize>()
                            .map_err(|_| "أكمل عدد حصص كل يوم")?;
                        c.limits[d] = limit;
                        c.flexible[d] = false;
                        peak = peak.max(limit);
                    }
                    c.explicit_limits = true;
                }
                a.ensure_periods(peak)?;
                "تم حفظ الحصص اليومية"
            }
            "close" => {
                self.deadline = None;
                self.paused_remaining = None;
                self.swap_mode &= matches!(self.page.as_str(), "week" | "reports");
                self.modal.clear();
                self.clear_candidates();
                self.swap = None;
                self.menu = false;
                return Ok(());
            }
            "open" => {
                // Deep search and the regular scheduler share the same hard
                // constraints. Don't offer a longer search for a proven deficit.
                if par(1) == "deep" && !preflight(self.a()).is_empty() {
                    self.menu = false;
                    self.modal = "preflight".into();
                    return Ok(());
                }
                if par(1) == "deep" && self.page == "distribute" {
                    self.priority = n(f, "mode").min(3);
                    self.budget = n(f, "budget").min(2);
                }
                if par(1) == "notifications" {
                    self.seen = true
                }
                self.modal = parts[1..].join(":");
                self.menu = false;
                if par(1) == "search" {
                    self.search.clear()
                }
                return Ok(());
            }
            "search" => {
                self.search = e.v.clone();
                return Ok(());
            }
            "find" => {
                if par(1) == "teacherweek" {
                    if y >= self.a().teachers.len() {
                        return Err("المعلّم غير متاح".into());
                    }
                    self.go("week");
                    self.mode = "teacher".into();
                    self.t = y;
                    self.fix();
                    return Ok(());
                }
                self.go(par(1));
                if par(1) == "teachers" || par(1) == "subjects" {
                    self.modal = format!(
                        "{}:{y}",
                        if par(1) == "teachers" {
                            "teacher"
                        } else {
                            "subject"
                        }
                    )
                } else if par(1) == "week" {
                    self.mode = "class".into();
                    self.c = y
                }
                self.fix();
                return Ok(());
            }
            "mode" => {
                self.mode = par(1).into();
                self.swap = None;
                return Ok(());
            }
            "c" => {
                self.c = v;
                self.swap = None;
                self.fix();
                return Ok(());
            }
            "t" => {
                self.t = v;
                self.swap = None;
                self.fix();
                return Ok(());
            }
            "day" => {
                self.day = if e.v.is_empty() { x } else { v };
                self.fix();
                self.plan.clear();
                return Ok(());
            }
            "abs" => {
                self.absent = v;
                self.fix();
                self.plan.clear();
                return Ok(());
            }
            "rep" => {
                let kind = if e.v.is_empty() { par(1) } else { &e.v };
                self.report = match kind {
                    "work" => "allocations",
                    _ => kind,
                }
                .into();
                self.go("reports");
                if matches!(self.report.as_str(), "teacher" | "class") {
                    self.mode = self.report.clone()
                }
                return Ok(());
            }
            "layout" => {
                self.db.report.model = 3 + v.clamp(1, 3);
                self.save = true;
                return Ok(());
            }
            "weeks" => {
                self.db.report.weeks = v.clamp(1, 4);
                self.save = true;
                return Ok(());
            }
            "export" => {
                self.file = serde_json::to_string_pretty(&self.db).unwrap();
                self.effect = "export".into();
                return Ok(());
            }
            "upload" => {
                self.effect = "upload".into();
                return Ok(());
            }
            "import" => {
                self.import_preview = None;
                if self.modal == "import" {
                    self.modal.clear();
                }
                let preview = backup::load(&e.v)?;
                self.clear_candidates();
                self.import_preview = Some(preview);
                self.modal = "import".into();
                return Ok(());
            }
            "applyimport" => {
                if self.modal != "import" {
                    return Err("اختر نسخة احتياطية وراجع بياناتها أولًا.".into());
                }
                let data = self.import_preview.take().ok_or("اختر الملف مرة أخرى")?;
                self.commit(data, "استُعيدت البيانات. يمكنك التراجع عن الاستيراد.");
                self.go("home");
                return Ok(());
            }
            "undo" | "redo" => {
                let (from, to) = if par(0) == "undo" {
                    (&mut self.history, &mut self.redo)
                } else {
                    (&mut self.redo, &mut self.history)
                };
                let state = from.pop().ok_or("لا توجد تغييرات أخرى")?;
                to.push(std::mem::replace(&mut self.db, state));
                self.fix();
                self.save = true;
                self.modal.clear();
                self.plan.clear();
                self.swap = None;
                self.notice = "تم تحديث البيانات".into();
                return Ok(());
            }
            "dark" => {
                self.db.auto = false;
                self.db.dark = !self.db.dark;
                self.save = true;
                return Ok(());
            }
            "resetlook" | "look" => {
                let index = usize::from(self.db.dark);
                let mut look = None;
                if par(0) == "look" {
                    let item = Look {
                        colors: std::array::from_fn(|i| field(f, &format!("col{i}")).to_string()),
                        radius: n(f, "radius"),
                        spacing: n(f, "spacing"),
                        shadow: n(f, "shadow"),
                    };
                    if !item.valid() {
                        return Err("تحقق من إعدادات الألوان والهوامش".into());
                    }
                    look = Some(item)
                }
                self.db.studio[index] = look;
                self.save = true;
                self.modal.clear();
                return Ok(());
            }
            "color" => {
                self.db.studio[usize::from(self.db.dark)] = None;
                self.db.hue = x.min(theme::PALETTE.len() - 1);
                if self.modal == "look" {
                    self.modal.clear()
                }
                self.save = true;
                return Ok(());
            }
            "large" => {
                self.db.large = !self.db.large;
                self.save = true;
                return Ok(());
            }
            "fresh" => {
                let mut store = Store::default();
                store.dark = self.db.dark;
                store.hue = self.db.hue;
                store.large = self.db.large;
                self.c = 0;
                self.t = 0;
                self.commit(store, "تم تجهيز المدرسة");
                self.go("setup");
                return Ok(());
            }
            "school" => {
                if name.is_empty() {
                    return Err("اكتب اسم المدرسة".into());
                }
                a.name = name;
                a.year = field(f, "year").into();
                a.director = field(f, "director").into();
                a.city = field(f, "city").into();
                a.start = integer_time(field(f, "start")).ok_or("متى تبدأ الحصة الأولى؟")?;
                a.length = n(f, "length");
                a.after = n(f, "after");
                a.pause = n(f, "pause");
                a.periods = n(f, "periods");
                if !(1..=12).contains(&a.periods) || a.length > 180 || a.pause > 120 {
                    return Err("تحقق من عدد الحصص وأوقات الدوام".into());
                }
                a.days = filter_ids(f, "d", 7);
                if a.days.is_empty() {
                    return Err("اختر يومًا دراسيًا على الأقل.".into());
                }
                if a.lessons
                    .iter()
                    .any(|l| l.lock && (!a.days.contains(&(l.k / 16)) || l.k % 16 >= a.periods))
                {
                    return Err("حرّر تثبيت الحصص الواقعة خارج الدوام الجديد أولًا.".into());
                }
                a.lessons
                    .retain(|l| a.days.contains(&(l.k / 16)) && l.k % 16 < a.periods);
                if (a.start, a.length, a.pause, a.after, a.periods)
                    != (
                        self.a().start,
                        self.a().length,
                        self.a().pause,
                        self.a().after,
                        self.a().periods,
                    )
                {
                    a.times.clear()
                }
                if a.periods == 0 || a.time(a.periods - 1).1 >= 1440 {
                    return Err("وقت نهاية الدوام يتجاوز منتصف الليل.".into());
                }
                "حُفظت بيانات المدرسة"
            }
            "times" => {
                let mut times = vec![];
                let mut prev = 0;
                for p in 0..a.periods {
                    let x =
                        integer_time(field(f, &format!("begin{p}"))).ok_or("اضبط وقت البداية")?;
                    let y = integer_time(field(f, &format!("end{p}"))).ok_or("اضبط وقت النهاية")?;
                    if x < prev || y <= x || y - x > 180 {
                        return Err(format!(
                            "تحقّق من وقت الحصة {} ومن عدم تداخل الفترات.",
                            NUM[p]
                        ));
                    }
                    times.push((x, y));
                    prev = y;
                }
                a.start = times[0].0;
                a.length = times[0].1 - a.start;
                a.pause = 0;
                a.after = 0;
                a.times = times;
                "حُفظ توقيت الحصص"
            }
            "edit-template" => {
                let index = par(1).parse::<usize>().map_err(|_| "اختر الصف مجددًا")?;
                if self.page != "classes"
                    || self.modal != e.act
                    || self.db.empty_template(index).is_none()
                {
                    return Err("اختر الصف مجددًا".into());
                }
                if reports::grade(&name).0.is_empty() || name.contains(['·', '/']) {
                    return Err("اكتب اسم الصف دون فواصل.".into());
                }
                let stage = self.db.stage();
                if self
                    .db
                    .grade_rows()
                    .iter()
                    .any(|row| row.template != Some(index) && stage.same_grade(row.title, &name))
                {
                    return Err("يوجد صف بهذا الاسم في المرحلة نفسها.".into());
                }
                next.set_template(stage, index, Some(name));
                self.commit(next, "حُفظ اسم الصف");
                return Ok(());
            }
            "remove-grade" => {
                if self.page != "classes" || self.modal != format!("confirm:{}", e.act) {
                    return Err("اختر الصف مجددًا قبل تأكيد الحذف.".into());
                }
                next.remove_grade(&e.act)?;
                if !next.school.verify() {
                    return Err("تعذّر حذف الصف. لم تتغيّر البيانات.".into());
                }
                if next.school != *self.a() {
                    next.school.approved = false;
                }
                self.commit(next, "حُذف الصف. يمكنك التراجع من إعداد الجدول.");
                return Ok(());
            }
            "gradeform" | "newsection" | "class" => {
                let grade_form = par(0) == "gradeform";
                let adding_section = par(0) == "newsection";
                let is_legacy = par(0) == "class";
                let i = if adding_section {
                    a.classes.len()
                } else {
                    id(a.classes.len())
                };
                let grade = reports::grade(&name).0;
                let mut stage = field(f, "stage").to_owned();
                if adding_section {
                    let original = a.classes.get(x).ok_or("اختر الصف")?;
                    stage = original.stage.clone();
                } else if grade_form && stage.is_empty() {
                    return Err("اختر المرحلة".into());
                }
                if !is_legacy && (grade.is_empty() || name.contains(['·', '/'])) {
                    return Err("اكتب اسم الصف دون فواصل.".into());
                }
                let section = |idx| -> Result<String, String> {
                    let name = field(f, &format!("division{idx}"));
                    if name.is_empty() || name.contains(['·', '/']) {
                        return Err("اكتب اسمًا صالحًا للشعبة.".into());
                    }
                    Ok(format!("{grade} / {name}"))
                };
                if grade_form {
                    let ids = a
                        .grade_groups()
                        .into_iter()
                        .find(|(_, ids)| ids.contains(&i))
                        .map(|(_, v)| v)
                        .unwrap_or_default();
                    if a.classes.iter().enumerate().any(|(idx, c)| {
                        !ids.contains(&idx)
                            && c.stage == stage
                            && stages::Stage::of(c).same_grade(reports::grade(&c.name).0, grade)
                    }) {
                        return Err("هذا الصف موجود. استخدم إضافة شعبة.".into());
                    }
                    if !ids.is_empty() {
                        let current_stage = self.db.stage();
                        let rows = self.db.grade_rows();
                        let binding = rows
                            .iter()
                            .find(|r| r.members.contains(&i))
                            .and_then(|r| r.template.map(|slot| (slot, r.title)));
                        if rows.iter().any(|row| {
                            !row.members.contains(&i) && current_stage.same_grade(row.title, grade)
                        }) {
                            return Err("يوجد صف بهذا الاسم في المرحلة نفسها.".into());
                        }
                        let mut names = std::collections::HashSet::new();
                        for (idx, &c) in ids.iter().enumerate() {
                            let next_name = section(idx)?;
                            if !names.insert(next_name.clone()) {
                                return Err("اختر أسماء مختلفة للشعب.".into());
                            }
                            a.classes[c].name = next_name;
                            a.classes[c].stage = stage.clone();
                        }
                        if a != self.a() {
                            a.approved = false;
                        }
                        if let Some((slot, current)) = binding {
                            let target = stages::Stage::of(&a.classes[i]);
                            if current_stage != target {
                                next.set_template(current_stage, slot, None);
                            } else if reports::grade(current).0 != grade {
                                next.set_template(current_stage, slot, Some(name));
                            }
                        }
                        self.commit(next, "حُفظ الصف وشعبه");
                        return Ok(());
                    }
                }
                if is_legacy {
                    stage = a
                        .classes
                        .get(i)
                        .or_else(|| {
                            a.classes
                                .iter()
                                .find(|c| reports::grade(&c.name).0 == grade)
                        })
                        .map(|c| c.stage.clone())
                        .unwrap_or_default();
                }
                let name = if is_legacy { name.clone() } else { section(0)? };
                if name.is_empty()
                    || a.classes.iter().enumerate().any(|(j, c)| {
                        c.stage == stage
                            && reports::grade(&c.name) == reports::grade(&name)
                            && j != i
                    })
                {
                    return Err("اكتب اسمًا فريدًا للصف والشعبة".into());
                }
                let size = a.subjects.len();
                let creating = i == a.classes.len();
                if creating {
                    let mut goals = vec![0; size];
                    if let Some(cl) = field(f, "copy")
                        .parse::<usize>()
                        .ok()
                        .and_then(|u| a.classes.get(u))
                    {
                        goals = cl.goals.clone()
                    }
                    // A new parallel section inherits a grade-level grant. Do
                    // not broaden partial section grants from older backups.
                    let grade = reports::grade(&name).0;
                    let siblings = a
                        .classes
                        .iter()
                        .enumerate()
                        .filter(|(_, cl)| reports::grade(&cl.name).0 == grade && cl.stage == stage)
                        .map(|(id, _)| id)
                        .collect::<Vec<_>>();
                    if !siblings.is_empty() {
                        for t in &mut a.teachers {
                            for (k, _, subject) in t.scoped.clone() {
                                if siblings
                                    .iter()
                                    .all(|&c| t.scoped.contains(&(k, Some(c), subject)))
                                    && !t.scoped.contains(&(k, Some(i), subject))
                                {
                                    t.scoped.push((k, Some(i), subject));
                                }
                            }
                            if t.restricted || !t.allowed.is_empty() {
                                for &s in &t.subjects {
                                    if !t.all_grades.contains(&s)
                                        && siblings.iter().all(|&c| t.qualified(c, s))
                                    {
                                        t.allowed.push((i, s));
                                    }
                                }
                            } else if !t.classes.is_empty()
                                && siblings.iter().all(|c| t.classes.contains(c))
                            {
                                t.classes.push(i);
                            }
                        }
                    }
                    a.classes.push(Class {
                        stage,
                        name: name.clone(),
                        limits: [6; 7],
                        explicit_limits: true,
                        flexible: [false; 7],
                        goals,
                        caps: vec![0; size],
                    })
                }
                a.classes[i].name = name;
                let cl = &mut a.classes[i];
                if is_legacy {
                    for &d in &a.days {
                        if f.contains_key(&format!("d{d}")) {
                            cl.limits[d] = n(f, &format!("d{d}"));
                        }
                        cl.flexible[d] = false;
                    }
                    cl.explicit_limits = true;
                }
                if creating
                    && stages::Stage::of(cl) == stages::Stage::Primary
                    && cl.sixth_grade()
                    && (!is_legacy || cl.limits[0] == 6 && !f.contains_key("touched_d0"))
                {
                    cl.limits[0] = 7;
                }
                let peak = a.days.iter().map(|&d| cl.limits[d]).max().unwrap_or(0);
                a.ensure_periods(peak)?;
                "حُفظت الشعبة"
            }
            "subject" => {
                let i = id(a.subjects.len());
                if name.is_empty()
                    || a.subjects
                        .iter()
                        .enumerate()
                        .any(|(j, b)| j != i && b.name == name)
                {
                    return Err("اسم المادة مطلوب ويجب ألا يتكرر.".into());
                }
                let mut s = Subject {
                    tint: theme::SUBJECTS
                        .get(n(f, "tint"))
                        .map(|v| v.1)
                        .filter(|&v| v != render::WHITE),
                    name,
                    cap: n(f, "cap"),
                    icon: n(f, "icon"),
                    morning: 1 + n(f, "morning").min(2),
                    code: field(f, "code").to_string(),
                    exceptions: a
                        .subjects
                        .get(i)
                        .map(|s| s.exceptions.clone())
                        .unwrap_or_default(),
                    bans: f.keys().filter_map(|k| parse_ban(k)).collect(),
                    blocked: filter_ids(f, "p", 12),
                };
                if let Some(prev) = a.subjects.get(i) {
                    let rules = s
                        .bans
                        .iter()
                        .copied()
                        .chain(s.blocked.iter().map(|&p| (p, None, None)))
                        .filter(|&rule| !prev.selected(rule))
                        .collect::<Vec<_>>();
                    for rule in rules {
                        s.reapply(rule);
                    }
                    s.prune_exceptions();
                }
                if i == a.subjects.len() {
                    a.subjects.push(s);
                    for cl in &mut a.classes {
                        cl.goals.push(0);
                        cl.caps.push(0)
                    }
                } else {
                    for (j, cl) in a.classes.iter_mut().enumerate() {
                        cl.caps[i] = n(f, &format!("limit{j}"))
                    }
                    a.subjects[i] = s
                }
                "حُفظت المادة وقيودها"
            }
            "teacher" => {
                let i = id(a.teachers.len());
                let mut t = a.teachers.get(i).cloned().unwrap_or(Teacher {
                    code: String::new(),
                    all_grades: vec![],
                    name: String::new(),
                    subjects: vec![],
                    classes: vec![],
                    restricted: false,
                    allowed: vec![],
                    scoped: vec![],
                    load: 0,
                    max: 0,
                    chain: 0,
                    off: vec![],
                });
                t.name = name;
                t.load = n(f, "load");
                t.max = n(f, "max");
                t.chain = n(f, "chain");
                t.code = field(f, "code").to_owned();
                t.subjects = filter_ids(f, "s", a.subjects.len());
                t.classes.clear();
                t.allowed.clear();
                t.all_grades.clear();
                t.restricted = true;
                for &s in &t.subjects {
                    if f.contains_key(&format!("all{s}")) {
                        t.all_grades.push(s);
                        continue;
                    }
                    let old = t.allowed.len();
                    for c in 0..a.classes.len() {
                        if f.contains_key(&format!("pair{c}_{s}")) {
                            t.allowed.push((c, s));
                        }
                    }
                    if t.allowed.len() == old {
                        return Err(format!(
                            "{} · اختر جميع الصفوف أو صفًا واحدًا على الأقل.",
                            a.subjects[s].name
                        ));
                    }
                }
                if t.name.is_empty() {
                    return Err("اسم المعلم مطلوب.".into());
                }
                if i == a.teachers.len() {
                    a.teachers.push(t)
                } else {
                    a.teachers[i] = t
                }
                "حُفظت بيانات المعلّم"
            }
            "delete" => {
                a.remove(par(1), y)?;
                "حُذف العنصر وحصصه المرتبطة"
            }
            "clearavailability" if self.modal == "confirm:clearavailability" => {
                for teacher in &mut a.teachers {
                    teacher.off.clear();
                    teacher.scoped.clear();
                }
                "أُزيلت جميع قيود الإتاحة"
            }
            "availability-set" if self.page == "availability" => {
                let block = par(1) == "block";
                let targets = filter_ids(f, "chosen", 112)
                    .into_iter()
                    .filter(|&k| {
                        let (blocked, inherited) = self.availability(k);
                        !inherited && blocked != block
                    })
                    .collect::<Vec<_>>();
                if targets.is_empty() {
                    return Ok(());
                }
                let classes = self.availability_scope();
                let subject = self.scope_s.checked_sub(1);
                let teacher = a.teachers.get_mut(self.t).ok_or("اختر المعلّم")?;
                for k in targets {
                    if classes == [None] && subject.is_none() {
                        teacher.off.retain(|&v| v != k);
                        if block {
                            teacher.off.push(k);
                        }
                    } else {
                        teacher.scoped.retain(|&(slot, cl, sub)| {
                            slot != k || !classes.contains(&cl) || sub != subject
                        });
                        if block {
                            teacher
                                .scoped
                                .extend(classes.iter().map(|&c| (k, c, subject)));
                        }
                    }
                }
                "حُفظت الإتاحة وأُعيد حساب قيود التكرار"
            }
            "matrix" => {
                for (c, cl) in a.classes.iter_mut().enumerate() {
                    for (s, g) in cl.goals.iter_mut().enumerate() {
                        *g = n(f, &format!("g{c}_{s}")).min(84)
                    }
                }
                "حُفظت الأنصبة الأسبوعية"
            }
            "cell" | "move" => {
                if self.swap_mode && self.swap.is_none() {
                    let l = a.at(x, y).ok_or("اختر حصة أولاً")?;
                    if l.lock {
                        return Err("حرّر تثبيت الحصة أولاً".into());
                    }
                    self.swap = Some((x, y));
                    return Ok(());
                }
                if let Some((c, k)) = self.swap {
                    if c != x {
                        return Err("اختر حصة أخرى في الشعبة نفسها".into());
                    }
                    if k == y {
                        self.swap = None;
                        return Ok(());
                    }
                    let first = a.at(c, k).ok_or("الحصة غير موجودة")?;
                    let add = checked_move(a, first, y)?;
                    if par(0) == "cell" {
                        self.modal = format!("confirmmove:{c}:{y}");
                        return Ok(());
                    }
                    a.lessons.retain(|l| l.c != c || (l.k != k && l.k != y));
                    a.lessons.extend(add);
                    "تم نقل الحصص"
                } else {
                    self.modal = format!("cell:{x}:{y}");
                    return Ok(());
                }
            }
            "suggest" => {
                let k = num(par(3));
                self.c = x;
                self.mode = "class".into();
                self.swap = Some((x, y));
                self.modal = format!("confirmmove:{x}:{k}");
                return Ok(());
            }
            "swap" => {
                self.c = x;
                self.mode = "class".into();
                if self.page != "week" {
                    self.go("week")
                }
                self.modal.clear();
                self.swap_mode = true;
                self.swap = Some((x, y));
                return Ok(());
            }
            "lock" => {
                if let Some(l) = a.lessons.iter_mut().find(|l| l.c == x && l.k == y) {
                    l.lock = !l.lock
                }
                "تم تحديث تثبيت الحصة"
            }
            "remove" => {
                check_change(a, &[(x, y)], &[])?;
                a.lessons.retain(|l| l.c != x || l.k != y);
                "تم إفراغ الحصة"
            }
            "place" => {
                let value = field(f, "pair");
                let (s, t) = value.split_once('-').ok_or("حدّد المادة والمعلّم")?;
                let l = Lesson {
                    c: x,
                    k: y,
                    s: num(s),
                    t: num(t),
                    lock: f.contains_key("lock"),
                };
                check_change(a, &[(x, y)], &[l])?;
                a.lessons.retain(|z| z.c != x || z.k != y);
                a.lessons.push(l);
                "تم حفظ الحصة"
            }
            "experiment" => {
                self.experiment = v.min(1);
                return Ok(());
            }
            "scenario" => {
                if n(f, "kind") == 0 {
                    let s = a.subjects.get_mut(n(f, "s")).ok_or("أضف مادة أولاً")?;
                    if !s.blocked.contains(&n(f, "p")) {
                        s.reapply((n(f, "p"), None, None));
                        s.blocked.push(n(f, "p"))
                    }
                } else if n(f, "kind") == 1 {
                    let t = n(f, "t");
                    let d = n(f, "d");
                    let z = a.teachers.get_mut(t).ok_or("أضف معلّمًا أولًا")?;
                    for p in 0..a.periods {
                        if !z.off.contains(&(d * 16 + p)) {
                            z.off.push(d * 16 + p)
                        }
                    }
                }
                self.pending = Some(next);
                self.modal = "preflight".into();
                return Ok(());
            }
            "missing" => {
                self.missing_open = !self.missing_open;
                return Ok(());
            }
            "accept-relief" if self.modal == "advice" && self.page == "distribute" => {
                let proposed = self.relief.answer.clone().ok_or("لا يوجد اقتراح صالح")?;
                if self.search_source.as_ref().is_some_and(|a| a != self.a()) {
                    return Err("تغيّرت البيانات، أعد الفحص".into());
                }
                self.search_source = Some(self.a().clone());
                self.relief.approved = true;
                self.auto_trial = false;
                self.comparing = false;
                self.candidate = Some(proposed);
                self.modal = "changes".into();
                return Ok(());
            }
            "trial" => {
                self.auto_trial = false;
                self.relief = relief::Trial::new(self.review_school());
                self.trial_round = 0;
                self.modal = if self.relief.len() == 0 {
                    "advice".into()
                } else {
                    "trial".into()
                };
                return Ok(());
            }
            "profile" => {
                if self.modal != "result" || !self.comparing {
                    return Ok(());
                }
                if let Some(Some((chosen, origin))) = self.alternatives.get(x) {
                    self.candidate = Some(chosen.clone());
                    self.native_won = *origin;
                    self.strategy = x;
                    self.modal = "changes".into();
                }
                return Ok(());
            }
            "start" => {
                let base = self.pending.as_ref().map(|p| &p.school).unwrap_or(self.a());
                // Recheck when starting, even if options were opened before an
                // edit. Keep all existing lessons and search settings intact.
                if !preflight(base).is_empty() {
                    self.modal = "preflight".into();
                    return Ok(());
                }
                self.search_source = Some(self.a().clone());
                // A new timetable is seeded only with locked lessons. Work on a temporary copy.
                if self.page == "distribute"
                    && self.method == 0
                    && self.pending.is_none()
                    && matches!(self.modal.as_str(), "preflight" | "deep")
                {
                    next.school.lessons.retain(|l| l.lock);
                    self.pending = Some(next);
                } else if self.page == "distribute"
                    && self.pending.is_none()
                    && next.school.outside_count() > 0
                {
                    // Reinsert displaced lessons as deficits. Preserve the
                    // original board until the user applies the reviewed fix.
                    next.school
                        .lessons
                        .retain(|l| l.lock || !self.a().outside_hours(l));
                    self.pending = Some(next);
                }
                self.search_weights = self.db.weights;
                if self.page == "whatif" && n(f, "kind") == 2 {
                    self.search_weights[0] = 3
                }
                self.comparing = n(f, "mode") == 3;
                self.strategy = if self.comparing {
                    0
                } else {
                    n(f, "mode").min(2)
                };
                self.alternatives = Default::default();
                if self.modal == "deep" {
                    let budget = n(f, "seconds");
                    self.seconds = if [30, 60, 180, 600].contains(&budget) {
                        budget
                    } else {
                        180
                    };
                    self.rounds = match self.seconds {
                        30 => 12,
                        60 => 24,
                        180 => 54,
                        _ => 150,
                    };
                    for (i, k) in ["spacing", "gaps", "balance"].iter().enumerate() {
                        self.search_weights[i] = n(f, k).clamp(1, 3)
                    }
                    self.db.weights = self.search_weights;
                    self.save = true;
                } else {
                    self.rounds = n(f, "depth").clamp(1, 90);
                    self.seconds = [30, 180, 600][self.budget];
                }
                if self.comparing {
                    self.rounds *= 3;
                    self.seconds *= 3;
                }
                self.round = 0;
                self.initial_rounds = self.rounds;
                self.paused_remaining = None;
                self.refinement = 0;
                self.checks = if self.modal == "deep"
                    && self.seconds >= if self.comparing { 540 } else { 180 }
                {
                    12000
                } else {
                    3000
                };
                self.score = (usize::MAX, u64::MAX);
                self.seed = self.seed.wrapping_add(9227);
                self.deadline = Some(
                    std::time::Instant::now() + std::time::Duration::from_secs(self.seconds as u64),
                );
                // Keep a valid solution as a floor. A fresh search must never lose a lesson
                // from an already feasible schedule just because its search budget ran out.
                self.candidate = None;
                let base = self
                    .pending
                    .as_ref()
                    .map(|p| &p.school)
                    .unwrap_or(&self.db.school);
                if !base.lessons.is_empty() && conflicts(base, false).is_empty() {
                    let mut best = base.clone();
                    best.approved = false;
                    if self.strategy != 0 {
                        let n = base.periods;
                        for (i, &d) in base.days.iter().enumerate() {
                            if n < 2 {
                                break;
                            }
                            let p = (self.seed as usize).wrapping_add(i) % n;
                            let other = (p + 1) % n;
                            let pair = [d * 16 + p, d * 16 + other];
                            if best.lessons.iter().any(|l| l.lock && pair.contains(&l.k)) {
                                continue;
                            }
                            let mut trial = best.clone();
                            for l in &mut trial.lessons {
                                if l.k == pair[0] {
                                    l.k = pair[1]
                                } else if l.k == pair[1] {
                                    l.k = pair[0]
                                }
                            }
                            if conflicts(&trial, false).is_empty()
                                && preference_score(
                                    &trial,
                                    base,
                                    self.strategy,
                                    self.search_weights,
                                ) <= preference_score(
                                    &best,
                                    base,
                                    self.strategy,
                                    self.search_weights,
                                )
                            {
                                best = trial
                            }
                        }
                    }
                    if self.strategy == 2 {
                        best.lessons = compact_day(&best);
                    }
                    self.score = preference_score(&best, base, self.strategy, self.search_weights);
                    if self.comparing {
                        for mode in 0..3 {
                            let mut x = best.clone();
                            if mode == 2 {
                                x.lessons = compact_day(&x)
                            }
                            self.alternatives[mode] = Some((x, false))
                        }
                    }
                    self.candidate = Some(best)
                }
                self.schedule_plan = strategy::Plan::prepare(base, self.seconds, true);
                if self.schedule_plan.complete && self.page != "whatif" {
                    self.rounds = 0;
                }
                self.native_won = false;
                self.deep = self.modal == "deep";
                self.highs_complete = false;
                #[cfg(any(target_os = "android", feature = "host-highs"))]
                {
                    self.highs_skipped = None;
                    self.feasibility_started = false;
                    self.native_job = None;
                    self.quality_mode = None;
                }
                self.highs_runs = 0;
                self.cp_runs = 0;
                self.cp_complete = false;
                self.tree = Tree::default();
                self.endgames = Default::default();
                self.manager = portfolio::Portfolio::default();
                if let Some(best) = &self.candidate {
                    for mode in 0..3 {
                        if self.comparing || mode == self.strategy {
                            self.manager.remember(mode, &best.lessons);
                            self.manager.last_initial(mode, shortage(best));
                        }
                    }
                    self.manager.unique = 0;
                }
                self.relief = Default::default();
                self.auto_trial = false;
                self.missing_open = false;
                #[cfg(any(target_os = "android", feature = "host-highs"))]
                {
                    self.retry_after = None;
                    self.boost = boost::Boost {
                        started: Some(std::time::Instant::now()),
                        cores: std::thread::available_parallelism().map_or(1, |v| v.get()),
                        ..Default::default()
                    };
                }
                self.search_counts = [0; 4];
                self.ended_by = "";
                self.modal = "running".into();
                return Ok(());
            }

            "pause" => {
                self.pause_search();
                return Ok(());
            }
            "resume" => {
                self.resume_search();
                return Ok(());
            }
            "stop" => {
                self.ended_by = "أوقفت البحث للمراجعة";
                if self.modal == "trial" {
                    self.modal = "advice".into();
                    return Ok(());
                }
                if self.candidate.is_some() || self.alternatives.iter().any(Option::is_some) {
                    self.finish_search()
                } else {
                    self.modal.clear();
                    self.pending = None
                }
                return Ok(());
            }
            "apply" => {
                if self.page == "whatif" {
                    return Err("هذه التجربة للمعاينة فقط".into());
                }
                if self.modal != "changes" {
                    return Err("راجع التغييرات قبل الحفظ.".into());
                }
                if self
                    .search_source
                    .as_ref()
                    .is_some_and(|source| source != self.a())
                {
                    return Err("تغيّرت بيانات المدرسة أثناء البحث. أعد التوزيع قبل الحفظ.".into());
                }
                let chosen = self.candidate.as_ref().ok_or("لا يوجد توزيع")?;
                if !chosen.verify()
                    || !conflicts(chosen, false).is_empty()
                    || chosen.outside_count() > 0
                {
                    return Err("التوزيع يحتاج إلى مراجعة".into());
                }
                if self.a().lessons.iter().any(|l| {
                    l.lock
                        && !chosen.lessons.contains(l)
                        && !(self.relief.approved
                            && self.relief.released.contains(l)
                            && self.relief.answer.as_ref() == Some(chosen))
                }) {
                    return Err("تغيّرت الحصص المثبّتة. أعد فحص التوزيع.".into());
                }
                if chosen.lessons.is_empty() {
                    return Err("لا توجد حصص موزّعة لحفظها.".into());
                }
                let partial = shortage(chosen) > 0;
                let archive = !self.a().lessons.is_empty() && self.a() != chosen;
                if partial {
                    // As in saveAsNewVersion(activate: false), only the archive
                    // changes. In particular, never unapprove the active week.
                    let mut draft = self.candidate.take().ok_or("لا يوجد توزيع")?;
                    draft.approved = false;
                    next.versions.insert(
                        0,
                        Version {
                            title: "توزيع جزئي غير مكتمل".into(),
                            date: self.date.clone(),
                            school: draft,
                        }
                        .into(),
                    );
                    self.commit(
                        next,
                        "حُفظت المسوّدة الناقصة في الأرشيف وبقي الجدول الحالي نشطًا.",
                    );
                    self.go("archive");
                    return Ok(());
                }
                let mut data = self.pending.take().unwrap_or(next);
                data.school = self.candidate.take().ok_or("لا يوجد توزيع")?;
                data.school.approved = false;
                if archive && !self.a().approved {
                    data.versions.insert(
                        0,
                        Version {
                            title: "قبل إعادة التوزيع".into(),
                            date: self.date.clone(),
                            school: self.a().clone(),
                        }
                        .into(),
                    );
                }
                self.commit(
                    data,
                    "طُبّق التوزيع على الجدول الأسبوعي والتقارير. يمكنك اعتماده من الأرشيف.",
                );
                self.mode = "class".into();
                self.c = self.a().lessons.iter().map(|l| l.c).min().unwrap_or(0);
                self.go("week");
                return Ok(());
            }
            "clear" => {
                a.lessons.retain(|l| l.lock);
                "حُذفت الحصص غير المثبّتة"
            }
            "plan" => {
                let mut arr = vec![];
                let mut alt = a.clone();
                let removed: Vec<_> = alt
                    .lessons
                    .iter()
                    .filter(|l| {
                        l.k / 16 == self.day
                            && l.t == self.absent
                            && !l.lock
                            && (field(f, "absence") != "some"
                                || f.contains_key(&format!("a{}", l.k % 16)))
                    })
                    .copied()
                    .collect();
                alt.lessons.retain(|l| !removed.contains(l));
                for l in removed {
                    let mut opts = a.qualifies(l.c, l.s);
                    opts.sort_by_key(|&t| alt.lessons.iter().filter(|r| r.t == t).count());
                    for t in opts {
                        if t == self.absent {
                            continue;
                        }
                        let z = Lesson { t, ..l };
                        if check_change(&alt, &[], &[z]).is_ok() {
                            arr.push(z);
                            alt.lessons.push(z);
                            break;
                        }
                    }
                }
                self.plan = arr;
                self.modal = "plan".into();
                return Ok(());
            }
            "applyplan" => {
                if self.plan.is_empty() {
                    return Err("لا يوجد بديل متاح.".into());
                }
                for l in &self.plan {
                    a.lessons.retain(|z| z.c != l.c || z.k != l.k);
                    a.lessons.push(*l)
                }
                "طُبّقت البدائل على الجدول. يمكنك التراجع عنها."
            }
            "snapshot" | "approve" => {
                let approve = par(0) == "approve";
                if approve && (a.want() == 0 || shortage(a) > 0 || !conflicts(a, false).is_empty())
                {
                    return Err("أكمل الحصص وعالج التعارضات قبل الاعتماد.".into());
                }
                if approve {
                    a.approved = true
                }
                next.versions.insert(
                    0,
                    Version {
                        title: if name.is_empty() {
                            if approve {
                                "الجدول المعتمد".into()
                            } else {
                                "نسخة محفوظة".into()
                            }
                        } else {
                            name
                        },
                        date: self.date.clone(),
                        school: a.clone(),
                    }
                    .into(),
                );
                self.commit(
                    next,
                    if approve {
                        "اعتُمد الجدول"
                    } else {
                        "حُفظت نسخة مستقلة"
                    },
                );
                return Ok(());
            }
            "restore" | "duplicate" => {
                let old = next.versions.get(x).ok_or("هذه النسخة غير متاحة")?.clone();
                if !next.versions.iter().any(|v| v.school == next.school) {
                    next.versions.insert(
                        0,
                        Version {
                            title: "قبل استعادة النسخة".into(),
                            school: next.school.clone(),
                            date: self.date.clone(),
                        }
                        .into(),
                    );
                }
                next.school = old.school.clone();
                next.school.approved = false;
                self.commit(next, "أُنشئت نسخة عمل وبقي الأصل محفوظًا في الأرشيف");
                self.go("week");
                return Ok(());
            }
            "remove-version" => {
                let index = par(1).parse::<usize>().map_err(|_| "رقم النسخة غير صالح")?;
                if self.modal != format!("confirm:remove-version:{index}")
                    || index >= next.versions.len()
                {
                    return Err("اختر النسخة مرة أخرى قبل تأكيد الحذف".into());
                }
                next.versions.remove(index);
                self.commit(next, "حُذفت النسخة من الأرشيف");
                return Ok(());
            }
            _ => return Ok(()),
        };
        if !a.verify() {
            return Err("تحقق من الأعداد والحقول، ثم حاول مجددًا.".into());
        }
        if *a != *self.a() {
            a.approved = false
        }
        self.commit(next, msg);
        Ok(())
    }
}
pub const NAV: [(&str, &str, &str); 19] = [
    ("home", "الرئيسية", "house"),
    ("setup", "إعداد الجدول", "graduation-cap"),
    ("week", "الجدول الدراسي", "calendar-days"),
    ("teachers", "المعلمون", "users-round"),
    ("classes", "الصفوف والشعب", "graduation-cap"),
    ("subjects", "المواد والقيود", "book-open"),
    ("reports", "التقارير", "chart-column"),
    ("availability", "إتاحة المعلمين", "calendar-clock"),
    ("matrix", "الحصص المطلوبة", "table-2"),
    ("issues", "فحص التعارضات", "shield-check"),
    ("absence", "الغياب والبدلاء", "user-round-x"),
    ("whatif", "مختبر ماذا لو؟", "flask-conical"),
    ("archive", "النسخ والاعتماد", "folder-clock"),
    ("backup", "النسخ الاحتياطية", "database-backup"),
    ("settings", "الإعدادات", "settings"),
    ("school", "إعدادات المدرسة", "school"),
    ("distribute", "توزيع الجدول", "wand-sparkles"),
    ("more", "المزيد", "layout-grid"),
    ("limits", "الحصص المخصصة لكل صف", "calendar-range"),
];
pub fn nav(id: &str) -> (&'static str, &'static str, &'static str) {
    NAV.iter().copied().find(|x| x.0 == id).unwrap_or(NAV[0])
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    #[test]
    fn first_run_clean_on_every_page_and_update_preserves_existing_users() {
        let mut ui = Native::new("");
        assert!(!ui.app.db.sample);
        assert_eq!(ui.app.a(), &School::empty());
        assert!(ui.app.db.versions.is_empty());
        assert_eq!(ui.app.db.report.model, 1);
        let mut fonts = render::Fonts::default();
        for (page, _, _) in NAV {
            ui.dispatch(&format!("nav:{page}"));
            ui.render(&mut fonts, 360., 780., 0.55);
            assert!(ui.app.a().classes.is_empty() && ui.app.a().subjects.is_empty());
            assert!(ui.app.a().teachers.is_empty() && ui.app.a().lessons.is_empty());
            assert!(!ui.hits.iter().any(|(_, cmd)| cmd.contains(":sample")));
        }
        let mut existing = Native::with_test_school();
        existing.app.db.school.name = "مؤسسة الاختبار".into();
        existing.dispatch("snapshot");
        let reopened = Native::new(&existing.snapshot());
        assert_eq!(reopened.app.a(), existing.app.a());
        assert_eq!(reopened.app.db.versions.len(), 1);
    }
    #[test]
    fn deleting_a_confirmed_archive_entry_does_not_open_a_dropdown_or_touch_the_active_week() {
        let mut ui = Native::with_test_school();
        for title in ["أول", "ثان"] {
            ui.app.db.versions.push(
                Version {
                    title: title.into(),
                    date: String::new(),
                    school: ui.app.a().clone(),
                }
                .into(),
            );
        }
        let active = ui.app.a().clone();
        let mut fonts = render::Fonts::default();
        ui.dispatch("nav:archive");
        press(&mut ui, &mut fonts, "open:confirm:remove-version:1");
        ui.dispatch("back");
        assert_eq!(ui.app.db.versions.len(), 2);
        ui.dispatch("remove-version:1");
        assert_eq!(ui.app.db.versions.len(), 2);
        press(&mut ui, &mut fonts, "open:confirm:remove-version:1");
        press(&mut ui, &mut fonts, "remove-version:1");
        assert!(ui.dropdown.is_empty() && ui.app.modal.is_empty());
        assert_eq!(ui.app.a(), &active);
        assert_eq!(ui.app.db.versions.len(), 1);
        assert_eq!(Native::new(&ui.snapshot()).app.db.versions[0].title, "أول");
        ui.dispatch("undo");
        assert_eq!(ui.app.db.versions.len(), 2);
        ui.dispatch("redo");
        assert_eq!(ui.app.db.versions.len(), 1);
    }
    #[test]
    fn user_daily_limits_grow_the_clock_and_survive_reopening() {
        let mut ui = Native::new("");
        for name in ["الأول", "السادس"] {
            ui.dispatch("open:gradeform:new");
            ui.form.insert("name".into(), name.into());
            ui.dispatch("submit");
            assert_eq!(ui.app.modal, "", "{}", ui.toast);
        }
        assert_eq!(ui.app.a().capacity(), 61);
        assert_eq!(ui.app.a().period_limit(1, 0), 7);
        assert_eq!(ui.app.a().period_limit(1, 1), 6);
        ui.dispatch("nav:limits");
        let mut fonts = render::Fonts::default();
        for _ in 0..2 {
            press(&mut ui, &mut fonts, "counter:l0_0:1:12");
        }
        press(&mut ui, &mut fonts, "limits");
        let mut ui = Native::new(&ui.snapshot());
        assert_eq!(ui.app.a().periods, 8);
        assert_eq!(ui.app.a().period_limit(0, 0), 8);
        assert_eq!(ui.app.a().period_limit(0, 1), 6);
        assert_eq!(ui.app.a().capacity(), 63);
        ui.dispatch("nav:classes");
        ui.dispatch("open:class:0");
        press(&mut ui, &mut fonts, "counter:d1:1:12");
        press(&mut ui, &mut fonts, "submit");
        assert_eq!(ui.app.a().period_limit(0, 1), 7);
        assert_eq!(ui.app.a().period_limit(1, 1), 6);
        assert_eq!(ui.app.a().capacity(), 64);
    }

    #[test]
    fn touch_dashboard_routes_palette_and_pencil() {
        let mut ui = Native::with_test_school();
        let mut f = render::Fonts::default();
        for id in 0..ui.app.a().classes.len() {
            ui.dispatch("nav:home");
            ui.dispatch("weekday:0");
            ui.render(&mut f, 500., 950., 0.5);
            let r = ui
                .hits
                .iter()
                .find(|(_, key)| key == &format!("find:week:{id}"))
                .unwrap()
                .0;
            ui.tap(r.0 + r.2 / 2., r.1 + 51.);
            assert_eq!(ui.app.page, "week");
            assert_eq!(ui.app.c, id);
            assert_eq!(ui.app.mode, "class");
            assert!(ui.app.modal.is_empty());
        }
        ui.dispatch("nav:home");
        press(&mut ui, &mut f, "flip:homequality");
        press(&mut ui, &mut f, "weekday:2");
        assert_eq!(ui.home_date.day(), 2);
        assert_eq!(ui.y, 0.);
        ui.dispatch("nav:settings");
        ui.dispatch("open:look");
        press(&mut ui, &mut f, "swatch:0");
        assert!(ui.hits.iter().all(|(_, k)| !k.starts_with("edit:col")));
        press(&mut ui, &mut f, "paint:0:15");
        press(&mut ui, &mut f, "submit");
        assert_eq!(
            Native::new(&ui.snapshot()).app.db.studio[0]
                .as_ref()
                .unwrap()
                .colors[0],
            "#2453ac"
        );
        ui.dispatch("nav:teachers");
        ui.render(&mut f, 390., 844., 0.5);
        let r = ui
            .hits
            .iter()
            .find(|(_, key)| key == "open:teacher:1")
            .unwrap()
            .0;
        ui.tap(46., r.1 + 34.);
        assert_eq!(ui.app.modal, "teacher:1");
        let teacher = ui.app.a().teachers[1].clone();
        assert_eq!(field(&ui.form, "name"), teacher.name);
        for (key, v) in [
            ("load", teacher.load),
            ("max", teacher.max),
            ("chain", teacher.chain),
        ] {
            assert_eq!(n(&ui.form, key), v);
        }
        for &s in &teacher.subjects {
            assert!(ui.form.contains_key(&format!("expand{s}")));
            for c in 0..ui.app.a().classes.len() {
                assert_eq!(
                    teacher.qualified(c, s),
                    ui.form.contains_key(&format!("all{s}"))
                        || ui.form.contains_key(&format!("pair{c}_{s}"))
                );
            }
        }
        press(&mut ui, &mut f, "submit");
        assert!(ui.app.modal.is_empty(), "{}", ui.toast);
        assert_eq!(ui.app.a().teachers[1].name, teacher.name);
    }

    #[test]
    fn touch_swap_loop_all_models_and_week() {
        let mut fonts = render::Fonts::default();
        let tap = |ui: &mut Native, f: &mut render::Fonts, key: &str| {
            ui.render(f, 1300., 2000., 0.35);
            let &(r, _) = ui
                .hits
                .iter()
                .find(|(r, k)| k == key && r.0 >= 0. && r.1 >= 60. && r.1 + r.3 < 1900.)
                .unwrap_or_else(|| {
                    panic!(
                        "missing {key} on {} model {} {}",
                        ui.app.page, ui.app.db.report.model, ui.app.modal
                    )
                });
            ui.tap(r.0 + r.2 * 0.5, r.1 + r.3 * 0.5);
        };
        for model in 0..=6 {
            let mut ui = Native::with_test_school();
            let before = ui.app.a().clone();
            let (first, second) = before
                .lessons
                .iter()
                .filter(|l| l.c == 0 && l.k < 16)
                .find_map(|l| {
                    before
                        .lessons
                        .iter()
                        .find(|m| {
                            m.c == 0
                                && m.s != l.s
                                && m.k < 32
                                && check_change(
                                    &before,
                                    &[(0, l.k), (0, m.k)],
                                    &[Lesson { k: m.k, ..*l }, Lesson { k: l.k, ..**m }],
                                )
                                .is_ok()
                        })
                        .map(|m| (*l, *m))
                })
                .unwrap();
            let a = format!("cell:0:{}", first.k);
            let b = format!("cell:0:{}", second.k);
            if model == 0 {
                ui.dispatch("nav:week");
                tap(&mut ui, &mut fonts, "toggle-swap");
            } else {
                ui.dispatch("openfull");
                tap(&mut ui, &mut fonts, &format!("option:model:{model}"));
                assert_eq!(ui.report()[0].model, model);
            }
            tap(&mut ui, &mut fonts, &a);
            assert_eq!(ui.app.swap, Some((0, first.k)));
            assert!(ui.targets.contains(&second.k));
            let original = ui.targets.clone();
            assert!(!original.iter().any(|&k| before
                .at(0, k)
                .is_some_and(|other| other.lock || other.s == first.s)));
            ui.dispatch("cell:1:1");
            assert_eq!(ui.app.modal, "blocked");
            tap(&mut ui, &mut fonts, "retry");
            assert_eq!(ui.targets, original);
            tap(&mut ui, &mut fonts, "clear-pair");
            assert!(ui.app.swap_mode && ui.app.swap.is_none());
            tap(&mut ui, &mut fonts, &a);
            tap(&mut ui, &mut fonts, &b);
            if model == 0 {
                assert!(ui.app.modal.starts_with("confirmmove:"));
                tap(&mut ui, &mut fonts, "clear-pair");
                assert_eq!(ui.app.a(), &before);
                assert!(ui.app.swap_mode);
                tap(&mut ui, &mut fonts, &a);
                tap(&mut ui, &mut fonts, &b);
                tap(&mut ui, &mut fonts, &format!("move:0:{}", second.k));
            }
            assert_eq!(ui.app.a().at(0, first.k).unwrap().s, second.s, "{model}");
            assert!(ui.app.swap_mode && ui.app.swap.is_none());
            assert!(conflicts(ui.app.a(), false).is_empty());
            assert_eq!(Native::new(&ui.snapshot()).app.a(), ui.app.a());
            tap(&mut ui, &mut fonts, &a);
            assert_eq!(ui.app.swap, Some((0, first.k)));
            tap(&mut ui, &mut fonts, &a);
            assert!(ui.app.swap.is_none() && ui.app.swap_mode);
            ui.dispatch("undo");
            assert_eq!(ui.app.a(), &before);
        }
    }
    #[test]
    fn teacher_delete_label_requires_confirmation_and_supports_cancel() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        ui.dispatch("nav:teachers");
        let school = ui.app.a().clone();
        assert!(school.teachers.len() >= 2);
        for dark in [false, true] {
            ui.app.db.dark = dark;
            ui.dispatch("nav:teachers");
            press(&mut ui, &mut fonts, "open:confirm:delete:teacher:1");
            assert_eq!(ui.app.modal, "confirm:delete:teacher:1");
            assert_eq!(ui.app.a(), &school);
            ui.dispatch("back");
            assert_eq!(ui.app.a(), &school);
        }
        press(&mut ui, &mut fonts, "open:confirm:delete:teacher:1");
        press(&mut ui, &mut fonts, "delete:teacher:1");
        // Teacher 1 has the pinned lesson. Even confirmation cannot remove it.
        assert_eq!(ui.app.a(), &school);
        ui.dispatch("back");
        ui.dispatch("nav:teachers");
        press(&mut ui, &mut fonts, "open:confirm:delete:teacher:0");
        press(&mut ui, &mut fonts, "delete:teacher:0");
        assert_eq!(ui.app.a().teachers.len() + 1, school.teachers.len());
        assert_eq!(ui.app.a().teachers[0].name, school.teachers[1].name);
        ui.dispatch("undo");
        assert_eq!(ui.app.a(), &school);
    }

    fn press(ui: &mut Native, fonts: &mut render::Fonts, action: &str) {
        // Drive the actual hit targets, including controls below the fold.
        ui.drag(0., 10000.);
        for _ in 0..8 {
            ui.render(fonts, 390., 882., 0.5);
            if let Some((r, _)) = ui
                .hits
                .iter()
                .find(|(r, k)| k == action && (r.1 >= 64. || action == "back") && r.1 + r.3 < 808.)
            {
                let (x, y) = (r.0 + r.2 / 2., r.1 + r.3 / 2.);
                ui.tap(x, y);
                return;
            }
            ui.drag(0., -390.);
        }
        panic!(
            "Missing touch target {action} on {} {}",
            ui.app.page, ui.app.modal
        )
    }

    #[test]
    fn grade_buttons_work_before_first_section_persist_and_undo() {
        let mut ui = Native::new("");
        let mut fonts = render::Fonts::default();
        ui.dispatch("nav:setup");
        press(&mut ui, &mut fonts, "stage:1");
        press(&mut ui, &mut fonts, "nav:classes");
        press(&mut ui, &mut fonts, "open:edit-template:0");
        press(&mut ui, &mut fonts, "edit:name");
        ui.finish_edit(Some("الثاني متوسط"));
        press(&mut ui, &mut fonts, "submit");
        assert_eq!(ui.app.modal, "edit-template:0");
        ui.dispatch("set:name:الأول المسائي");
        press(&mut ui, &mut fonts, "submit");
        assert!(ui.app.a().classes.is_empty());
        let mut ui = Native::new(&ui.snapshot());
        assert_eq!(ui.app.db.empty_template(0), Some("الأول المسائي"));
        ui.dispatch("nav:classes");
        let before = ui.snapshot();
        let cmd = "remove-grade:template:1";
        ui.dispatch(cmd);
        assert_eq!(ui.snapshot(), before);
        press(&mut ui, &mut fonts, "open:confirm:remove-grade:template:1");
        press(&mut ui, &mut fonts, "close");
        assert_eq!(ui.snapshot(), before);
        press(&mut ui, &mut fonts, "open:confirm:remove-grade:template:1");
        press(&mut ui, &mut fonts, cmd);
        assert_eq!(ui.app.db.grade_rows().len(), 2);
        assert!(ui.app.db.empty_template(1).is_none());
        ui.dispatch("undo");
        assert_eq!(ui.snapshot(), before);
        ui.dispatch("redo");
        let mut ui = Native::new(&ui.snapshot());
        ui.dispatch("nav:classes");
        press(&mut ui, &mut fonts, "template:0");
        assert_eq!(field(&ui.form, "name"), "الأول المسائي");
        press(&mut ui, &mut fonts, "submit");
        assert_eq!(ui.app.db.grade_rows()[0].members, [0]);
        assert_eq!(ui.app.db.grade_rows().len(), 2);
        ui.dispatch("nav:setup");
        press(&mut ui, &mut fonts, "stage:0");
        assert_eq!(ui.app.db.grade_rows().len(), 6);
        assert_eq!(ui.app.db.empty_template(0), Some("الأول الابتدائي"));
    }

    #[test]
    fn all_four_stages_offer_section_edit_and_delete_without_expanding() {
        let mut fonts = render::Fonts::default();
        for stage in 0..4 {
            let mut ui = Native::new("");
            ui.dispatch("nav:setup");
            press(&mut ui, &mut fonts, &format!("stage:{stage}"));
            press(&mut ui, &mut fonts, "nav:classes");
            if stage < 2 {
                press(&mut ui, &mut fonts, "template:0");
            } else {
                press(&mut ui, &mut fonts, "open:gradeform:new");
                ui.dispatch("set:name:الرابع العلمي");
            }
            press(&mut ui, &mut fonts, "submit");
            let rows = ui.app.db.grade_rows().len();
            press(&mut ui, &mut fonts, "open:newsection:0");
            assert_eq!(field(&ui.form, "division0"), "ب");
            press(&mut ui, &mut fonts, "submit");
            press(&mut ui, &mut fonts, "open:gradeform:0");
            ui.dispatch("set:name:الصف التجريبي");
            press(&mut ui, &mut fonts, "submit");
            assert_eq!(ui.app.db.grade_rows().len(), rows);
            assert_eq!(ui.app.db.grade_rows()[0].members, [0, 1]);
            assert_eq!(ui.app.a().classes[1].name, "التجريبي / ب");
            let before = ui.snapshot();
            press(&mut ui, &mut fonts, "open:confirm:remove-grade:class:0");
            press(&mut ui, &mut fonts, "remove-grade:class:0");
            assert_eq!(ui.app.db.grade_rows().len(), rows - 1);
            assert!(ui.app.a().classes.is_empty());
            let restored = backup::load(&ui.snapshot()).unwrap();
            assert_eq!(restored.grade_rows().len(), rows - 1);
            ui.dispatch("undo");
            assert_eq!(ui.snapshot(), before);
        }
    }

    #[test]
    fn grade_delete_is_atomic_reindexes_scopes_and_preserves_other_stages() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        let a = &mut ui.app.db.school;
        a.classes[3].name = "الأول / ب".into();
        a.classes[4].name = "الأول / أ".into();
        a.classes[4].stage = "الثانوية".into();
        a.teachers[0].scoped = vec![
            (16, Some(0), None),
            (32, Some(3), None),
            (48, Some(4), None),
        ];
        a.subjects[0].bans = vec![(1, Some(0), None), (1, Some(3), None), (1, Some(4), None)];
        a.subjects[0].exceptions = vec![(1, 4, 1)];
        a.lessons.iter_mut().for_each(|l| l.lock = l.c == 3);
        assert!(a.lessons.iter().any(|l| l.lock));
        ui.dispatch("nav:classes");
        let before = ui.snapshot();
        press(&mut ui, &mut fonts, "open:confirm:remove-grade:class:0");
        ui.render(&mut fonts, 390., 882., 0.5);
        assert!(!ui.hits.iter().any(|(_, k)| k == "remove-grade:class:0"));
        ui.dispatch("remove-grade:class:0");
        assert_eq!(ui.snapshot(), before);
        ui.dispatch("close");
        let a = &mut ui.app.db.school;
        a.lessons.iter_mut().for_each(|l| l.lock = false);
        a.approved = true;
        let original = a.clone();
        let before = ui.snapshot();
        press(&mut ui, &mut fonts, "open:confirm:remove-grade:class:0");
        press(&mut ui, &mut fonts, "remove-grade:class:0");
        let a = ui.app.a();
        assert_eq!(a.classes.len(), 4);
        assert_eq!(a.classes[2], original.classes[4]);
        assert_eq!(a.teachers[0].scoped, [(48, Some(2), None)]);
        assert_eq!(a.subjects[0].bans, [(1, Some(2), None)]);
        assert_eq!(a.subjects[0].exceptions, [(1, 2, 1)]);
        assert_eq!(
            a.lessons.len(),
            original
                .lessons
                .iter()
                .filter(|l| l.c != 0 && l.c != 3)
                .count()
        );
        assert!(a.verify());
        assert!(!a.approved);
        assert_eq!(ui.app.db.versions[0].school, original);
        assert!(ui.app.db.empty_template(0).is_none());
        ui.dispatch("undo");
        assert_eq!(ui.snapshot(), before);
    }

    #[test]
    fn stage_tabs_create_only_real_sections_and_keep_other_stages() {
        let mut ui = Native::new("");
        let mut f = render::Fonts::default();
        ui.dispatch("nav:setup");
        assert_eq!(ui.app.db.grade_rows().len(), 6);
        for (stage, count) in [
            ("stage:2", 0),
            ("stage:3", 0),
            ("stage:0", 6),
            ("stage:1", 3),
        ] {
            press(&mut ui, &mut f, stage);
            assert!(ui.dirty());
            ui = Native::new(&ui.snapshot());
            assert!(!ui.load_failed);
            assert_eq!(ui.app.db.grade_rows().len(), count);
            assert_eq!(ui.app.a(), &School::empty());
            ui.dispatch("nav:setup");
        }
        press(&mut ui, &mut f, "nav:classes");
        assert_eq!(
            ui.app
                .db
                .grade_rows()
                .iter()
                .map(|g| g.title)
                .collect::<Vec<_>>(),
            ["الأول متوسط", "الثاني متوسط", "الثالث متوسط"]
        );
        press(&mut ui, &mut f, "template:1");
        assert_eq!(field(&ui.form, "stage"), "المتوسطة");
        assert_eq!(field(&ui.form, "name"), "الثاني متوسط");
        press(&mut ui, &mut f, "submit");
        assert_eq!(ui.app.a().classes.len(), 1);
        assert_eq!(ui.app.a().classes[0].name, "الثاني متوسط / أ");
        assert_eq!(ui.app.a().capacity(), 30);
        press(&mut ui, &mut f, "flip:group0");
        press(&mut ui, &mut f, "open:newsection:0");
        ui.dispatch("set:division0:ب");
        press(&mut ui, &mut f, "submit");
        assert_eq!(ui.app.db.grade_rows()[1].members, vec![0, 1]);
        press(&mut ui, &mut f, "open:gradeform:new");
        ui.dispatch("set:name:الثاني");
        press(&mut ui, &mut f, "submit");
        assert_eq!(ui.app.a().classes.len(), 2);
        assert_eq!(ui.app.modal, "gradeform:new");
        ui.dispatch("close");
        for (cmd, stage) in [("stage:2", "الإعدادية"), ("stage:3", "الثانوية")] {
            ui.dispatch("nav:setup");
            press(&mut ui, &mut f, cmd);
            press(&mut ui, &mut f, "nav:classes");
            assert!(ui.app.db.grade_rows().is_empty());
            press(&mut ui, &mut f, "open:gradeform:new");
            assert_eq!(field(&ui.form, "stage"), stage);
            ui.dispatch("set:name:السادس العلمي");
            ui.dispatch("set:division0:ج");
            press(&mut ui, &mut f, "submit");
            assert_eq!(ui.app.db.grade_rows().len(), 1);
            assert_eq!(ui.app.a().classes.last().unwrap().limits[0], 6);
        }
        ui.dispatch("nav:setup");
        press(&mut ui, &mut f, "stage:0");
        press(&mut ui, &mut f, "nav:classes");
        press(&mut ui, &mut f, "template:5");
        press(&mut ui, &mut f, "submit");
        assert_eq!(ui.app.a().classes.len(), 5);
        assert_eq!(ui.app.a().capacity(), 151);
        assert_eq!(ui.app.db.grade_rows()[5].members, vec![4]);
        ui.dispatch("nav:setup");
        press(&mut ui, &mut f, "stage:1");
        let reopened = Native::new(&ui.snapshot());
        assert_eq!(reopened.app.db.grade_rows()[1].members, vec![0, 1]);
        assert_eq!(reopened.app.a(), ui.app.a());
    }

    #[test]
    fn pre_2_backups_preserve_scheduled_lessons_and_archive_on_stage_change() {
        let mut ui = Native::with_test_school();
        let school = ui.app.a().clone();
        ui.app.db.versions.push(
            Version {
                title: "النسخة".into(),
                date: "2026-09-01".into(),
                school: school.clone(),
            }
            .into(),
        );
        let raw = ui.snapshot();
        assert!(!raw.contains("selected_stage"));
        let mut ui = Native::new(&raw);
        assert_eq!(ui.app.db.grade_rows().len(), 6);
        assert!(ui
            .app
            .db
            .grade_rows()
            .iter()
            .enumerate()
            .all(|(i, g)| g.members == [i]));
        ui.dispatch("nav:setup");
        for cmd in ["stage:1", "stage:2", "stage:3", "stage:0"] {
            ui.dispatch(cmd);
            let check = backup::load(&ui.snapshot()).unwrap();
            assert_eq!(check.school, school);
            assert_eq!(check.versions.len(), 1);
            assert_eq!(check.versions[0].school, school);
        }
        let mut old = Store::default();
        old.school = school;
        for cl in &mut old.school.classes {
            cl.stage = "المرحلة المتوسطة".into();
        }
        assert_eq!(old.stage(), stages::Stage::Middle);
        assert!(old.grade_rows().iter().any(|g| g.members == [0]));
    }

    fn visible_tap(ui: &mut Native, fonts: &mut render::Fonts, action: &str) {
        ui.render(fonts, 390., 882., 0.5);
        let &(r, _) = ui
            .hits
            .iter()
            .rev()
            .find(|(r, cmd)| cmd == action && r.1 >= 62. && r.1 + r.3 < 882.)
            .unwrap_or_else(|| {
                panic!(
                    "{action} missing at {} {} {}",
                    ui.app.page, ui.app.modal, ui.y
                )
            });
        ui.tap(r.0 + r.2 * 0.5, r.1 + r.3 * 0.5);
    }

    #[test]
    fn touch_ban_menus_apply_only_to_selected_day_and_class() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        ui.dispatch("nav:subjects");
        for action in [
            "unfold:0",
            "drop:banclass",
            "set:banclass:1",
            "drop:banday",
            "set:banday:2",
            "block:0:1",
        ] {
            visible_tap(&mut ui, &mut fonts, action);
        }
        assert!(ui.app.a().subjects[0].forbidden(0, 1, 1));
        assert!(!ui.app.a().subjects[0].forbidden(1, 1, 1));
        assert!(!ui.app.a().subjects[0].forbidden(0, 2, 1));
        ui.dispatch("open:subject:0");
        for action in [
            "flip:p0",
            "drop:banclass",
            "set:banclass:1",
            "drop:banday",
            "set:banday:2",
            "inherited:الكل",
            "flip:ban-1-2-1",
        ] {
            visible_tap(&mut ui, &mut fonts, action);
        }
        press(&mut ui, &mut fonts, "submit");
        assert!(ui.app.a().subjects[0].blocked.contains(&0));
        assert!(ui.app.a().subjects[0].bans.is_empty());
    }
    #[test]
    fn touch_grade_editor_preserves_group_assignments_and_rejects_duplicate_names() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        ui.app.db.school.teachers[0]
            .scoped
            .push((16, Some(0), Some(0)));
        ui.dispatch("nav:classes");
        press(&mut ui, &mut fonts, "flip:group0");
        press(&mut ui, &mut fonts, "open:newsection:0");
        assert_eq!(field(&ui.form, "name"), "الأول");
        press(&mut ui, &mut fonts, "edit:division0");
        ui.finish_edit(Some("ب"));
        press(&mut ui, &mut fonts, "submit");
        let a = ui.app.a();
        assert_eq!(a.classes.len(), 7);
        assert_eq!(a.grade_groups().len(), 6);
        assert!(a.teachers[0].qualified(6, 0));
        assert!(!a.teachers[0].available(6, 0, 16));
        let before = ui.snapshot();
        press(&mut ui, &mut fonts, "flip:group0");
        press(&mut ui, &mut fonts, "open:gradeform:0");
        ui.dispatch("set:division0:ب");
        press(&mut ui, &mut fonts, "submit");
        assert_eq!(ui.snapshot(), before);
        assert_eq!(ui.app.modal, "gradeform:0");
        ui.dispatch("set:division1:أ");
        press(&mut ui, &mut fonts, "submit");
        assert_eq!(reports::grade(&ui.app.a().classes[0].name).1, "ب");
        assert_eq!(reports::grade(&ui.app.a().classes[6].name).1, "أ");
        ui.dispatch("undo");
        assert_eq!(ui.snapshot(), before);
        press(&mut ui, &mut fonts, "open:gradeform:new");
        ui.dispatch("set:name:الأول");
        ui.dispatch("set:stage:المتوسطة");
        press(&mut ui, &mut fonts, "submit");
        assert_eq!(ui.app.a().grade_groups().len(), 7);
        assert_eq!(ui.app.a().grade_label(0), "الأول · الابتدائية");
        assert_eq!(ui.app.a().grade_label(7), "الأول · المتوسطة");
        assert!(!ui.app.a().teachers[0].qualified(7, 0));
        assert!(ui.app.a().teachers[0].available(7, 0, 16));
    }
    #[test]
    fn applying_previews_rechecks_pins_and_preserves_large_archives() {
        let mut ui = Native::with_test_school();
        let app = &mut ui.app;
        let apply = Event {
            act: "apply".into(),
            ..Default::default()
        };
        app.modal = "changes".into();
        app.db.school.lessons[0].lock = true;
        let mut altered = app.a().clone();
        altered.lessons.remove(0);
        app.candidate = Some(altered.clone());
        app.pending = Some(app.db.clone());
        let orig = app.a().clone();
        assert!(app.act(&apply).unwrap_err().contains("المثبّتة"));
        assert_eq!(app.a(), &orig);
        assert_eq!(app.candidate.as_ref(), Some(&altered));
        let mut draft = orig.clone();
        draft.lessons.pop();
        app.candidate = Some(draft);
        let saved = Version {
            school: orig.clone(),
            date: String::new(),
            title: "جدول".into(),
        };
        app.db.versions = vec![saved.into(); 30];
        app.pending = Some(app.db.clone());
        app.act(&apply).unwrap();
        assert_eq!(app.a(), &orig);
        assert_eq!(app.db.versions.len(), 31);
        assert_eq!(app.db.versions[30].school, orig);
    }
    #[test]
    fn touch_default_limits_keep_the_board_and_reserve_sunday_for_sixth() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        ui.app.db.school.periods = 7;
        ui.app.db.school.times.clear();
        for c in &mut ui.app.db.school.classes {
            c.limits = [4; 7];
        }
        let old = ui.app.a().lessons.clone();
        ui.dispatch("nav:limits");
        press(&mut ui, &mut fonts, "open:confirm:reset-limits");
        press(&mut ui, &mut fonts, "reset-limits");
        let a = ui.app.a();
        assert_eq!(a.lessons, old);
        assert_eq!(a.classes[5].limits, [7, 6, 6, 6, 6, 6, 6]);
        assert_eq!(a.capacity(), 181);
        assert_eq!(field(&ui.form, "l5_0"), "7");
        ui.app.db.school.classes[5].goals[0] += 1;
        assert_eq!(ui.app.a().capacity(), 181);
        ui.dispatch("undo");
        assert_eq!(ui.app.a().classes[5].limits, [4; 7]);
    }
    #[test]
    fn touch_ban_selection_does_not_change_inherited_rules() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        let mut parallel = ui.app.a().classes[0].clone();
        parallel.name = "الأول الابتدائي / ب".into();
        ui.app.db.school.classes.push(parallel);
        ui.dispatch("nav:availability");
        let before = ui.snapshot();
        press(&mut ui, &mut fonts, "select-day:2");
        assert_eq!(before, ui.snapshot());
        visible_tap(&mut ui, &mut fonts, "availability-set:block");
        assert_eq!(ui.app.a().teachers[0].off.len(), 7);
        for action in [
            "open:pick:scope-c",
            "value:scope-c:1",
            "open:pick:scope-s",
            "value:scope-s:1",
        ] {
            press(&mut ui, &mut fonts, action);
        }
        press(&mut ui, &mut fonts, "select-period:0");
        assert_eq!(filter_ids(&ui.form, "chosen", 112), [0, 16, 48, 64]);
        visible_tap(&mut ui, &mut fonts, "availability-set:block");
        let t = &ui.app.a().teachers[0];
        assert_eq!(t.scoped.len(), 8);
        assert!(!t.available(6, 0, 0));
        assert!(t.available(1, 0, 0));
        assert!(t.available(0, 1, 0));
        assert!(!t.available(1, 1, 32));
        press(&mut ui, &mut fonts, "select-period:0");
        visible_tap(&mut ui, &mut fonts, "availability-set:allow");
        assert!(ui.app.a().teachers[0].scoped.is_empty());
        assert_eq!(ui.app.a().teachers[0].off.len(), 7);
        press(&mut ui, &mut fonts, "open:confirm:clearavailability");
        ui.dispatch("back");
        assert_eq!(ui.app.a().teachers[0].off.len(), 7);
        press(&mut ui, &mut fonts, "open:confirm:clearavailability");
        press(&mut ui, &mut fonts, "clearavailability");
        assert!(ui.app.a().teachers[0].off.is_empty());
        ui.dispatch("undo");
        assert_eq!(ui.app.a().teachers[0].off.len(), 7);
    }

    #[test]
    fn touch_legacy_subject_and_new_priority_round_trip() {
        let mut old = serde_json::to_value(Native::with_test_school().app.db).unwrap();
        for (i, sub) in old["school"]["subjects"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            sub.as_object_mut().unwrap().remove("morning");
            sub["early"] = (i == 0).into();
        }
        old["school"]["name"] = "الحالة القديمة".into();
        let mut ui = Native::new(&old.to_string());
        assert_eq!(ui.app.a().name, "الحالة القديمة");
        assert_eq!(ui.app.a().subjects[0].morning, 2);
        assert_eq!(ui.app.a().subjects[1].morning, 1);
        let mut fonts = render::Fonts::default();
        ui.dispatch("nav:subjects");
        press(&mut ui, &mut fonts, "open:subject:0");
        press(&mut ui, &mut fonts, "set:morning:2");
        press(&mut ui, &mut fonts, "edit:code");
        ui.finish_edit(Some("عربي"));
        press(&mut ui, &mut fonts, "submit");
        let loaded = Native::new(&ui.snapshot());
        assert_eq!(loaded.app.a().subjects[0].morning, 3);
        assert_eq!(loaded.app.a().subjects[0].code, "عربي");
    }
    #[test]
    fn touch_grade_assignments_survive_edit_and_new_sections() {
        let mut fonts = render::Fonts::default();
        let mut ui = Native::with_test_school();
        ui.dispatch("nav:teachers");
        let i = ui.app.a().teachers.len();
        press(&mut ui, &mut fonts, "open:teacher:new");
        press(&mut ui, &mut fonts, "edit:name");
        ui.finish_edit(Some("معلّم تجريبي"));
        for act in [
            "flip:expand0",
            "grade:0:all",
            "grade:0:1",
            "flip:expand1",
            "grade:1:1",
            "flip:expand2",
            "grade:2:all",
            "flip:showcode",
            "edit:code",
        ] {
            press(&mut ui, &mut fonts, act);
        }
        ui.finish_edit(Some("AB1"));
        press(&mut ui, &mut fonts, "submit");
        assert_eq!(ui.app.modal, "", "{}", ui.toast);
        let mut ui = Native::new(&ui.snapshot());
        for name in ["الثاني الابتدائي / ب", "السابع / أ"] {
            ui.dispatch("open:class:new");
            ui.dispatch(&format!("set:name:{name}"));
            ui.dispatch("submit");
            assert_eq!(ui.app.modal, "", "{}", ui.toast);
        }
        let t = &ui.app.a().teachers[i];
        assert_eq!(t.code, "AB1");
        assert_eq!(t.all_grades, [2]);
        for c in 0..8 {
            assert_eq!(t.qualified(c, 0), c < 6 && c != 1);
            assert_eq!(t.qualified(c, 1), c == 1 || c == 6);
            assert!(t.qualified(c, 2));
            assert!(!t.qualified(c, 3));
        }
        ui.dispatch(&format!("open:teacher:{i}"));
        assert!(ui.form.contains_key("expand0") && ui.form.contains_key("showcode"));
        press(&mut ui, &mut fonts, "grade:1:1");
        press(&mut ui, &mut fonts, "submit");
        assert_eq!(ui.app.a().teachers[i].subjects, [0, 2]);
    }

    #[test]
    fn pinned_list_headers_and_names_stay_with_their_values() {
        let mut fonts = render::Fonts::default();
        let band = |image: &tiny_skia::Pixmap, l: usize, r: usize, y0: usize, y1: usize| {
            image
                .data()
                .chunks_exact(320 * 4)
                .skip(y0)
                .take(y1 - y0)
                .flat_map(|line| line[l * 4..r * 4].iter().copied())
                .collect::<Vec<_>>()
        };
        for kind in ["needs", "allocations", "matrix"] {
            let mut ui = Native::with_test_school();
            ui.app.db.scale = 140;
            ui.dispatch(&format!("rep:{kind}"));
            let mut draw = |ui: &mut Native| ui.render(&mut fonts, 320., 490., 1.);
            draw(&mut ui);
            assert!(ui.width > 0. && ui.height > 350., "{kind}");
            ui.drag(0., -230.);
            let before = draw(&mut ui);
            let first = ui.active_report_page().unwrap() as *const _;
            ui.drag(5000., 0.);
            let sideways = draw(&mut ui);
            // The allocation grid pins a 25.5% name column and a 49 dp header
            // at this scale. Sample only the pinned cells, not the next column/row.
            let (left, bottom) = if kind == "allocations" {
                (234, 110)
            } else {
                (222, 119)
            };
            assert!(std::ptr::eq(first, ui.active_report_page().unwrap()));
            assert!(
                band(&before, left, 304, 155, 360) == band(&sideways, left, 304, 155, 360),
                "name moved in {kind}"
            );
            assert!(
                band(&before, 18, 183, 65, 120) != band(&sideways, 18, 183, 65, 120),
                "missing columns in {kind}"
            );
            ui.drag(0., -116.);
            let down = draw(&mut ui);
            assert!(
                band(&down, 16, 303, 65, bottom) == band(&sideways, 16, 303, 65, bottom),
                "header moved in {kind}"
            );
            assert!(
                band(&down, left, 304, 155, 360) != band(&sideways, left, 304, 155, 360),
                "rows stuck in {kind}"
            );
        }
    }
    #[test]
    fn pinned_swap_can_be_cancelled_and_restarted_without_losing_the_row() {
        let mut fonts = render::Fonts::default();
        for mode in ["week", "class", "all"] {
            let mut ui = Native::with_test_school();
            match mode {
                "week" => {
                    ui.dispatch("nav:week");
                    ui.dispatch("toggle-swap");
                }
                "class" => ui.dispatch("rep:class"),
                _ => ui.dispatch("openfull"),
            };
            let mut draw = |ui: &mut Native| ui.render(&mut fonts, 390., 520., 1.);
            draw(&mut ui);
            ui.drag(0., if mode == "all" { -750. } else { -359. });
            draw(&mut ui);
            let (r, cmd) = ui
                .hits
                .iter()
                .find(|(r, k)| {
                    k.starts_with("cell:")
                        && r.0 > 15.
                        && r.0 + r.2 < 375.
                        && r.1 > 158.
                        && r.1 + r.3 < 420.
                })
                .unwrap_or_else(|| panic!("no visible lesson for {mode} at {}", ui.y))
                .clone();
            let (x, y) = (r.0 + r.2 / 2., r.1 + r.3 / 2.);
            let school = ui.app.a().clone();
            for _ in 0..2 {
                ui.tap(x, y);
                assert!(ui.app.swap.is_some(), "{mode} {cmd}");
                draw(&mut ui);
                let cancel = ui
                    .hits
                    .iter()
                    .rev()
                    .find(|(rect, k)| k == "clear-pair" && rect.1 >= 62. && rect.1 < 115.)
                    .unwrap_or_else(|| panic!("no cancel for {mode} at {}", ui.y))
                    .0;
                let (same, hit) = ui
                    .hits
                    .iter()
                    .rev()
                    .find(|(rect, _)| rect.contains(x, y))
                    .unwrap();
                assert_eq!(hit, &cmd);
                assert!((same.1 - r.1).abs() < 1.);
                ui.tap(cancel.0 + cancel.2 / 2., cancel.1 + cancel.3 / 2.);
                draw(&mut ui);
                assert!(ui.app.swap_mode && ui.app.swap.is_none());
                assert_eq!(ui.app.a(), &school);
            }
        }
    }
    #[test]
    fn crossing_the_border_on_release_cannot_swap_two_lessons() {
        let mut ui = Native::with_test_school();
        ui.dispatch("rep:class");
        ui.hits = vec![
            (render::R(0., 0., 50., 60.), "cell:0:1".into()),
            (render::R(50., 0., 50., 60.), "cell:0:4".into()),
        ];
        ui.release_tap((49., 12.), (51., 12.));
        assert_eq!(ui.app.swap, None);
        ui.release_tap((49., 12.), (47., 12.));
        assert_eq!(ui.app.swap, Some((0, 1)));
        let old = ui.app.a().clone();
        ui.release_tap((49., 12.), (51., 12.));
        assert_eq!(ui.app.swap, Some((0, 1)));
        assert_eq!(&old, ui.app.a());
    }
    #[test]
    #[cfg(feature = "host-highs")]
    fn retry_after_bounded_infeasibility_uses_the_real_optimizer() {
        let mut ui = Native::with_test_school();
        let mut a = School::sample();
        a.classes.truncate(1);
        a.lessons.retain(|l| l.c == 0);
        for t in &mut a.teachers {
            t.classes.clear();
        }
        let pin = a.lessons[0];
        for i in 1..=8 {
            let l = a.lessons[i];
            assert!(!l.lock);
            let teachers = a.qualifies(0, l.s);
            a.lessons[i].t = (0..a.teachers.len())
                .find(|t| !teachers.contains(t))
                .unwrap();
        }
        a.lessons.pop();
        assert!(a.verify() && preflight(&a).is_empty());
        ui.app.db.school = a;
        ui.dispatch("nav:distribute");
        ui.dispatch("checkdist");
        ui.dispatch("start");
        let app = &mut ui.app;
        assert!(app.schedule_plan.nearly_complete && !app.schedule_plan.blocked);
        app.schedule_plan.nearby = None;
        app.round = 5;
        let now = std::time::Instant::now();
        while !app.cp_complete && !app.highs_complete && now.elapsed().as_secs() < 12 {
            app.solver_job();
            std::thread::sleep(std::time::Duration::from_millis(6));
        }
        assert!(
            app.highs_runs >= 1 && app.cp_runs >= 1,
            "{} attempts {:?}",
            app.highs_runs + app.cp_runs,
            app.highs_skipped
        );
        assert!(app.cp_complete, "{:?}", app.highs_skipped);
        let solved = app.candidate.as_ref().unwrap();
        assert!(solved.lessons.contains(&pin));
        assert_eq!(solved.days, app.a().days);
        assert_eq!(shortage(solved), 0);
        assert!(conflicts(solved, false).is_empty());
    }
    #[test]
    fn new_controls_and_persisted_weight() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        assert_eq!(ui.app.db.report.model, 1);
        ui.dispatch("nav:settings");
        for weight in [0, 2, 3, 4, 1] {
            ui.render(&mut fonts, 390., 900., 1.);
            let r = ui
                .hits
                .iter()
                .find(|(_, k)| *k == format!("value:weight:{weight}"))
                .unwrap()
                .0;
            ui.tap(r.0 + r.2 / 2., r.1 + r.3 / 2.);
            assert_eq!(Native::new(&ui.snapshot()).app.db.font_weight, weight);
        }
        ui.dispatch("open:class:0");
        ui.render(&mut fonts, 390., 840., 1.);
        assert!(ui.hits.iter().all(|(_, k)| k != "edit:d0"));
        let (rect, _) = ui
            .hits
            .iter()
            .find(|(_, k)| k.starts_with("counter:d0:0"))
            .unwrap();
        let (x, y) = (rect.0 + 12., rect.1 + 15.);
        let n0 = n(&ui.form, "d0");
        ui.tap(x, y);
        assert_eq!(n(&ui.form, "d0"), n0 - 1);
        assert!(ui.edit_request().is_none());
        ui.render(&mut fonts, 390., 840., 1.);
        let rect = ui
            .hits
            .iter()
            .find(|(_, k)| k.starts_with("counter:d0:1"))
            .unwrap()
            .0;
        ui.tap(rect.0 + 14., rect.1 + 16.);
        assert_eq!(n(&ui.form, "d0"), n0);
    }
    #[test]
    fn teacher_week_fits_and_bottom_inset_has_no_ink() {
        use crate::viewport::*;
        let mut ui = Native::with_test_school();
        let mut f = render::Fonts::default();
        ui.dispatch("nav:week");
        ui.dispatch("mode:teacher");
        assert_eq!(ui.app.mode, "teacher");
        for (w, h) in [(350., 738.), (390., 844.)] {
            ui.render(&mut f, w, h, 1.);
            assert_eq!(ui.width, 0.);
            let cells = ui
                .hits
                .iter()
                .filter(|(_, k)| k.starts_with("cell:"))
                .collect::<Vec<_>>();
            assert!(!cells.is_empty());
            assert!(cells
                .iter()
                .all(|(r, _)| r.0 >= 0. && r.0 + r.2 <= w && r.1 + r.3 <= h - 92.));
        }
        let v = Viewport::new(
            390,
            844,
            1.,
            Insets {
                bottom: 31,
                ..Default::default()
            },
        )
        .unwrap();
        let mut image = v.render(&mut ui, &mut f);
        let end = image.data().len();
        image.data_mut()[end - 56..end - 52].fill(3);
        let pad = v.navigation_row(&image);
        assert!(pad.chunks_exact(4).all(|px| px == &pad[..4]));
    }
    #[test]
    fn proposed_rule_waits_for_review_then_undo_redo() {
        let mut ui = Native::with_test_school();
        let mut original = School::sample();
        original.subjects[1].blocked.push(0);
        ui.app.db.school = original.clone();
        ui.dispatch("nav:distribute");
        ui.dispatch("trial");
        for _ in 0..73 {
            if !ui.busy() {
                break;
            }
            ui.tick();
        }
        assert_eq!(ui.app.modal, "advice");
        assert!(ui.app.relief.answer.is_some());
        ui.dispatch("accept-relief");
        assert_eq!(ui.app.modal, "changes");
        assert_eq!(ui.app.a(), &original);
        ui.dispatch("apply");
        let approved = ui.app.a().clone();
        assert_ne!(approved, original);
        assert!(conflicts(&approved, false).is_empty());
        assert_eq!(shortage(&approved), 0);
        ui.dispatch("undo");
        assert_eq!(ui.app.a(), &original);
        ui.dispatch("redo");
        assert_eq!(ui.app.a(), &approved);
    }
    #[test]
    fn beta4_whole_week_and_only_enabled_cells_are_touchable() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        ui.app.db.school.periods = 7;
        for class in &mut ui.app.db.school.classes {
            class.limits = [7; 7];
        }
        ui.app.db.school.classes[5].goals[0] += 1;
        ui.dispatch("nav:week");
        for (width, height) in [(350., 738.), (390., 844.), (360., 780.)] {
            for c in [0, 5] {
                ui.dispatch(&format!("value:c:{c}"));
                let frame = ui.render(&mut fonts, width, height, 1.25);
                assert_eq!(ui.width, 0.);
                let mut seen = 0;
                for (rect, id) in ui.hits.iter().filter(|(_, k)| k.starts_with("cell:")) {
                    assert!(
                        rect.0 > 0. && rect.0 + rect.2 <= width && rect.1 + rect.3 <= height - 93.,
                        "{id} extends outside {width}x{height}"
                    );
                    let press = ui
                        .hits
                        .iter()
                        .rev()
                        .find(|(r, _)| r.contains(rect.0 + rect.2 / 2., rect.1 + rect.3 / 2.))
                        .unwrap();
                    assert_eq!(press.1, *id);
                    let k: usize = id.split(':').last().unwrap().parse().unwrap();
                    assert!(k % 16 < 6 || (k == 6 && c == 5));
                    seen += 1;
                }
                assert_eq!(seen, 30 + usize::from(c == 5));
                ui.recycle_frame(frame);
            }
        }
    }
    #[test]
    fn beta4_scroll_reverses_without_stale_pixels_or_stale_actions() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        for route in ["nav:home", "nav:teachers", "rep:allocations", "nav:week"] {
            ui.dispatch(route);
            let start = ui.render(&mut fonts, 360., 700., 1.5);
            let at = |ui: &Native, x, y| {
                ui.hits
                    .iter()
                    .rev()
                    .find(|(r, _)| r.contains(x, y))
                    .map(|(_, act)| act.clone())
            };
            let actions = |ui: &Native| {
                [(40., 32.), (82., 90.), (150., 350.), (53., 655.)].map(|(x, y)| at(ui, x, y))
            };
            let before = actions(&ui);
            for dy in [-45., -138., -219., -328., 203., 180., 92., 5000.] {
                ui.drag(0., dy);
                let frame = ui.render(&mut fonts, 360., 700., 1.5);
                assert_eq!(at(&ui, 53., 655.), before[3]);
                ui.recycle_frame(frame);
            }
            let back = ui.render(&mut fonts, 360., 700., 1.5);
            assert_eq!(ui.y, 0.);
            assert_eq!(actions(&ui), before);
            assert!(start.data() == back.data(), "{route}");
        }
    }
    #[test]
    fn scroll_band_buttons_match_a_fresh_layout_in_both_directions() {
        let mut fonts = render::Fonts::default();
        for route in [
            "nav:home",
            "nav:setup",
            "nav:teachers",
            "nav:reports",
            "rep:allocations",
            "nav:settings",
            "nav:week",
            "rep:all",
        ] {
            let mut cached = Native::with_test_school();
            let mut fresh = Native::with_test_school();
            for ui in [&mut cached, &mut fresh] {
                ui.dispatch(route);
                ui.render(&mut fonts, 360., 595., 1.25);
            }
            let find = |ui: &Native, x, y| {
                ui.hits
                    .iter()
                    .rev()
                    .find(|(r, _)| r.contains(x, y))
                    .map(|(_, cmd)| cmd.clone())
            };
            for dy in [
                -212., -246., -193., -328., -216., -301., 257., 198., 412., 299., 499.,
            ] {
                cached.drag(0., dy);
                fresh.y = cached.y;
                fresh.invalidate_page();
                let a = cached.render(&mut fonts, 360., 595., 1.25);
                let b = fresh.render(&mut fonts, 360., 595., 1.25);
                let n = a
                    .data()
                    .iter()
                    .zip(b.data())
                    .filter(|(x, y)| x.abs_diff(**y) > 90)
                    .count();
                assert!(
                    n < a.data().len() / 100,
                    "{route} y={} {n} changed",
                    cached.y
                );
                for y in (66..502).step_by(9) {
                    for x in (18..350).step_by(21) {
                        let (x, y) = (x as f32 + 0.37, y as f32 + 0.19);
                        let key = find(&fresh, x, y);
                        if find(&fresh, x, y - 1.) == key && find(&fresh, x, y + 1.) == key {
                            assert_eq!(
                                find(&cached, x, y),
                                key,
                                "{route} scroll {} at {x} {y}",
                                cached.y
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn pinned_week_keeps_days_above_lessons_at_both_horizontal_limits() {
        let mut fonts = render::Fonts::default();
        for w in [320., 390., 510.] {
            let mut ui = Native::with_test_school();
            ui.dispatch("nav:week");
            ui.render(&mut fonts, w, 425., 1.);
            ui.drag(0., -420.);
            for direction in [0., 5000.] {
                ui.drag(direction, 0.);
                ui.render(&mut fonts, w, 425., 1.);
                let at = |x, y| {
                    ui.hits
                        .iter()
                        .rev()
                        .find(|(rect, _)| rect.contains(x, y))
                        .unwrap()
                };
                assert_eq!(at(90., 75.).1, "");
                let left = ui
                    .hits
                    .iter()
                    .filter(|(r, k)| k.starts_with("cell:") && r.0 >= 16. && r.1 > 96.)
                    .map(|(r, _)| r.0)
                    .min_by(f32::total_cmp)
                    .unwrap();
                assert!((left - 18.8).abs() < 0.1, "left edge {left} at {w}");
                let (card, lesson) = ui
                    .hits
                    .iter()
                    .find(|(r, k)| {
                        k.starts_with("cell:") && r.0 >= 16. && r.1 > 96. && r.1 + r.3 < 330.
                    })
                    .expect("a complete visible lesson");
                assert_eq!(&at(card.0 + card.2 / 2., card.1 + card.3 / 2.).1, lesson);
            }
        }
    }
    #[test]
    fn pinned_days_block_taps_and_switching_teacher_rebuilds_the_page() {
        let mut fonts = render::Fonts::default();
        let mut ui = Native::with_test_school();
        ui.dispatch("rep:teacher");
        ui.render(&mut fonts, 320., 405., 1.);
        let first = ui.active_report_page().unwrap().heading.clone();
        ui.drag(0., -320.);
        ui.render(&mut fonts, 320., 405., 1.);
        assert!(ui.y >= 270.);
        assert_eq!(
            ui.hits
                .iter()
                .rev()
                .find(|(r, _)| r.contains(180., 80.))
                .unwrap()
                .1,
            ""
        );
        ui.tap(180., 80.);
        assert!(ui.app.swap.is_none());
        ui.dispatch("value:t:1");
        assert!(ui.active_report_page().is_none());
        ui.render(&mut fonts, 320., 405., 1.);
        assert_ne!(ui.active_report_page().unwrap().heading, first);
        assert_eq!(
            ui.active_report_page().unwrap().heading,
            ui.report()[0].heading
        );
    }
    #[test]
    fn list_reports_reach_the_last_column_without_changing_the_export() {
        let mut fonts = render::Fonts::default();
        for kind in ["allocations", "needs", "matrix"] {
            let mut ui = Native::with_test_school();
            ui.dispatch(&format!("rep:{kind}"));
            let csv = reports::csv(&ui.report());
            for (width, zoom) in [(320., 140), (390., 100), (844., 85)] {
                ui.app.db.scale = zoom;
                ui.render(&mut fonts, width, 690., 1.);
                if kind == "needs" && width == 390. {
                    assert!(ui.width < 0.1, "the requested counts must fit on a phone");
                } else if width < 400. {
                    assert!(ui.width > 0.);
                }
                ui.drag(5000., -5000.);
                ui.render(&mut fonts, width, 690., 1.);
                assert!((ui.x - ui.width).abs() < 0.5);
                assert_eq!(reports::csv(&ui.report()), csv);
                ui.drag(-5000., 5000.);
                ui.render(&mut fonts, width, 690., 1.);
                assert_eq!(ui.x, 0.);
            }
        }
    }

    #[test]
    fn teacher_load_replaces_the_fourth_tile_without_a_duplicate_link() {
        let mut fonts = render::Fonts::default();
        let mut ui = Native::with_test_school();
        assert_eq!(reports::TYPES[3], ("allocations", "نصاب المعلمين"));
        for width in [360., 720., 1150.] {
            ui.dispatch("nav:reports");
            ui.render(&mut fonts, width, 1280., 1.);
            let actions = ui
                .hits
                .iter()
                .filter(|(_, s)| s == "rep:allocations")
                .collect::<Vec<_>>();
            assert_eq!(actions.len(), 1);
            assert!(!ui.hits.iter().any(|(_, cmd)| cmd == "rep:work"));
            let r = actions[0].0;
            assert_eq!(r.3, 201.);
            ui.tap(r.0 + r.2 / 2., r.1 + r.3 / 2.);
            assert_eq!(ui.app.report, "allocations");
            assert_eq!(ui.app.db.report.paper, 1);
            assert_eq!(ui.report()[0].heading, "نصاب المعلمين");
        }
        ui.dispatch("rep:work");
        assert_eq!(ui.app.report, "allocations");
    }
    #[test]
    fn touch_gallery_to_selected_report_and_download() {
        let mut fonts = render::Fonts::default();
        let mut ui = Native::with_test_school();
        for kind in ["teacher", "class", "all", "needs", "matrix", "allocations"] {
            ui.dispatch("nav:reports");
            press(&mut ui, &mut fonts, &format!("rep:{kind}"));
            assert_eq!(ui.app.report, kind);
            if matches!(kind, "teacher" | "class") {
                let id = if kind == "teacher" { "t" } else { "c" };
                let old = ui.report()[0].heading.clone();
                visible_tap(&mut ui, &mut fonts, &format!("open:pick:{id}"));
                press(&mut ui, &mut fonts, &format!("value:{id}:1"));
                assert_ne!(ui.report()[0].heading, old);
                assert_eq!(
                    if kind == "teacher" {
                        ui.app.t
                    } else {
                        ui.app.c
                    },
                    1
                );
            }
            visible_tap(&mut ui, &mut fonts, "open:output");
            visible_tap(&mut ui, &mut fonts, "option:format:3");
            visible_tap(&mut ui, &mut fonts, "write");
            let file = ui.outgoing.take().unwrap();
            assert_eq!(file.name, format!("Jadwali-{kind}.csv"));
            assert_eq!(file.data, reports::csv(&ui.report()));
        }
    }

    #[test]
    fn touch_reports_open_above_fold_and_show_missing_data_actions() {
        let mut fonts = render::Fonts::default();
        for empty in [true, false] {
            let mut ui = Native::with_test_school();
            if empty {
                ui.dispatch("fresh");
            }
            for (kind, _) in reports::TYPES {
                ui.dispatch("nav:reports");
                press(&mut ui, &mut fonts, &format!("rep:{kind}"));
                assert_eq!(ui.app.report, kind);
                ui.render(&mut fonts, 360., 740., 0.5);
                assert_eq!((ui.x, ui.y), (0., 0.));
                assert!(!ui
                    .hits
                    .iter()
                    .any(|(_, name)| name.starts_with("rep:") && name != "rep:library"));
                let has = |cmd: &str| {
                    ui.hits
                        .iter()
                        .any(|(r, name)| name == cmd && r.1 >= 62. && r.1 < 645.)
                };
                if empty {
                    assert!(has("nav:setup"), "{kind}");
                    assert!(!has("open:output"));
                } else {
                    if kind == "all" {
                        assert!(has("option:model:4"), "{:?}", ui.hits);
                    } else {
                        assert!(has("open:output"), "{kind}");
                    }
                    if matches!(kind, "teacher" | "class") {
                        assert!(ui.hits.iter().any(|(r, name)| name.starts_with("cell:")
                            && r.1 < 640.
                            && r.3 >= 44.));
                        let all = ui.report()[0]
                            .rows
                            .iter()
                            .flatten()
                            .filter_map(|v| v.lesson)
                            .collect::<Vec<_>>();
                        let mut seen = std::collections::BTreeSet::new();
                        for (x, y) in [
                            (0., 0.),
                            (140., 0.),
                            (140., 0.),
                            (140., 0.),
                            (0., -500.),
                            (-140., 0.),
                            (-140., 0.),
                            (-140., 0.),
                        ] {
                            ui.drag(x, y);
                            ui.render(&mut fonts, 360., 740., 0.5);
                            for (r, cmd) in &ui.hits {
                                if cmd.starts_with("cell:")
                                    && r.1 > 62.
                                    && r.1 + r.3 < 647.
                                    && r.0 > 12.
                                    && r.0 + r.2 < 296.
                                {
                                    seen.insert(cmd.clone());
                                }
                            }
                        }
                        for l in all {
                            assert!(
                                seen.contains(&format!("cell:{}:{}", l.c, l.k)),
                                "{kind} missing {l:?}"
                            );
                        }
                    }
                }
                ui.dispatch("back");
                assert_eq!(ui.app.report, "library");
            }
        }
    }

    #[test]
    fn touch_amoled_follows_system_and_keeps_print_data() {
        let mut fonts = render::Fonts::default();
        let mut ui = Native::with_test_school();
        ui.dispatch("rep:class");
        let before = reports::csv(&ui.report());
        for (cmd, system, black) in [
            ("theme:1", false, true),
            ("theme:2", true, true),
            ("", false, false),
            ("", true, true),
            ("theme:0", true, false),
        ] {
            ui.system_dark = system;
            if !cmd.is_empty() {
                ui.dispatch(cmd);
            }
            let image = ui.render(&mut fonts, 390., 844., 1.);
            for (x, y) in [(4, 230), (100, 174)] {
                let offset = (y * 390 + x) * 4;
                assert_eq!(
                    &image.data()[offset..offset + 4] == [0, 0, 0, 255],
                    black,
                    "{cmd} {system} at {x} {y}"
                );
            }
            assert_eq!(reports::csv(&ui.report()), before);
        }
    }

    #[test]
    fn touch_search_uses_descriptions_and_opens_the_selected_timetable() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        let before = ui.snapshot();
        for (query, action, page) in [
            ("جدول المعلّم", "find:teacherweek:2", "week"),
            ("جدول الصف", "find:week:1", "week"),
            ("قيود المادة", "find:subjects:0", "subjects"),
            ("استعادة البيانات", "nav:backup", "backup"),
        ] {
            ui.dispatch("open:search");
            press(&mut ui, &mut fonts, "edit:q");
            ui.finish_edit(Some(query));
            press(&mut ui, &mut fonts, action);
            assert_eq!(ui.app.page, page);
            match action {
                "find:teacherweek:2" => {
                    assert_eq!(ui.app.mode, "teacher");
                    assert_eq!(ui.app.t, 2);
                }
                "find:week:1" => {
                    assert_eq!(ui.app.mode, "class");
                    assert_eq!(ui.app.c, 1);
                }
                "find:subjects:0" => {
                    assert_eq!(ui.app.modal, "subject:0");
                    ui.dispatch("close");
                }
                _ => {}
            }
            assert_eq!(ui.snapshot(), before);
        }
        ui.dispatch("open:search");
        press(&mut ui, &mut fonts, "edit:q");
        ui.finish_edit(Some("tests"));
        ui.render(&mut fonts, 390., 844., 1.);
        assert!(!ui
            .hits
            .iter()
            .any(|(_, cmd)| cmd.starts_with("find:") || cmd.starts_with("nav:")));
    }

    #[test]
    fn touch_backup_keeps_current_school_until_confirmation() {
        let mut fonts = render::Fonts::default();
        let mut ui = Native::with_test_school();
        ui.dispatch("nav:backup");
        let original = ui.snapshot();
        press(&mut ui, &mut fonts, "pickbackup");
        assert!(ui.request_picker && !ui.request_import);
        ui.import("not json");
        assert!(ui.app.modal.is_empty());
        assert_eq!(ui.snapshot(), original);
        let mut changed = ui.app.db.clone();
        changed.school.name = "مدرسة مستعادة".into();
        let incoming = format!("\u{feff}{}", serde_json::to_string(&changed).unwrap());
        ui.import(&incoming);
        assert_eq!(ui.snapshot(), original);
        ui.dispatch("close");
        assert_eq!(ui.snapshot(), original);
        ui.import(&incoming);
        press(&mut ui, &mut fonts, "applyimport");
        assert_eq!(ui.app.a().name, "مدرسة مستعادة");
        assert_eq!(ui.emergency.as_deref(), Some(original.as_str()));
        ui.dispatch("undo");
        assert_eq!(ui.snapshot(), original);
    }

    #[test]
    fn cancelled_or_invalid_file_disarms_a_previous_preview() {
        let mut ui = Native::with_test_school();
        let before = ui.snapshot();
        let mut other = ui.app.db.clone();
        other.school.name = "مدرسة أخرى".into();
        let file = serde_json::to_string(&other).unwrap();
        for cancel in [true, false] {
            ui.import(&file);
            assert_eq!(ui.app.modal, "import");
            if cancel {
                ui.dispatch("close");
            } else {
                ui.import("{");
            }
            assert!(ui.app.import_preview.is_none());
            ui.dispatch("applyimport");
            assert_eq!(ui.snapshot(), before);
            assert!(ui.emergency.is_none());
        }
    }
    #[test]
    fn scroll_and_system_theme_keep_buttons_in_sync() {
        let mut fonts = render::Fonts::default();
        let mut ui = Native::with_test_school();
        ui.dispatch("nav:reports");
        ui.app.db.auto = true;
        let day = ui.render(&mut fonts, 390., 750., 1.);
        ui.system_dark = true;
        let night = ui.render(&mut fonts, 390., 750., 1.);
        assert_ne!(day.data(), night.data());
        ui.drag(0., -146.);
        ui.render(&mut fonts, 390., 750., 1.);
        let r = ui.hits.iter().find(|(_, s)| s == "rep:class").unwrap().0;
        assert!((r.1 - 227.).abs() < 1.);
        ui.tap(r.0 + 40., r.1 + 25.);
        assert_eq!(ui.app.report, "class");
        ui.dispatch("open:look");
        assert_eq!(field(&ui.form, "col2"), Look::preset(true).colors[2]);
    }
    #[test]
    fn real_controls_repair_nine_lost_lessons_and_keep_pins() {
        let mut fonts = render::Fonts::default();
        for method in 0..=2 {
            let mut ui = Native::with_test_school();
            let mut a = School::sample();
            let pin = a.lessons[0];
            assert!(pin.lock);
            // A valid partial week, with a teacher ban and scoped unavailability
            // in slots known to be unused by that teacher in the full week.
            let (t, k) = (0..a.teachers.len())
                .find_map(|t| {
                    (0..a.periods)
                        .find(|&k| !a.lessons.iter().any(|l| l.t == t && l.k == k))
                        .map(|k| (t, k))
                })
                .unwrap();
            a.teachers[t].off.push(k);
            let c = a.lessons[1].c;
            let s = a.lessons[1].s;
            let k = a.lessons[1].k;
            let other = (a.lessons[1].t + 1) % a.teachers.len();
            a.teachers[other].scoped.push((k, Some(c), Some(s)));
            assert!(conflicts(&a, false).is_empty());
            a.lessons.truncate(171);
            ui.app.db.school = a.clone();
            ui.dispatch("nav:distribute");
            press(&mut ui, &mut fonts, &format!("method:{method}"));
            assert_eq!(ui.app.method, method);
            press(&mut ui, &mut fonts, "set:budget:2");
            if method == 0 {
                press(&mut ui, &mut fonts, "checkdist");
                press(&mut ui, &mut fonts, "start");
            } else {
                press(&mut ui, &mut fonts, "open:deep");
                assert_eq!(n(&ui.form, "seconds"), 600);
                press(&mut ui, &mut fonts, "drop:seconds");
                press(&mut ui, &mut fonts, "set:seconds:30");
                press(&mut ui, &mut fonts, "drop:seconds");
                press(&mut ui, &mut fonts, "set:seconds:600");
                press(&mut ui, &mut fonts, "deepsearch");
            }
            assert!(ui.busy(), "{}", ui.toast);
            assert_eq!(ui.app.seconds, 600);
            assert_eq!(ui.app.strategy, [2, 2, 0][method]);
            let mut ticks = 0;
            while ui.busy() && ticks < 1500 {
                ui.tick();
                #[cfg(any(target_os = "android", feature = "host-highs"))]
                if ui.app.quality_mode.is_some() {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                ticks += 1;
            }
            assert_eq!(ui.app.modal, "result");
            let candidate = ui.app.candidate.as_ref().unwrap();
            eprintln!(
                "method {method} from 171 -> {}/{} after {} rounds, {}",
                candidate.lessons.len(),
                candidate.want(),
                ui.app.round,
                ui.app.attempt_progress()
            );
            assert_eq!(ui.app.db.school, a);
            assert_eq!(candidate.lessons.len(), 180);
            assert!(candidate.lessons.contains(&pin));
            assert!(conflicts(candidate, false).is_empty());
            press(&mut ui, &mut fonts, "open:why");
            assert_eq!(shortage(ui.app.review_school()), 0);
            assert_eq!(shortage(ui.app.a()), 9);
            ui.dispatch("back");
            assert_eq!(ui.app.modal, "result");
            press(&mut ui, &mut fonts, "open:changes");
            press(&mut ui, &mut fonts, "apply");
            assert_eq!(ui.app.a().lessons.len(), 180);
            assert_eq!(ui.app.page, "week");
            assert!(ui.dirty());
            let root =
                std::env::temp_dir().join(format!("jadwali-apply-{}-{method}", std::process::id()));
            std::fs::create_dir(&root).unwrap();
            let disk = storage::LocalStore::new(&root);
            disk.save(&ui.snapshot(), ui.emergency.as_deref()).unwrap();
            ui.saved();
            let mut cloned = Native::new(&disk.read().unwrap());
            std::fs::remove_dir_all(root).unwrap();
            assert_eq!(cloned.app.a(), ui.app.a());
            assert!(cloned.app.a().lessons.contains(&pin));
            assert!(cloned.app.db.versions.iter().any(|v| v.school == a));
            cloned.dispatch("rep:allocations");
            assert_eq!(
                cloned.report()[0].rows.last().unwrap().last().unwrap().text,
                "180"
            );
            ui.dispatch("undo");
            assert_eq!(ui.app.db.school, a);
        }
    }
    #[test]
    fn touch_comparison_and_cancel() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        ui.app.db.school = unresolved_slot_competition();
        let old = ui.app.a().clone();
        ui.dispatch("nav:distribute");
        press(&mut ui, &mut fonts, "drop:mode");
        press(&mut ui, &mut fonts, "set:mode:3");
        press(&mut ui, &mut fonts, "open:deep");
        press(&mut ui, &mut fonts, "drop:seconds");
        press(&mut ui, &mut fonts, "set:seconds:600");
        press(&mut ui, &mut fonts, "deepsearch");
        assert_eq!(ui.app.seconds, 1800);
        // Exercise manual stop, independent of a native infeasibility proof.
        #[cfg(feature = "host-highs")]
        {
            ui.app.highs_skipped = Some("اختبار التوقف اليدوي");
        }
        for _ in 0..455 {
            ui.tick();
        }
        assert!(ui.busy());
        assert_eq!(ui.app.round, 455);
        press(&mut ui, &mut fonts, "stop");
        assert!(!ui.busy());
        assert!(ui.app.alternatives.iter().all(Option::is_some));
        let groups = review::profiles(&ui.app);
        assert_eq!(groups.iter().map(Vec::len).sum::<usize>(), 3);
        for group in groups {
            let mode = group[0];
            press(&mut ui, &mut fonts, &format!("profile:{mode}"));
            assert_eq!(ui.app.modal, "changes");
            ui.dispatch("back");
            assert_eq!(ui.app.strategy, mode);
            assert_eq!(shortage(ui.app.candidate.as_ref().unwrap()), 1);
        }
        ui.dispatch("back");
        press(&mut ui, &mut fonts, "open:deep");
        press(&mut ui, &mut fonts, "deepsearch");
        ui.tick();
        press(&mut ui, &mut fonts, "close");
        assert!(!ui.busy() && ui.app.candidate.is_none());
        assert_eq!(ui.app.db.school, old);
    }
    #[test]
    fn touch_pause_and_background_preserve_search() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        ui.app.db.school = unresolved_slot_competition();
        let original = ui.app.a().clone();
        ui.dispatch("nav:distribute");
        for cmd in [
            "set:budget:2",
            "drop:mode",
            "set:mode:1",
            "ready",
            "back",
            "open:deep",
        ] {
            press(&mut ui, &mut fonts, cmd);
        }
        assert_eq!(n(&ui.form, "seconds"), 600);
        assert_eq!(n(&ui.form, "mode"), 1);
        for cmd in [
            "flip:advanced",
            "drop:gaps",
            "set:gaps:3",
            "flip:advanced",
            "deepsearch",
        ] {
            press(&mut ui, &mut fonts, cmd);
        }
        assert!(ui.busy());
        assert_eq!(ui.app.seconds, 600);
        assert_eq!(ui.app.search_weights[1], 3);
        #[cfg(feature = "host-highs")]
        {
            ui.app.highs_skipped = Some("اختبار تبديل النافذة");
        }
        for _ in 0..4 {
            ui.tick();
        }
        press(&mut ui, &mut fonts, "pause");
        assert_eq!(ui.app.modal, "paused");
        assert!(!ui.busy() && ui.app.deadline.is_none());
        let left = ui.app.time_left();
        let best = ui.app.candidate.clone();
        let counts = ui.app.search_counts;
        assert!(left > std::time::Duration::ZERO);
        assert_eq!(best.as_ref().map(shortage), Some(1));
        ui.search_visibility(false);
        std::thread::sleep(std::time::Duration::from_millis(30));
        ui.search_visibility(true);
        ui.tick();
        assert_eq!(ui.app.time_left(), left);
        assert_eq!(ui.app.search_counts, counts);
        assert_eq!(ui.app.candidate, best);
        press(&mut ui, &mut fonts, "resume");
        assert!(ui.busy() && ui.app.time_left() <= left);
        ui.tick();
        assert_eq!(ui.app.round, 5);
        ui.search_visibility(false);
        assert!(ui.busy());
        let remaining = ui.app.time_left();
        ui.search_visibility(false);
        std::thread::sleep(std::time::Duration::from_millis(40));
        assert!(ui.app.time_left() < remaining);
        ui.tick();
        assert_eq!(ui.app.round, 6);
        ui.search_visibility(true);
        assert!(ui.busy() && ui.app.time_left() <= remaining);
        press(&mut ui, &mut fonts, "pause");
        let remaining = ui.app.time_left();
        let best = ui.app.candidate.clone();
        press(&mut ui, &mut fonts, "stop");
        assert_eq!(ui.app.modal, "result");
        assert_eq!(
            ui.app.elapsed,
            std::time::Duration::from_secs(600) - remaining
        );
        assert_eq!(ui.app.candidate, best);
        assert_eq!(ui.app.a(), &original);
    }
    #[test]
    fn touch_review_playback_cancel_and_stale_save() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        ui.dispatch("nav:distribute");
        let original = ui.app.a().clone();
        let mut draft = original.clone();
        draft.lessons.truncate(draft.lessons.len() - 3);
        let mut duplicate = draft.clone();
        duplicate.lessons.reverse();
        ui.app.search_source = Some(original.clone());
        ui.app.alternatives = [
            Some((draft.clone(), false)),
            Some((original.clone(), false)),
            Some((duplicate, false)),
        ];
        ui.app.comparing = true;
        ui.app.finish_search();
        assert_eq!(review::profiles(&ui.app), vec![vec![0, 2], vec![1]]);
        let snapshot = ui.snapshot();
        ui.dispatch("apply");
        assert_eq!(ui.snapshot(), snapshot);
        assert_eq!(ui.app.modal, "result");
        press(&mut ui, &mut fonts, "profile:0");
        assert_eq!(ui.app.candidate.as_ref(), Some(&draft));
        press(&mut ui, &mut fonts, "open:walk");
        press(&mut ui, &mut fonts, "walk:play");
        let due = ui.review_data.as_ref().unwrap().deadline.unwrap();
        assert!(!ui.advance_walk(due - std::time::Duration::from_millis(1)));
        assert!(ui.advance_walk(due));
        assert_eq!(ui.review_data.as_ref().unwrap().index, 1);
        press(&mut ui, &mut fonts, "walk:prev");
        assert!(ui.review_data.as_ref().unwrap().deadline.is_none());
        press(&mut ui, &mut fonts, "walk:play");
        ui.search_visibility(false);
        ui.search_visibility(true);
        assert!(ui.review_data.as_ref().unwrap().deadline.is_none());
        press(&mut ui, &mut fonts, "walk:next");
        press(&mut ui, &mut fonts, "walk:play");
        let end = ui.review_data.as_ref().unwrap().deadline.unwrap();
        assert!(ui.advance_walk(end));
        assert!(ui.review_data.as_ref().unwrap().deadline.is_none());
        assert_eq!(ui.review_data.as_ref().unwrap().index, 2);
        press(&mut ui, &mut fonts, "walk:play");
        assert_eq!(ui.review_data.as_ref().unwrap().index, 0);
        ui.dispatch("back");
        assert_eq!(ui.app.modal, "changes");
        ui.dispatch("back");
        assert_eq!(ui.app.modal, "result");
        assert_eq!(snapshot, ui.snapshot());
        press(&mut ui, &mut fonts, "profile:1");
        assert_eq!(ui.app.candidate.as_ref(), Some(&original));
        ui.app.db.school.teachers[1].name = "اسم بعد البحث".into();
        let saved = ui.snapshot();
        press(&mut ui, &mut fonts, "apply");
        assert!(ui.toast.contains("تغيّرت بيانات المدرسة"));
        assert_eq!(ui.snapshot(), saved);
    }
    #[test]
    fn touch_archived_walkthrough_is_read_only() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        let mut a = ui.app.a().clone();
        a.lessons.truncate(170);
        ui.app.db.versions.push(
            Version {
                school: a,
                title: "أرشيف".into(),
                date: "".into(),
            }
            .into(),
        );
        ui.dispatch("nav:archive");
        let saved = ui.snapshot();
        press(&mut ui, &mut fonts, "open:compare:0");
        press(&mut ui, &mut fonts, "open:walk");
        press(&mut ui, &mut fonts, "walk:next");
        ui.dispatch("back");
        assert_eq!(ui.app.modal, "compare:0");
        ui.render(&mut fonts, 390., 844., 1.);
        assert!(!ui.hits.iter().any(|(_, k)| k == "apply"));
        ui.dispatch("apply");
        ui.dispatch("back");
        assert!(ui.app.modal.is_empty());
        assert!(ui.review_data.is_none());
        assert_eq!(ui.snapshot(), saved);
    }
    #[test]
    fn touch_week_repair_and_compare_use_selected_duration() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        ui.app.db.school = School::sample();
        ui.app.db.school.lessons.truncate(171);
        ui.dispatch("nav:distribute");
        press(&mut ui, &mut fonts, "set:budget:1");
        press(&mut ui, &mut fonts, "comparesearch");
        assert_eq!(n(&ui.form, "mode"), 3);
        assert_eq!(n(&ui.form, "seconds"), 180);
        press(&mut ui, &mut fonts, "back");
        press(&mut ui, &mut fonts, "repairweek");
        assert_eq!(ui.app.modal, "preflight");
        press(&mut ui, &mut fonts, "start");
        assert_eq!(
            (ui.app.method, ui.app.strategy, ui.app.seconds),
            (2, 0, 180)
        );
        assert!(ui.busy());
        press(&mut ui, &mut fonts, "close");
        assert_eq!(ui.app.a().lessons.len(), 171);
    }
    #[test]
    fn single_usable_period_for_two_classes_is_a_preflight_block() {
        let mut a = unresolved_slot_competition();
        a.classes[1].goals[1] = 0;
        assert!(preflight(&a).iter().any(|m| m.contains("العجز حصة واحدة")));
    }
    // Three viable slots for three lessons. Only subject zero needs the
    // same teacher twice in slot zero, beyond the aggregate capacity bound.
    fn unresolved_slot_competition() -> School {
        let mut a = School::sample();
        a.classes.truncate(2);
        a.periods = 3;
        a.days = vec![0];
        a.times.clear();
        for c in &mut a.classes {
            c.goals.fill(0);
            c.goals[0] = 1;
            c.limits = [3; 7];
        }
        a.teachers.truncate(1);
        a.teachers[0].classes = vec![0, 1];
        a.subjects[0].blocked = vec![1, 2];
        a.classes[1].goals[1] = 1;
        a.teachers[0].subjects.push(1);
        a.subjects[1].blocked = vec![0];
        a.lessons = vec![Lesson {
            c: 0,
            s: 0,
            t: 0,
            k: 0,
            lock: false,
        }];
        a.approved = false;
        assert!(a.verify());
        assert!(preflight(&a).is_empty());
        a
    }
    #[test]
    fn touch_proven_deficit_stops_regular_deep_and_comparison_before_search() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        ui.app.db.school = School::sample();
        ui.app.db.school.classes[0].goals[0] += 1;
        ui.dispatch("nav:distribute");
        let original = ui.snapshot();
        for action in ["checkdist", "open:deep", "comparesearch", "repairweek"] {
            press(&mut ui, &mut fonts, action);
            assert_eq!(ui.app.modal, "preflight");
            ui.render(&mut fonts, 390., 882., 1.);
            assert!(!ui
                .hits
                .iter()
                .any(|(_, a)| a == "start" || a == "deepsearch"));
            ui.dispatch("start");
            assert!(!ui.busy());
            assert!(ui.app.deadline.is_none() && ui.app.pending.is_none());
            assert_eq!(ui.app.highs_runs, 0);
            assert_eq!(ui.snapshot(), original);
            ui.dispatch("back");
        }
        // Spare capacity elsewhere cannot absorb the first class's shortfall.
        ui.app.db.school.classes[1].goals[0] -= 1;
        assert_eq!(ui.app.a().want(), ui.app.a().capacity());
        press(&mut ui, &mut fonts, "open:deep");
        assert_eq!(ui.app.modal, "preflight");
        press(&mut ui, &mut fonts, "nav:limits");
        assert_eq!(ui.app.page, "limits");
        ui.app.db.school.classes[0].goals[0] -= 1;
        ui.dispatch("nav:distribute");
        press(&mut ui, &mut fonts, "open:deep");
        assert_eq!(ui.app.modal, "deep");
    }
    #[test]
    fn touch_save_incomplete_result_keeps_approved_week_active_after_reload() {
        let mut ui = Native::with_test_school();
        let mut fonts = render::Fonts::default();
        ui.app.db.school = School::sample();
        let original = ui.app.a().clone();
        assert!(original.approved);
        ui.dispatch("nav:distribute");
        let mut partial = original.clone();
        partial.lessons.pop();
        ui.app.candidate = Some(partial.clone());
        ui.app.modal = "result".into();
        press(&mut ui, &mut fonts, "open:changes");
        press(&mut ui, &mut fonts, "apply");
        assert_eq!(ui.app.a(), &original);
        assert_eq!(ui.app.page, "archive");
        let loaded = Native::new(&ui.snapshot());
        assert_eq!(loaded.app.a(), &original);
        assert_eq!(loaded.app.db.versions.len(), 1);
        partial.approved = false;
        assert_eq!(loaded.app.db.versions[0].school, partial);
        ui.dispatch("undo");
        assert_eq!(ui.app.a(), &original);
        assert!(ui.app.db.versions.is_empty());
    }
    fn unfinished(deep: bool) -> App {
        let mut app = App::default();
        app.go("distribute");
        app.db.school = unresolved_slot_competition();
        app.method = 1;
        app.budget = 2;
        app.modal = if deep { "deep" } else { "preflight" }.into();
        app.act(&Event {
            act: "start".into(),
            form: [
                ("seconds".into(), "600".into()),
                ("depth".into(), "90".into()),
                ("mode".into(), "1".into()),
            ]
            .into(),
            ..Default::default()
        })
        .unwrap();
        app
    }
    #[test]
    fn ten_minutes_incomplete_search_outlives_both_initial_counts() {
        for deep in [false, true] {
            let mut app = unfinished(deep);
            let before = app.db.school.clone();
            #[cfg(feature = "host-highs")]
            {
                app.highs_skipped = Some("اختبار المهلة دون محرك رياضي");
            }
            let limit = if deep { 150 } else { 90 };
            assert_eq!(app.initial_rounds, limit);
            assert_eq!(app.seconds, 600);
            for _ in 0..limit + 4 {
                app.step()
            }
            assert_eq!(app.round, limit + 4);
            assert_eq!(app.modal, "running");
            assert!(
                app.deadline
                    .unwrap()
                    .saturating_duration_since(std::time::Instant::now())
                    .as_secs()
                    > 500
            );
            assert_eq!(app.candidate.as_ref().map(shortage), Some(1));
            assert!(app.search_counts[..3].iter().all(|&v| v > 0));
            assert!(!app.schedule_plan.blocked);
            assert!(app.tree.nodes > 0);
            assert_eq!(app.highs_runs, 0);
            assert!(app.manager.duplicates > 0 && app.manager.unique < app.round);
            assert!(app.manager.widening > 0 && app.manager.walks > 0);
            app.deadline = Some(std::time::Instant::now());
            app.step();
            assert_eq!(app.modal, "result");
            assert_eq!(app.ended_by, "انتهى الوقت المحدد");
            assert_eq!(before, app.db.school);
        }
    }
    #[test]
    #[ignore = "real ten-minute deadline, run explicitly in release mode"]
    fn real_ten_minute_incomplete_run() {
        let start = std::time::Instant::now();
        let mut app = unfinished(true);
        let before = app.db.school.clone();
        #[cfg(feature = "host-highs")]
        {
            app.highs_skipped = Some("اختبار المهلة دون محرك رياضي");
        }
        let mut next = 2;
        while app.modal == "running" {
            app.step();
            let elapsed = start.elapsed().as_secs();
            if elapsed >= next {
                eprintln!(
                    "{elapsed}s, {} attempts, {}, missing {}",
                    app.round,
                    app.attempt_progress(),
                    shortage(app.candidate.as_ref().unwrap())
                );
                next = if next == 2 { 30 } else { next + 30 };
            }
        }
        assert!(start.elapsed().as_secs() >= 600);
        assert_eq!(app.ended_by, "انتهى الوقت المحدد");
        assert_eq!(
            app.round,
            app.search_counts.iter().sum::<usize>() + app.manager.widening + app.manager.walks
        );
        assert!(app.round > 150);
        assert_eq!(shortage(app.candidate.as_ref().unwrap()), 1);
        assert_eq!(before, app.db.school);
    }

    #[test]
    #[cfg(feature = "host-highs")]
    fn unbounded_proof_stops_impossible_week_without_waiting_for_deadline() {
        for compare in [false, true] {
            let mut app = unfinished(true);
            app.comparing = compare;
            let old = app.db.school.clone();
            let limit = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while app.modal == "running" && std::time::Instant::now() < limit {
                app.step();
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            assert!(app.manager.proof);
            assert_eq!(app.modal, "result");
            assert_eq!(app.db.school, old);
            assert_eq!(shortage(app.candidate.as_ref().unwrap()), 1);
            assert!(app.ended_by.contains("يتعذّر"));
        }
    }
    #[test]
    fn manual_stop_and_cancel_keep_active_data() {
        for cmd in ["stop", "close"] {
            let mut a = unfinished(true);
            let old = a.db.school.clone();
            a.step();
            a.act(&Event {
                act: cmd.into(),
                ..Default::default()
            })
            .unwrap();
            assert_eq!(a.modal, if cmd == "stop" { "result" } else { "" });
            assert_eq!(a.candidate.is_some(), cmd == "stop");
            assert_eq!(a.db.school, old);
        }
    }
    #[test]
    fn repair_can_free_a_teacher_in_another_class_without_moving_pins() {
        let mut a = School::sample();
        a.classes.truncate(2);
        a.days = vec![0];
        for c in &mut a.classes {
            c.goals.fill(0);
            c.goals[0] = 1;
            c.limits[0] = 2;
        }
        a.classes[0].goals[1] = 1;
        a.teachers.truncate(2);
        a.teachers[0].subjects = vec![0];
        a.teachers[1].subjects = vec![1];
        a.teachers[0].classes = vec![0, 1];
        a.teachers[1].classes = vec![0];
        let pin = Lesson {
            c: 0,
            t: 1,
            s: 1,
            k: 1,
            lock: true,
        };
        let other = Lesson {
            c: 1,
            t: 0,
            s: 0,
            k: 0,
            lock: false,
        };
        a.lessons = vec![pin, other];
        let mut result = a.clone();
        result.lessons = repair_partial(&a, 13, 0);
        assert!(result.lessons.contains(&pin));
        assert!(result.lessons.contains(&Lesson { k: 1, ..other }));
        assert_eq!(shortage(&result), 0);
        assert!(conflicts(&result, false).is_empty());
        let mut tree = Tree::default();
        for _ in 0..16 {
            if let Some(lessons) = tree.advance(&a, 1) {
                result.lessons = lessons;
                assert!(result.lessons.contains(&pin));
                assert_eq!(shortage(&result), 0);
                assert!(conflicts(&result, false).is_empty());
                return;
            }
        }
        panic!("resumable search lost a branch");
    }
}
