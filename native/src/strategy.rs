//! Dispatch decisions shared by Android and the host parity tests.
//! See UnifiedScheduleService.generate and _completeWithChains, v1.31.16.
use crate::*;
pub(crate) const NEARBY_MOVES: usize = 6;
#[derive(Default)]
pub(crate) struct Plan {
    pub nearby: Option<Tree>,
    pub nearby_elapsed: std::time::Duration,
    pub nearby_limit: std::time::Duration,
    pub complete: bool,
    #[cfg(any(target_os = "android", feature = "host-highs", test))]
    pub substantial: bool,
    #[cfg(any(target_os = "android", feature = "host-highs", test))]
    pub nearly_complete: bool,
    pub blocked: bool,
}
impl Plan {
    pub fn new(a: &School, seconds: usize) -> Self {
        Self::prepare(a, seconds, false)
    }
    // The caller checked these exact constraints and locks in the same event.
    pub(super) fn prepare(a: &School, seconds: usize, checked: bool) -> Self {
        let want = a.want();
        let submitted = a.lessons.len();
        let complete =
            want > 0 && submitted == want && shortage(a) == 0 && conflicts(a, false).is_empty();
        let blocked = !complete && (want == 0 || (!checked && !preflight(a).is_empty()));
        let nearly_complete = want > 0 && submitted * 4 >= want * 3;

        Self {
            blocked,
            complete,
            #[cfg(any(target_os = "android", feature = "host-highs", test))]
            substantial: want > 0 && submitted * 2 >= want,
            #[cfg(any(target_os = "android", feature = "host-highs", test))]
            nearly_complete,
            nearby: (nearly_complete && !blocked && !complete).then(|| Tree::nearby(NEARBY_MOVES)),
            nearby_limit: std::time::Duration::from_millis((seconds as u64 * 500).min(4000)),
            ..Default::default()
        }
    }
    pub fn near_active(&self) -> bool {
        self.nearby.as_ref().is_some_and(|t| !t.done) && self.nearby_elapsed < self.nearby_limit
    }
    pub fn chains_first(deep: bool, has_draft: bool, pass: usize) -> bool {
        deep && has_draft && pass < 2
    }
    #[cfg(any(target_os = "android", feature = "host-highs", test))]
    pub fn feasibility_ms(
        &self,
        left: u128,
        pass: usize,
        deep: bool,
        has_draft: bool,
    ) -> Option<i32> {
        if self.complete
            || self.blocked
            || self.near_active()
            || Self::chains_first(deep, has_draft, pass)
            || (!self.substantial && pass == 0)
        {
            return None;
        }
        let ms = (left / 5).min(4000);
        (ms >= 250).then_some(ms as i32)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(any(target_os = "android", feature = "host-highs"))]
    fn live_solver_dispatch_matches_the_thresholds() {
        // The same unlocked 180-lesson fixture as examples/compare.rs
        // and bench/dispatch.dart. Check the first route before refinement.
        let mut demo = School::sample();
        demo.lessons.clear();
        for i in 0..30 {
            let candidate = attempt(&demo, 4321 + i * 719, 1, true);
            if candidate.len() == demo.want() {
                demo.lessons = candidate;
                break;
            }
        }
        assert_eq!(demo.lessons.len(), 180);
        assert!(conflicts(&demo, false).is_empty());
        for (saved, deep, expected) in [
            (0, false, 0),
            (89, false, 0),
            (90, false, 1),
            (90, true, 0),
            (134, false, 1),
            (135, false, 0),
            (171, false, 0),
            (171, true, 0),
            (180, false, 0),
        ] {
            let mut app = App::default();
            app.go("distribute");
            app.db.school = demo.clone();
            app.db.school.lessons.truncate(saved);
            app.db.school.approved = false;
            app.method = 1;
            app.modal = if deep { "deep" } else { "preflight" }.into();
            app.act(&Event {
                act: "start".into(),
                form: [("mode".into(), "0".into()), ("depth".into(), "54".into())].into(),
                ..Default::default()
            })
            .unwrap();
            app.step();
            assert_eq!(app.highs_runs, expected, "{saved} deep={deep}");
            if saved == 180 {
                assert_eq!(app.search_counts, [0; 4]);
            }
            if saved < 90 {
                assert_eq!(app.search_counts[0], 1);
            }
            if saved == 135 || (saved == 171 && !deep) {
                assert!(app.schedule_plan.nearby.as_ref().unwrap().nodes > 0);
            }
            if saved == 171 && deep {
                assert_eq!(app.search_counts[1], 1);
            }
            let first = if saved == 180 {
                "already_valid"
            } else if app.highs_runs > 0 {
                "highs"
            } else if app
                .schedule_plan
                .nearby
                .as_ref()
                .is_some_and(|t| t.nodes > 0)
            {
                "constraint_search"
            } else if deep {
                "deep_chain"
            } else {
                "builder"
            };
            let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
            while app.needs_more_search()
                && app.modal == "running"
                && std::time::Instant::now() < until
            {
                app.step();
            }
            let chosen = app.candidate.as_ref().unwrap();
            assert_eq!(shortage(chosen), 0);
            assert!(conflicts(chosen, false).is_empty());
            eprintln!(
                "ROUTE {}",
                serde_json::json!({"saved":saved,"deep":deep,"first":first,"count":chosen.lessons.len(),"valid":true,"highsVersion":highs::version()})
            );
            assert_eq!(app.db.school.lessons.len(), saved);
            app.finish_search();
        }
    }
    #[test]
    fn route_uses_draft_coverage_and_reserved_time() {
        for saved in [0, 1, 89, 90, 134, 135, 171, 179, 180] {
            let mut a = School::sample();
            a.lessons.truncate(saved);
            let mut p = Plan::new(&a, 600);
            assert!(!p.blocked);
            assert_eq!(p.substantial, saved >= 90);
            assert_eq!(p.near_active(), (135..180).contains(&saved));
            assert_eq!(p.nearly_complete, saved >= 135);
            assert_eq!(
                p.feasibility_ms(30000, 0, false, false).is_some(),
                (90..135).contains(&saved)
            );
            if saved == 180 {
                assert!(p.complete);
                assert_eq!(p.feasibility_ms(30000, 2, false, false), None);
                continue;
            }
            p.nearby_elapsed = p.nearby_limit;
            assert_eq!(p.feasibility_ms(30000, 1, true, true), None);
            assert_eq!(p.feasibility_ms(30000, 2, true, true), Some(4000));
            assert_eq!(p.feasibility_ms(1249, 2, false, false), None);
            assert_eq!(p.feasibility_ms(1250, 2, false, false), Some(250));
        }
        let mut a = School::sample();
        a.classes[0].goals[0] += 1;
        assert_eq!(
            Plan::new(&a, 600).feasibility_ms(600000, 20, true, true),
            None
        );
    }
}

