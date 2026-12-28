//! Active search state is private to one run. A full model proof is the only
//! solver status that can end an incomplete run before its deadline.
use super::*;
use std::{
    collections::{HashSet, VecDeque},
    time::Duration,
};
use std::{
    sync::mpsc::{sync_channel, Receiver, SyncSender},
    time::Instant,
};

const WINDOW: usize = 32768;
pub const LNS: usize = 3;
pub const TABU: usize = 4;
pub const NAMES: [&str; 5] = [
    "بناء جديد",
    "سلاسل الإصلاح",
    "إعادة توزيع جزئي",
    "توسيع نطاق البحث",
    "بحث تابو",
];

#[derive(Default)]
struct Feedback {
    attempts: usize,
    useful: usize,
    repeated: usize,
    last: usize,
    cool_until: usize,
}
#[derive(Default)]
pub(crate) struct Portfolio {
    // Recent permutations of the same lesson list have the same key.
    recent: HashSet<(usize, u64)>,
    order: VecDeque<(usize, u64)>,
    stats: [[Feedback; 5]; 3],
    last_gain: [usize; 3],
    last_coverage: [usize; 3],
    last_missing: [Option<usize>; 3],
    pub improved_at: Option<Duration>,
    pub unique: usize,
    pub duplicates: usize,
    pub route: usize,
    pub widening: usize,
    pub walks: usize,
    pub proof: bool,
    pub throttled: bool,
    tabu: [Walk; 3],
    worker: Option<Worker>,
    disabled: bool,
    pub parallel: usize,
}

fn key(ls: &[Lesson]) -> u64 {
    // Sum independent mixed indices for a bounded, order-independent cache.
    // Only used to skip heuristic work; never used for feasibility or proof.
    ls.iter().fold(0u64, |a, l| {
        let mut x = ((((l.c * 112 + l.k) * 70 + l.s) * 300 + l.t) as u64) + 1;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        a.wrapping_add(x ^ (x >> 31))
    })
}
impl Portfolio {
    pub fn idle(&mut self) {
        self.worker = None;
    }
    pub fn active(&self) -> bool {
        self.worker.as_ref().is_some_and(|w| w.busy)
    }
    pub fn request(&mut self, best: &School, seed: u32, level: usize, mode: usize) {
        if self.throttled || self.disabled || self.active() {
            return;
        }
        if self.worker.is_none() {
            if std::thread::available_parallelism().map_or(1, |n| n.get()) < 3 {
                self.disabled = true;
                return;
            }
            self.worker = Worker::start();
            self.disabled = self.worker.is_none();
        }
        if let Some(w) = &mut self.worker {
            if w.last
                .is_some_and(|t| t.elapsed() < Duration::from_millis(90))
            {
                return;
            }
            w.busy = w
                .send
                .try_send((
                    best.clone(),
                    seed.rotate_right(9).wrapping_add(24691).max(1),
                    (level + 2).min(5),
                    mode,
                ))
                .is_ok();
            w.last = Some(Instant::now());
        }
    }
    pub fn poll(&mut self) -> Option<(School, usize)> {
        if self.throttled {
            self.idle();
            return None;
        }
        let w = self.worker.as_mut()?;
        let result = w.recv.try_recv().ok()?;
        w.busy = false;
        self.parallel += 1;
        Some(result)
    }
    pub fn last_initial(&mut self, mode: usize, n: usize) {
        self.last_missing[mode] = Some(n);
    }
    pub fn remember(&mut self, mode: usize, ls: &[Lesson]) -> bool {
        let k = (mode, key(ls));
        if !self.recent.insert(k) {
            self.duplicates += 1;
            return false;
        }
        if self.order.len() >= WINDOW {
            self.recent.remove(&self.order.pop_front().unwrap());
        }
        self.order.push_back(k);
        self.unique += 1;
        true
    }
    pub fn gained(&mut self, mode: usize, missing: usize, pass: usize, elapsed: Duration) {
        if self.last_missing[mode].is_none_or(|n| n > missing) {
            self.last_coverage[mode] = pass;
            self.last_missing[mode] = Some(missing);
            self.tabu[mode] = Walk::default();
        }
        self.last_gain[mode] = pass;
        self.improved_at = Some(elapsed);
    }
    pub fn radius(&self, m: usize, pass: usize) -> usize {
        (pass.saturating_sub(self.last_coverage[m]) / 16).min(5)
    }
    pub fn choose(&mut self, m: usize, pass: usize, base: usize, small: bool) -> usize {
        let stalled = pass.saturating_sub(self.last_gain[m]);
        let uncovered = pass.saturating_sub(self.last_coverage[m]);
        let stats = &self.stats[m];
        if pass < 6 {
            return base;
        }
        // Retry occasional cold strategies, but avoid repeated no-op chains.
        if small && uncovered >= 6 && pass % 6 == 0 && pass >= stats[LNS].cool_until {
            return LNS;
        }
        if uncovered >= 9 && pass % 7 == 2 && pass >= stats[TABU].cool_until {
            return TABU;
        }
        (0..5)
            .filter(|&i| pass >= stats[i].cool_until)
            .max_by_key(|&i| {
                let f = &stats[i];
                let age = pass.saturating_sub(f.last).min(40);
                let progress = 80 * f.useful / (f.attempts + 2);
                let explore = if f.attempts == 0 { 40 } else { 0 };
                let focus = if i >= LNS && (small || stalled >= 8) {
                    6
                } else if i == base {
                    4
                } else {
                    0
                };
                age + progress + explore + focus
            })
            .unwrap_or(0)
    }
    pub fn feedback(&mut self, m: usize, pass: usize, route: usize, new: bool, better: bool) {
        let s = &mut self.stats[m][route];
        s.last = pass;
        s.attempts += 1;
        s.useful += usize::from(better);
        if new {
            s.repeated = 0;
        } else {
            s.repeated += 1;
            if s.repeated >= 2 {
                s.cool_until = pass + (1usize << s.repeated.min(6));
            }
        }
        if s.attempts > 64 {
            s.attempts /= 2;
            s.useful /= 2;
        }
    }
    pub fn walk(
        &mut self,
        best: &School,
        seed: u32,
        mode: usize,
        weights: [usize; 3],
    ) -> Vec<Lesson> {
        self.walks += 1;
        self.tabu[mode].next(best, seed, mode, weights)
    }
}

