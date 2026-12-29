use serde::{Deserialize, Serialize};
use std::collections::HashSet;
pub const DAYS: [&str; 7] = [
    "الأحد",
    "الاثنين",
    "الثلاثاء",
    "الأربعاء",
    "الخميس",
    "الجمعة",
    "السبت",
];
pub const NUM: [&str; 12] = [
    "الأولى",
    "الثانية",
    "الثالثة",
    "الرابعة",
    "الخامسة",
    "السادسة",
    "السابعة",
    "الثامنة",
    "التاسعة",
    "العاشرة",
    "الحادية عشرة",
    "الثانية عشرة",
];
pub const ICONS: [&str; 12] = [
    "book-open",
    "calculator",
    "languages",
    "flask-conical",
    "book-marked",
    "globe",
    "palette",
    "volleyball",
    "monitor",
    "music",
    "pencil-ruler",
    "leaf",
];
pub fn stamp(m: usize) -> String {
    format!("{:02}:{:02}", m / 60 % 24, m % 60)
}
pub fn integer_time(v: &str) -> Option<usize> {
    let (h, m) = v.split_once(':')?;
    let (a, b) = (h.parse::<usize>().ok()?, m.get(..2)?.parse::<usize>().ok()?);
    (a < 24 && b < 60).then_some(a * 60 + b)
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Class {
    #[serde(default)]
    pub stage: String,
    pub name: String,
    pub limits: [usize; 7],
    /// Distinguish deliberate day-by-day settings from legacy school-wide defaults.
    #[serde(default)]
    pub explicit_limits: bool,
    /// Old Flutter records with no explicit override limit the number of
    /// lessons, without requiring that they occupy the first periods.
    #[serde(default)]
    pub flexible: [bool; 7],
    pub goals: Vec<usize>,
    pub caps: Vec<usize>,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Subject {
    #[serde(default)]
    pub tint: Option<u32>,
    pub name: String,
    pub icon: usize,
    pub cap: usize,
    pub blocked: Vec<usize>,
    /// Each entry is a period, optional section and optional weekday.
    /// Rules with neither scope stay in blocked for old backup compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bans: Vec<SubjectBan>,
    /// An exception to a broader ban is always one (period, class, weekday).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exceptions: Vec<(usize, usize, usize)>,
    #[serde(default)]
    pub code: String,
    #[serde(alias = "early", deserialize_with = "morning_level")]
    pub morning: usize,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Teacher {
    #[serde(default)]
    pub code: String,
    /// An explicit "all grades" grant follows future grades for this subject only.
    #[serde(default)]
    pub all_grades: Vec<usize>,
    pub name: String,
    pub subjects: Vec<usize>,
    pub classes: Vec<usize>,
    #[serde(default)]
    pub restricted: bool,
    pub allowed: Vec<(usize, usize)>,
    pub load: usize,
    pub max: usize,
    pub chain: usize,
    pub off: Vec<usize>,
    pub scoped: Vec<(usize, Option<usize>, Option<usize>)>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Lesson {
    pub c: usize,
    pub s: usize,
    pub t: usize,
    pub k: usize,
    pub lock: bool,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct School {
    pub name: String,
    pub year: String,
    pub director: String,
    pub city: String,
    pub start: usize,
    pub length: usize,
    pub pause: usize,
    pub after: usize,
    pub periods: usize,
    pub days: Vec<usize>,
    pub times: Vec<(usize, usize)>,
    pub classes: Vec<Class>,
    pub subjects: Vec<Subject>,
    pub teachers: Vec<Teacher>,
    pub lessons: Vec<Lesson>,
    pub approved: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Version {
    pub title: String,
    pub date: String,
    pub school: School,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Store {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_stage: Option<crate::stages::Stage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grade_templates: Vec<crate::stages::TemplateChange>,
    #[serde(default)]
    pub report: crate::reports::Options,
    pub format: String,
    pub school: School,
    // Immutable snapshots are shared by undo/redo and navigation.
    pub versions: Vec<std::sync::Arc<Version>>,
    pub dark: bool,
    pub hue: usize,
    pub large: bool,
    pub sample: bool,
    #[serde(default = "default_shortcuts")]
    pub shortcuts: Vec<usize>,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default = "normal_weight")]
    pub font_weight: usize,
    #[serde(default = "default_scale")]
    pub scale: usize,
    #[serde(default)]
    pub auto: bool,
    #[serde(default)]
    pub no_stats: bool,
    #[serde(default)]
    pub still: bool,
    #[serde(default = "default_weights")]
    pub weights: [usize; 3],
    #[serde(default)]
    pub studio: [Option<Look>; 2],
    #[serde(default)]
    pub compact: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Look {
    pub colors: [String; 9],
    pub radius: usize,
    pub spacing: usize,
    pub shadow: usize,
}
impl Look {
    pub fn preset(dark: bool) -> Self {
        let colors = if dark {
            [
                "#000000", "#ffbd8b", "#000000", "#151517", "#f5f5f7", "#b2b2ba", "#323236",
                "#ffbd8b", "#35271c",
            ]
        } else {
            [
                "#000000", "#27272b", "#f6f6f7", "#ffffff", "#19191c", "#666770", "#e5e5e9",
                "#27272b", "#f4e8de",
            ]
        };
        Self {
            colors: colors.map(str::to_owned),
            radius: 22,
            spacing: 14,
            shadow: 5,
        }
    }
    pub fn valid(&self) -> bool {
        self.radius <= 32
            && (6..=24).contains(&self.spacing)
            && self.shadow <= 18
            && self.colors.iter().all(|s| {
                s.len() == 7
                    && s.starts_with('#')
                    && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            })
    }
}
fn default_weights() -> [usize; 3] {
    [2; 3]
}
fn normal_weight() -> usize {
    1
}
pub(crate) fn default_scale() -> usize {
    90
}
fn default_shortcuts() -> Vec<usize> {
    vec![16, 7, 10, 9]
}
impl Default for Store {
    fn default() -> Self {
        Self {
            format: "jadwali_rust_1".into(),
            selected_stage: None,
            grade_templates: vec![],
            report: Default::default(),
            school: School::empty(),
            versions: vec![],
            dark: false,
            hue: 0,
            large: false,
            sample: false,
            shortcuts: default_shortcuts(),
            collapsed: false,
            scale: default_scale(),
            font_weight: normal_weight(),
            auto: false,
            no_stats: false,
            still: false,
            weights: default_weights(),
            studio: Default::default(),
            compact: false,
        }
    }
}
pub type SubjectBan = (usize, Option<usize>, Option<usize>);
impl Subject {
    pub fn forbidden(&self, c: usize, d: usize, p: usize) -> bool {
        self.covered(c, d, p) && !self.exceptions.contains(&(p, c, d))
    }
    fn covered(&self, c: usize, d: usize, p: usize) -> bool {
        self.blocked.contains(&p)
            || self.bans.iter().any(|&(q, cl, day)| {
                q == p && cl.is_none_or(|v| v == c) && day.is_none_or(|v| v == d)
            })
    }
    pub(crate) fn lift(&mut self, c: usize, d: usize, p: usize) -> bool {
        if !self.forbidden(c, d, p) {
            return false;
        }
        self.bans.retain(|&rule| rule != (p, Some(c), Some(d)));
        if self.covered(c, d, p) {
            self.exceptions.push((p, c, d));
        }
        true
    }
    pub(crate) fn prune_exceptions(&mut self) {
        let old = std::mem::take(&mut self.exceptions);
        self.exceptions = old
            .into_iter()
            .filter(|&(p, c, d)| self.covered(c, d, p))
            .collect();
    }
    pub(crate) fn reapply(&mut self, rule: SubjectBan) {
        let (p, c, d) = rule;
        self.exceptions
            .retain(|&(q, i, j)| q != p || c.is_some_and(|v| v != i) || d.is_some_and(|v| v != j));
    }
    pub fn selected(&self, ban: SubjectBan) -> bool {
        if ban.1.is_none() && ban.2.is_none() {
            self.blocked.contains(&ban.0)
        } else {
            self.bans.contains(&ban)
        }
    }
}
impl Teacher {
    pub fn qualified(&self, c: usize, s: usize) -> bool {
        self.subjects.contains(&s)
            && if self.all_grades.contains(&s) {
                true
            } else if self.restricted || !self.allowed.is_empty() || !self.all_grades.is_empty() {
                self.allowed.contains(&(c, s))
            } else {
                self.classes.is_empty() || self.classes.contains(&c)
            }
    }
    pub fn available(&self, c: usize, s: usize, k: usize) -> bool {
        !self.off.contains(&k)
            && !self.scoped.iter().any(|&(slot, cl, sub)| {
                slot == k && cl.is_none_or(|x| x == c) && sub.is_none_or(|x| x == s)
            })
    }
}
// The 0.2 backup used a single flag. Preserve the off/on values as
// flexible/medium, and keep high priority distinct on subsequent saves.
fn morning_level<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<usize, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Level {
        Legacy(bool),
        Current(usize),
    }
    Ok(match Level::deserialize(deserializer)? {
        Level::Legacy(value) => 1 + usize::from(value),
        Level::Current(value) => value,
    })
}
impl Class {
    pub fn sixth_grade(&self) -> bool {
        let grade = self.name.split(['·', '/']).next().unwrap_or_default();
        let grade = crate::review::normalize(grade).replace('ـ', "");
        grade.contains("سادس")
            || matches!(
                grade.trim_start_matches("الصف ").split_whitespace().next(),
                Some("6" | "٦" | "sixth")
            )
            || matches!(grade.as_str(), "grade 6" | "grade6")
    }
}
impl School {
    pub fn empty() -> Self {
        Self {
            name: "مدرستي".into(),
            year: "2026-2027".into(),
            city: String::new(),
            director: String::new(),
            start: 480,
            length: 45,
            pause: 15,
            after: 3,
            periods: 6,
            days: (0..5).collect(),
            times: vec![],
            classes: vec![],
            subjects: vec![],
            teachers: vec![],
            lessons: vec![],
            approved: false,
        }
    }
    // The official sample has a seventh lesson slot. Preserve the blank row
    // on printed timetables even when demand keeps it out of the search.
    #[cfg(not(target_os = "android"))]
    pub fn demo() -> Self {
        let mut a = Self::sample();
        a.periods = 7;
        a.times.push((755, 795));
        a.classes[5].limits[0] = 7;
        a
    }
    #[cfg(not(target_os = "android"))]
    pub fn sample() -> Self {
        let mut a = Self::empty();
        a.name = "مدرسة النور النموذجية".into();
        a.city = "بغداد".into();
        a.times = vec![
            (480, 525),
            (530, 570),
            (575, 610),
            (620, 660),
            (665, 705),
            (710, 750),
        ];
        let names = [
            "اللغة العربية",
            "الرياضيات",
            "اللغة الإنجليزية",
            "العلوم",
            "التربية الإسلامية",
            "الاجتماعيات",
            "التربية الفنية",
            "التربية الرياضية",
            "الحاسوب",
        ];
        let goals = vec![7, 6, 4, 4, 3, 2, 1, 2, 1];
        for (i, n) in names.iter().enumerate() {
            a.subjects.push(Subject {
                tint: None,
                name: n.to_string(),
                icon: i,
                blocked: vec![],
                exceptions: vec![],
                bans: vec![],
                cap: if i < 2 { 2 } else { 1 },
                morning: if i < 2 { 2 } else { 1 },
                code: String::new(),
            });
        }
        for n in ["الأول", "الثاني", "الثالث", "الرابع", "الخامس", "السادس"]
        {
            a.classes.push(Class {
                stage: "الابتدائية".into(),
                name: format!("{n} الابتدائي / أ"),
                limits: [6; 7],
                explicit_limits: false,
                flexible: [false; 7],
                goals: goals.clone(),
                caps: vec![0; 9],
            })
        }
        for (i, n) in [
            "سارة أحمد",
            "علي حسن",
            "مريم خالد",
            "حسين فاضل",
            "أحمد جاسم",
            "زينب كريم",
            "نور عباس",
            "كريم سعد",
            "هدى قاسم",
            "فاطمة عادل",
            "عمر سليم",
            "رنا مازن",
        ]
        .iter()
        .enumerate()
        {
            let s = if i < 9 { i } else { i - 9 };
            a.teachers.push(Teacher {
                code: String::new(),
                all_grades: vec![],
                name: n.to_string(),
                subjects: vec![s],
                classes: if s < 3 {
                    if i < 9 {
                        vec![0, 1, 2]
                    } else {
                        vec![3, 4, 5]
                    }
                } else {
                    vec![]
                },
                restricted: false,
                allowed: vec![],
                load: if s < 2 || s == 3 { 24 } else { 18 },
                max: 6,
                chain: 6,
                off: vec![],
                scoped: vec![],
            });
        }
        // Secondary qualifications make substitution planning useful in the demo.
        a.teachers[6].subjects.insert(0, 0);
        a.teachers[8].subjects.insert(0, 2);
        let grid = [
            [1, 0, 4, 3, 2, 7],
            [0, 2, 1, 0, 6, 3],
            [2, 1, 3, 4, 5, 0],
            [3, 0, 8, 1, 7, 4],
            [0, 5, 1, 0, 2, 1],
        ];
        for c in 0..6 {
            for d in 0..5 {
                for p in 0..6 {
                    let s = grid[d][(p + c) % 6];
                    let t = if s < 3 && c >= 3 { 9 + s } else { s };
                    a.lessons.push(Lesson {
                        c,
                        s,
                        t,
                        k: d * 16 + p,
                        lock: c == 0 && p == 0 && d == 0,
                    })
                }
            }
        }
        a.approved = true;
        a
    }
    /// Grow the school clock without increasing any other class's daily quota.
    pub fn ensure_periods(&mut self, count: usize) -> Result<(), String> {
        if count > 12 {
            return Err("الحد الأقصى ١٢ حصة يوميًا".into());
        }
        while self.periods < count {
            let (start, end) = if self.times.is_empty() {
                self.time(self.periods)
            } else {
                let prev = self.time(self.periods - 1);
                let start = prev.1
                    + if self.after == self.periods {
                        self.pause
                    } else {
                        0
                    };
                (start, start + prev.1 - prev.0)
            };
            if start >= end || end >= 1440 {
                return Err("وقت الحصص الإضافية يتجاوز نهاية اليوم. راجع توقيت الدوام.".into());
            }
            if !self.times.is_empty() {
                self.times.push((start, end));
            }
            self.periods += 1;
        }
        Ok(())
    }
    pub fn time(&self, p: usize) -> (usize, usize) {
        if let Some(&r) = self.times.get(p) {
            return r;
        }
        let m = self.start
            + p * self.length
            + if self.after > 0 && p >= self.after {
                self.pause
            } else {
                0
            };
        (m, m + self.length)
    }
    pub fn grade_groups(&self) -> Vec<(&str, Vec<usize>)> {
        let mut groups: Vec<(&str, Vec<usize>)> = Vec::new();
        for (c, class) in self.classes.iter().enumerate() {
            let name = crate::reports::grade(&class.name).0;
            if let Some((_, members)) = groups
                .iter_mut()
                .find(|g| g.0 == name && self.classes[g.1[0]].stage == class.stage)
            {
                members.push(c)
            } else {
                groups.push((name, vec![c]))
            }
        }
        groups
    }
    pub fn grade_label(&self, id: usize) -> String {
        let class = &self.classes[id];
        let grade = crate::reports::grade(&class.name).0;
        if self.classes.iter().any(|other| {
            other.stage != class.stage && crate::reports::grade(&other.name).0 == grade
        }) {
            let stage = if class.stage.trim().is_empty() {
                "دون مرحلة"
            } else {
                &class.stage
            };
            format!("{grade} · {stage}")
        } else {
            grade.to_owned()
        }
    }
    pub fn want(&self) -> usize {
        self.classes.iter().flat_map(|c| c.goals.iter()).sum()
    }
    pub fn section_capacity(&self, c: usize) -> usize {
        self.days.iter().map(|&d| self.cap(c, d)).sum()
    }
    pub fn capacity(&self) -> usize {
        (0..self.classes.len())
            .map(|c| self.section_capacity(c))
            .sum()
    }
    /// Weekly limits and the usable timeslot range are shared by manual
    /// placement, all schedulers, the preflight, and both timetable views.
    /// Older primary-school backups may repeat the school's longest day
    /// for every grade. User-entered limits always take precedence.
    pub fn configured_limit(&self, c: usize, d: usize) -> usize {
        let cl = &self.classes[c];
        if cl.explicit_limits {
            return self.periods.min(cl.limits[d]);
        }
        let n = self.periods.min(7).min(cl.limits[d]);
        if n < 7 || (d == 0 && cl.sixth_grade()) {
            return n;
        }
        if cl.stage.is_empty() || cl.stage.contains("ابتدائ") || cl.name.contains("ابتدائ")
        {
            6
        } else {
            n
        }
    }
    pub fn cap(&self, c: usize, d: usize) -> usize {
        let cl = &self.classes[c];
        let n = self.configured_limit(c, d);
        if !cl.explicit_limits && n == 7 && d == 0 && cl.sixth_grade() {
            let ordinary: usize = self.days.iter().map(|&j| cl.limits[j].min(6)).sum();
            if cl.goals.iter().sum::<usize>() <= ordinary {
                return 6;
            }
        }
        n
    }
    pub fn period_limit(&self, c: usize, d: usize) -> usize {
        let cl = &self.classes[c];
        // A legacy count-only limit can be met later in the day. It can
        // never open seventh period when the configured limit is six.
        if !cl.explicit_limits && cl.flexible[d] && cl.limits[d] < 6 {
            self.periods.min(6)
        } else {
            self.cap(c, d)
        }
    }
    pub fn class_periods(&self, c: usize) -> usize {
        if c >= self.classes.len() {
            return 0;
        }
        self.days
            .iter()
            .map(|&d| self.period_limit(c, d))
            .max()
            .unwrap_or(0)
    }
    pub fn outside_hours(&self, l: &Lesson) -> bool {
        l.k % 16 >= self.period_limit(l.c, l.k / 16)
    }
    pub fn outside_count(&self) -> usize {
        self.lessons
            .iter()
            .filter(|l| self.outside_hours(l))
            .count()
    }
    pub fn qualifies(&self, c: usize, s: usize) -> Vec<usize> {
        self.teachers
            .iter()
            .enumerate()
            .filter(|(_, t)| t.qualified(c, s))
            .map(|(i, _)| i)
            .collect()
    }
    pub fn open_days(&self, c: usize, s: usize) -> Vec<usize> {
        self.open_for(c, s, &self.qualifies(c, s))
    }
    fn open_for(&self, c: usize, s: usize, ts: &[usize]) -> Vec<usize> {
        self.days
            .iter()
            .copied()
            .filter(|&d| {
                // A longer day in a different section cannot make a teacher
                // available here. A school closure is not teacher leave.
                let periods = self.period_limit(c, d);
                periods == 0
                    || ts.is_empty()
                    || ts.iter().any(|&t| {
                        (0..periods).any(|p| self.teachers[t].available(c, s, d * 16 + p))
                    })
            })
            .collect()
    }
    pub fn late_repeat(&self, c: usize, s: usize) -> bool {
        self.late_if(c, s, || self.open_days(c, s).len() == self.days.len())
    }
    fn late_if(&self, c: usize, s: usize, all: impl FnOnce() -> bool) -> bool {
        let cl = &self.classes[c];
        let sub = &self.subjects[s];
        let configured = if cl.caps[s] == 0 { sub.cap } else { cl.caps[s] };
        configured == 1
            && cl.goals[s] > self.days.len()
            && self.periods >= 6
            && !self
                .days
                .iter()
                .any(|&d| cl.flexible[d] && cl.limits[d] < 6)
            && all()
            && self
                .days
                .iter()
                .any(|&d| (0..5.min(self.cap(c, d))).any(|p| !sub.forbidden(c, d, p)))
            && self
                .days
                .iter()
                .any(|&d| (5..=6).any(|p| self.cap(c, d) > p && !sub.forbidden(c, d, p)))
    }
    pub fn rule(&self, c: usize, s: usize) -> (usize, Vec<usize>) {
        let (cap, days, _) = self.rule_for(c, s, &self.qualifies(c, s));
        (cap, days)
    }
    pub(crate) fn rule_for(&self, c: usize, s: usize, ts: &[usize]) -> (usize, Vec<usize>, bool) {
        let g = self.classes[c].goals[s];
        let open = if g > 1 {
            self.open_for(c, s, ts)
        } else {
            vec![]
        };
        let late = self.late_if(c, s, || open.len() == self.days.len());
        let l = self.classes[c].caps[s];
        let cap = if open.len() < self.days.len() && g > 1 {
            g
        } else if late {
            2
        } else if l > 0 {
            l
        } else {
            self.subjects[s].cap
        };
        // Only a teacher's entire day off relaxes the repeat limit. A
        // subject-wide day ban suppresses compulsory coverage on that day.
        let required = if g >= 5 {
            open.into_iter()
                .filter(|&d| {
                    (0..self.period_limit(c, d)).any(|p| !self.subjects[s].forbidden(c, d, p))
                })
                .collect()
        } else {
            vec![]
        };
        (cap, required, late)
    }
    pub fn verify(&self) -> bool {
        let (nc, ns, nt) = (self.classes.len(), self.subjects.len(), self.teachers.len());
        let slot = |k: usize| k / 16 < 7 && k % 16 < 12;
        !self.name.trim().is_empty()
            && self.name.len() <= 600
            && nc <= 90
            && ns <= 70
            && nt <= 300
            && self.start < 1440
            && self.length > 0
            && self.length <= 180
            && self.pause <= 120
            && self.after <= 12
            && (1..=12).contains(&self.periods)
            && !self.days.is_empty()
            && self.days.len() <= 7
            && self.days.iter().all(|d| *d < 7)
            && self.days.iter().collect::<HashSet<_>>().len() == self.days.len()
            && (self.times.is_empty() || self.times.len() == self.periods)
            && self.times.iter().all(|&(x, y)| x < y && y < 1440)
            && self.times.windows(2).all(|w| w[0].1 <= w[1].0)
            && self.classes.iter().all(|c| {
                c.limits.iter().all(|&n| n <= 12)
                    && c.goals.len() == ns
                    && c.caps.len() == ns
                    && c.caps.iter().all(|&n| n <= 12)
                    && c.goals.iter().all(|&n| n <= 84)
            })
            && self.subjects.iter().all(|s| {
                s.tint.is_none_or(|c| c <= 0xffffff)
                    && s.icon < ICONS.len()
                    && (1..=3).contains(&s.morning)
                    && (1..=12).contains(&s.cap)
                    && s.blocked.iter().all(|&p| p < 12)
                    && s.exceptions.len() <= nc * 7 * 12
                    && s.exceptions
                        .iter()
                        .all(|&(p, c, d)| p < 12 && c < nc && d < 7 && s.covered(c, d, p))
                    && s.bans.len() <= (nc + 1) * 8 * 12
                    && s.bans.iter().all(|&(p, c, d)| {
                        p < 12
                            && (c.is_some() || d.is_some())
                            && c.is_none_or(|v| v < nc)
                            && d.is_none_or(|v| v < 7)
                    })
            })
            && self.teachers.iter().all(|t| {
                t.load <= 84
                    && t.max <= 12
                    && t.chain <= 12
                    && t.classes.iter().all(|&c| c < nc)
                    && t.subjects.iter().all(|&s| s < ns)
                    && t.off.iter().all(|&k| slot(k))
                    && t.all_grades.iter().all(|s| t.subjects.contains(s))
                    && t.allowed.iter().all(|&(c, s)| c < nc && s < ns)
                    && t.scoped.iter().all(|&(k, c, s)| {
                        slot(k) && c.is_none_or(|i| i < nc) && s.is_none_or(|i| i < ns)
                    })
            })
            && self.lessons.len() <= nc * 84
            && self.lessons.iter().all(|l| {
                l.c < nc
                    && l.s < ns
                    && l.t < nt
                    && slot(l.k)
                    && self.days.contains(&(l.k / 16))
                    && l.k % 16 < self.periods
            })
            && self
                .lessons
                .iter()
                .map(|l| (l.c, l.k))
                .collect::<HashSet<_>>()
                .len()
                == self.lessons.len()
    }
    pub fn count(&self, c: usize, s: usize) -> usize {
        self.lessons.iter().filter(|l| l.c == c && l.s == s).count()
    }
    pub fn at(&self, c: usize, k: usize) -> Option<Lesson> {
        self.lessons.iter().copied().find(|l| l.c == c && l.k == k)
    }
    pub fn remove(&mut self, kind: &str, id: usize) -> Result<(), String> {
        if self.lessons.iter().any(|l| {
            l.lock
                && match kind {
                    "teacher" => l.t == id,
                    "subject" => l.s == id,
                    _ => l.c == id,
                }
        }) {
            return Err("حرّر الحصص المثبّتة المرتبطة بهذا العنصر أولًا.".into());
        }
        let sub = kind == "subject";
        let reindex = |v: &mut Vec<usize>| {
            v.retain(|&x| x != id);
            for x in v {
                if *x > id {
                    *x -= 1
                }
            }
        };
        match kind {
            "teacher" => {
                self.teachers.remove(id);
            }
            "subject" | "class" => {
                if sub {
                    self.subjects.remove(id);
                    for c in &mut self.classes {
                        c.goals.remove(id);
                        c.caps.remove(id);
                    }
                } else {
                    self.classes.remove(id);
                    for subject in &mut self.subjects {
                        subject.exceptions.retain_mut(|(_, c, _)| {
                            if *c == id {
                                return false;
                            }
                            if *c > id {
                                *c -= 1;
                            }
                            true
                        });
                        subject.bans.retain_mut(|(_, c, _)| {
                            if let Some(i) = c {
                                if *i == id {
                                    return false;
                                }
                                if *i > id {
                                    *i -= 1;
                                }
                            }
                            true
                        })
                    }
                }
                for t in &mut self.teachers {
                    if !t.allowed.is_empty() || (!sub && t.classes.as_slice() == [id]) {
                        t.restricted = true;
                    }
                    if sub {
                        reindex(&mut t.all_grades);
                        reindex(&mut t.subjects)
                    } else {
                        reindex(&mut t.classes)
                    }
                    t.allowed.retain_mut(|(c, s)| {
                        let x = if sub { s } else { c };
                        if *x == id {
                            return false;
                        }
                        if *x > id {
                            *x -= 1
                        }
                        true
                    });
                    t.scoped.retain_mut(|(_, c, s)| {
                        let x = if sub { s } else { c };
                        if let Some(k) = x {
                            if *k == id {
                                return false;
                            }
                            if *k > id {
                                *k -= 1
                            }
                        }
                        true
                    });
                }
            }
            _ => return Err("عنصر غير معروف".into()),
        }
        self.lessons.retain_mut(|l| {
            let x = match kind {
                "teacher" => &mut l.t,
                "subject" => &mut l.s,
                _ => &mut l.c,
            };
            if *x == id {
                return false;
            }
            if *x > id {
                *x -= 1
            }
            true
        });
        Ok(())
    }
}