#[cfg(any(target_os = "android", feature = "host-highs"))]
impl App {
    pub(crate) fn begin_quality(&mut self, mode: usize) -> bool {
        if self.page == "whatif" || self.schedule_plan.blocked {
            return false;
        }
        let source = self
            .pending
            .as_ref()
            .map(|s| &s.school)
            .unwrap_or(&self.db.school);
        let current = if self.comparing {
            self.alternatives[mode].as_ref().map(|v| &v.0)
        } else {
            self.candidate.as_ref()
        };
        let Some(best) = current else {
            return false;
        };
        if shortage(best) > 0
            || (mode == 2 && indicators(best)[0] == 0)
            || (mode == 0
                && source.lessons.len() == best.lessons.len()
                && source.lessons.iter().all(|l| best.lessons.contains(l)))
        {
            return false;
        }
        let left = self.time_left();
        let elapsed = self.quality_start.saturating_sub(left).as_millis();
        let budget: u128 = if self.deep { 60000 } else { 8000 };
        let spare = budget
            .saturating_sub(elapsed)
            .min(left.as_millis())
            .min(4000);
        if spare < 250 {
            return false;
        }
        let cp = mode == 2 && !self.manager.throttled && !self.boost.quality;
        self.boost.quality = cp;
        self.native_job = if cp {
            highs::Job::optimize_cp(
                source.clone(),
                best.lessons.clone(),
                (spare * 4 / 5) as i32,
                mode,
                self.search_weights,
            )
        } else {
            highs::Job::launch(
                source.clone(),
                best.lessons.clone(),
                spare as i32,
                highs::Goal::Improve(mode, self.search_weights),
                3000,
            )
        };
        if self.native_job.is_some() {
            if cp {
                self.cp_runs += 1;
            } else {
                self.highs_runs += 1;
            }
            self.quality_mode = Some(mode);
            true
        } else {
            false
        }
    }
    pub(crate) fn poll_quality(&mut self, mode: usize) {
        if let Some(job) = &self.native_job {
            let Some(result) = job.poll() else {
                return;
            };
            let cp = job.is_cp();
            self.native_job = None;
            if let Ok(sol) = result {
                let src = self
                    .pending
                    .as_ref()
                    .map(|s| &s.school)
                    .unwrap_or(&self.db.school);
                let score = |a: &School| preference_score(a, src, mode, self.search_weights);
                let current = if self.comparing {
                    self.alternatives[mode].as_ref().map(|v| &v.0)
                } else {
                    self.candidate.as_ref()
                };
                if cp {
                    self.cp_complete = true;
                } else {
                    self.highs_complete = true;
                }
                if current.is_some_and(|best| {
                    let new_score = score(&sol);
                    let old_score = score(best);
                    if mode != 2 {
                        return new_score < old_score;
                    }
                    // Fairness is a tie-break, never exchange more gaps for a nicer distribution.
                    if indicators(&sol)[0] > indicators(best)[0] {
                        return false;
                    }
                    let concentration = |a: &School| {
                        let mut last = vec![0usize; a.teachers.len()];
                        for l in &a.lessons {
                            if l.k % 16 + 1 == a.period_limit(l.c, l.k / 16) {
                                last[l.t] += 1;
                            }
                        }
                        (0..a.teachers.len())
                            .map(|t| 2 * gaps(a, t).pow(2) + last[t].pow(2))
                            .sum::<usize>()
                    };
                    new_score < old_score
                        || (new_score == old_score && concentration(&sol) < concentration(best))
                }) {
                    if self.comparing {
                        self.alternatives[mode] = Some((sol, true));
                    } else {
                        self.score = score(&sol);
                        self.candidate = Some(sol);
                        self.native_won = true;
                    }
                }
            }
            if cp && self.begin_quality(mode) {
                return;
            }
        } else if self.begin_quality(mode) {
            return;
        }
        self.quality_mode = None;
        if self.refinement >= self.checks * (if self.comparing { 3 } else { 1 }) {
            self.finish_search();
        }
    }
}