// Independent diversification, one bounded task in flight. Each run owns
// its channels, so a late response cannot enter another run or change a pin.
struct Worker {
    send: SyncSender<(School, u32, usize, usize)>,
    recv: Receiver<(School, usize)>,
    busy: bool,
    last: Option<Instant>,
}
impl Worker {
    fn start() -> Option<Self> {
        let (send, jobs) = sync_channel::<(School, u32, usize, usize)>(1);
        let (results, recv) = sync_channel(1);
        std::thread::Builder::new()
            .name("jadwali-diversify".into())
            .spawn(move || {
                while let Ok((mut board, seed, level, mode)) = jobs.recv() {
                    board.lessons = neighbourhood(&board, seed, level, mode);
                    board.approved = false;
                    if results.send((board, mode)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            send,
            recv,
            busy: false,
            last: None,
        })
    }
}

// Start with the affected class, qualified teachers and occupied windows.
// Expand into other sections, then release up to 70% of unpinned lessons.
pub(crate) fn neighbourhood(a: &School, mut seed: u32, level: usize, mode: usize) -> Vec<Lesson> {
    let needs = deficits(a);
    if needs.is_empty() {
        return a.lessons.clone();
    }
    let (c, s, _) = needs[rand(&mut seed) as usize % needs.len()];
    let ts = a.qualifies(c, s);
    let slots: HashSet<_> = a
        .days
        .iter()
        .flat_map(|&d| (0..a.period_limit(c, d)).map(move |p| d * 16 + p))
        .filter(|&k| {
            !a.subjects[s].forbidden(c, k / 16, k % 16)
                && ts.iter().any(|&t| a.teachers[t].available(c, s, k))
                && !a.at(c, k).is_some_and(|l| l.lock)
        })
        .collect();
    let related: HashSet<_> = a
        .lessons
        .iter()
        .filter(|l| ts.contains(&l.t) && slots.contains(&l.k))
        .map(|l| l.c)
        .collect();
    let freed = [6, 12, 22, 36, 52, 70][level.min(5)];
    let mut draft = a.clone();
    draft.lessons.retain(|l| {
        if l.lock {
            return true;
        }
        let hot = (l.c == c || ts.contains(&l.t)) && slots.contains(&l.k);
        let pct = if hot {
            (freed * 3).min(95)
        } else if related.contains(&l.c) || l.c == c {
            freed
        } else {
            freed * level.min(5) / 5
        };
        rand(&mut seed) % 100 >= pct as u32
    });
    // Retain legal untouched placements as a seed. The original pins remain hard.
    draft.lessons = attempt(&draft, seed.max(1), 0, true);
    if shortage(&draft) > 0 && conflicts(&draft, false).is_empty() {
        return repair_chain(&draft, seed, mode, 6 + level.min(5));
    }
    draft.lessons
}

#[derive(Default)]
struct Walk {
    cursor: Option<Vec<Lesson>>,
    tabu: VecDeque<u64>,
    moves: usize,
}
impl Walk {
    fn next(
        &mut self,
        best: &School,
        mut seed: u32,
        mode: usize,
        weights: [usize; 3],
    ) -> Vec<Lesson> {
        let mut base = best.clone();
        if let Some(ls) = self.cursor.take() {
            base.lessons = ls;
        }
        let current = key(&base.lessons);
        let floor = shortage(best);
        let mut chosen = None;
        let mut score = (usize::MAX, u64::MAX);
        // Admit a worse intermediate state, never a broken assignment. Only
        // the outer incumbent may be saved. A new coverage record overrides tabu.
        for _ in 0..4 {
            let mut probe = base.clone();
            let needs = deficits(&base);
            if needs.is_empty() {
                break;
            }
            let (c, s, _) = needs[rand(&mut seed) as usize % needs.len()];
            let teachers = base.qualifies(c, s);
            let mut choices: Vec<_> = base
                .lessons
                .iter()
                .enumerate()
                .filter(|(_, l)| !l.lock && (l.c == c || teachers.contains(&l.t)))
                .map(|(i, _)| i)
                .collect();
            shuffle(&mut choices, &mut seed);
            if choices.is_empty() {
                break;
            }
            let remove = 1 + (rand(&mut seed) as usize % 3);
            choices.truncate(remove);
            choices.sort_unstable();
            for &i in choices.iter().rev() {
                probe.lessons.swap_remove(i);
            }
            probe.lessons = repair_chain(&probe, rand(&mut seed), mode, 4);
            let id = key(&probe.lessons);
            if id == current
                || (self.tabu.contains(&id) && shortage(&probe) >= floor)
                || !conflicts(&probe, false).is_empty()
            {
                continue;
            }
            let value = preference_score(&probe, best, mode, weights);
            if value < score && value.0 <= floor + 3 {
                score = value;
                chosen = Some(probe.lessons);
                if score.0 < floor {
                    break;
                }
            }
        }
        if let Some(next) = chosen {
            self.tabu.push_back(current);
            if self.tabu.len() > 12 {
                self.tabu.pop_front();
            }
            self.moves += 1;
            if self.moves % 24 != 0 {
                self.cursor = Some(next.clone());
            }
            next
        } else {
            self.cursor = None;
            best.lessons.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permutations_cool_down_and_priorities_are_independent() {
        let mut p = Portfolio::default();
        let mut a = School::sample();
        assert!(p.remember(0, &a.lessons));
        a.lessons.reverse();
        assert!(!p.remember(0, &a.lessons));
        assert!(p.remember(1, &a.lessons));
        assert_eq!((p.unique, p.duplicates), (2, 1));
        assert_eq!(p.choose(0, 12, 1, true), LNS);
        p.feedback(0, 10, LNS, false, false);
        p.feedback(0, 11, LNS, false, false);
        assert_ne!(p.choose(0, 12, 1, true), LNS);
        assert_eq!(p.choose(1, 12, 1, true), LNS);
        assert_eq!(p.radius(0, 96), 5);
        p.gained(0, 1, 96, Duration::from_secs(3));
        assert_eq!(p.radius(0, 97), 0);
    }
    #[test]
    fn parallel_attempts_preserve_locks_and_thermal_pause_discards_jobs() {
        let mut a = School::sample();
        let pin = a.lessons[0];
        a.lessons.truncate(173);
        let mut p = Portfolio {
            worker: Worker::start(),
            ..Portfolio::default()
        };
        p.request(&a, 9123, 4, 0);
        assert!(p.active());
        let (b, m) = p
            .worker
            .as_ref()
            .unwrap()
            .recv
            .recv_timeout(Duration::from_secs(10))
            .unwrap();
        assert_eq!(m, 0);
        assert!(b.lessons.contains(&pin));
        assert!(conflicts(&b, false).is_empty());
        p.throttled = true;
        assert!(p.poll().is_none());
        assert!(!p.active());
        p.request(&a, 1, 1, 0);
        assert!(!p.active());
    }
}
