//! Test smaller and narrower changes first. Each proposal requires a verified complete week.
//! Simulate on a clone. Review of explicit changes and a second approval precede saving.
use crate::{model::*, solver::*};
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum Rule {
    Exception(usize, usize, usize, usize),
    Subject(usize, usize),
    ScopedSubject(usize, SubjectBan),
    Teacher(usize, usize),
    Scoped(usize, (usize, Option<usize>, Option<usize>)),
    Pin(Lesson),
    Repeat(usize, usize, usize),
    Chain(usize, usize),
}
impl Rule {
    fn relax(self, a: &mut School) -> String {
        match self {
            Self::Exception(s, c, d, p) => {
                a.subjects[s].lift(c, d, p);
                format!(
                    "استثناء {} لشعبة {} يوم {} في الحصة {} فقط.",
                    a.subjects[s].name, a.classes[c].name, DAYS[d], NUM[p]
                )
            }
            Self::Subject(s, p) => {
                a.subjects[s].blocked.retain(|&n| n != p);
                a.subjects[s].prune_exceptions();
                format!("السماح بمادة {} في الحصة {}.", a.subjects[s].name, NUM[p])
            }
            Self::ScopedSubject(s, ban @ (p, c, d)) => {
                a.subjects[s].bans.retain(|&b| b != ban);
                a.subjects[s].prune_exceptions();
                format!(
                    "السماح بمادة {} في الحصة {} · {} · {}.",
                    a.subjects[s].name,
                    NUM[p],
                    c.map_or("جميع الصفوف", |i| a.classes[i].name.as_str()),
                    d.map_or("جميع الأيام", |i| DAYS[i])
                )
            }
            Self::Teacher(t, k) => {
                a.teachers[t].off.retain(|&n| n != k);
                format!(
                    "إتاحة {} يوم {} في الحصة {}.",
                    a.teachers[t].name,
                    DAYS[k / 16],
                    NUM[k % 16]
                )
            }
            Self::Scoped(t, (k, c, s)) => {
                a.teachers[t].scoped.retain(|&z| z != (k, c, s));
                format!(
                    "إتاحة {} يوم {} في الحصة {} · {} · {}.",
                    a.teachers[t].name,
                    DAYS[k / 16],
                    NUM[k % 16],
                    c.map_or("جميع الشعب", |c| a.classes[c].name.as_str()),
                    s.map_or("جميع المواد", |s| a.subjects[s].name.as_str())
                )
            }
            Self::Repeat(c, s, cap) => {
                a.classes[c].caps[s] = cap;
                format!(
                    "السماح بتكرار {} حتى {} في اليوم لشعبة {} فقط.",
                    a.subjects[s].name, cap, a.classes[c].name
                )
            }
            Self::Chain(t, n) => {
                a.teachers[t].chain = n;
                format!(
                    "رفع حد الحصص المتتالية للمعلّم {} إلى {}.",
                    a.teachers[t].name, n
                )
            }
            Self::Pin(l) => {
                for z in &mut a.lessons {
                    if *z == l {
                        z.lock = false
                    }
                }
                format!(
                    "فك تثبيت {} لشعبة {} يوم {} في الحصة {}.",
                    a.subjects[l.s].name,
                    a.classes[l.c].name,
                    DAYS[l.k / 16],
                    NUM[l.k % 16]
                )
            }
        }
    }
}
#[derive(Default)]
pub struct Trial {
    choices: Vec<(Rule, Option<Rule>)>,
    pub suggestions: Vec<String>,
    pub answer: Option<School>,
    pub approved: bool,
    pub before: usize,
    pub released: Vec<Lesson>,
}
impl Trial {
    pub fn new(a: &School) -> Self {
        let mut rules = Vec::new();
        for (s, sub) in a.subjects.iter().enumerate() {
            rules.extend(sub.bans.iter().map(|&b| Rule::ScopedSubject(s, b)));
            rules.extend(sub.blocked.iter().map(|&p| Rule::Subject(s, p)))
        }
        for (t, teacher) in a.teachers.iter().enumerate() {
            rules.extend(teacher.off.iter().map(|&k| Rule::Teacher(t, k)));
            rules.extend(teacher.scoped.iter().map(|&r| Rule::Scoped(t, r)));
        }
        rules.extend(a.lessons.iter().filter(|l| l.lock).copied().map(Rule::Pin));
        let needs = deficits(a);
        let mut focus = vec![];
        for &(c, s, _) in &needs {
            let ts = a.qualifies(c, s);
            for &d in &a.days {
                for p in 0..a.period_limit(c, d) {
                    let k = d * 16 + p;
                    if a.subjects[s].forbidden(c, d, p)
                        && a.at(c, k).is_none()
                        && ts.iter().any(|&t| a.teachers[t].available(c, s, k))
                    {
                        focus.push(Rule::Exception(s, c, d, p));
                    }
                }
            }
            let (max, _) = a.rule(c, s);
            if max < a.classes[c].goals[s] && max < 3 {
                focus.push(Rule::Repeat(c, s, max + 1));
            }
            for &t in &ts {
                let n = a.teachers[t].chain;
                if n > 0 && n < a.periods {
                    focus.push(Rule::Chain(t, n + 1));
                }
            }
        }
        rules.sort_by_key(|rule| {
            !needs.iter().any(|&(c, s, _)| match *rule {
                Rule::Exception(id, cl, _, _) => s == id && c == cl,
                Rule::Subject(id, _) => s == id,
                Rule::ScopedSubject(id, (_, cl, _)) => s == id && cl.is_none_or(|k| k == c),
                Rule::Teacher(t, _) | Rule::Scoped(t, _) => a.teachers[t].qualified(c, s),
                Rule::Pin(l) => l.c == c || a.teachers[l.t].qualified(c, s),
                _ => false,
            })
        });
        if shortage(a) > 0 {
            rules.splice(0..0, focus);
        }
        let mut uniq = std::collections::HashSet::new();
        rules.retain(|r| uniq.insert(*r));
        let cost = |r: &Rule| match r {
            Rule::Exception(..)
            | Rule::ScopedSubject(_, (_, Some(_), Some(_)))
            | Rule::Scoped(_, (_, Some(_), Some(_))) => 1,
            Rule::Teacher(..) | Rule::Scoped(..) | Rule::Repeat(..) => 2,
            Rule::ScopedSubject(..) | Rule::Chain(..) => 3,
            Rule::Subject(..) => 4,
            Rule::Pin(..) => 5,
        };
        rules.truncate(128);
        rules.sort_by_key(cost);
        let mut choices = rules.iter().map(|&r| (r, None)).collect::<Vec<_>>();
        // Enumerate pairs diagonally: no first rule monopolizes the budget.
        for j in 1..rules.len() {
            for i in 0..j {
                if choices.len() < 384 {
                    choices.push((rules[i], Some(rules[j])));
                }
            }
            if choices.len() == 384 {
                break;
            }
        }
        choices.sort_by_key(|(x, y)| (y.is_some(), cost(x) + y.as_ref().map_or(0, cost)));
        Self {
            choices,
            before: shortage(a),
            ..Default::default()
        }
    }
    pub fn len(&self) -> usize {
        self.choices.len()
    }
    pub fn step(&mut self, base: &School, i: usize) -> bool {
        let Some(&(first, other)) = self.choices.get(i) else {
            return false;
        };
        let mut trial = base.clone();
        let mut notes = vec![first.relax(&mut trial)];
        if let Some(second) = other {
            notes.push(second.relax(&mut trial))
        }
        if trial.want() == 0
            || !conflicts(&trial, true).is_empty()
            || (shortage(&trial) > 0 && !preflight(&trial).is_empty())
        {
            return false;
        }
        let released: Vec<_> = base
            .lessons
            .iter()
            .filter(|l| l.lock && !trial.lessons.contains(l))
            .copied()
            .collect();
        if !conflicts(&trial, false).is_empty() {
            trial.lessons.retain(|l| l.lock);
        }
        if !trial.lessons.is_empty() {
            trial.lessons = repair_chain(&trial, 919 + i as u32, 0, 10);
        }
        if shortage(&trial) > 0 || !conflicts(&trial, false).is_empty() {
            trial.lessons = attempt(&trial, 919 + i as u32, 1, true);
        }
        if shortage(&trial) == 0 && conflicts(&trial, false).is_empty() {
            if !trial.verify()
                || base
                    .lessons
                    .iter()
                    .any(|l| l.lock && !released.contains(l) && !trial.lessons.contains(l))
            {
                return false;
            }
            self.released = released;
            self.answer = Some(trial);
            self.suggestions = notes;
            true
        } else {
            false
        }
    }
}
#[test]
fn temporary_only() {
    let mut a = School::sample();
    a.subjects[1].blocked.push(0);
    let before = a.clone();
    assert!(!conflicts(&a, true).is_empty());
    let mut trial = Trial::new(&a);
    assert!(trial.step(&a, 0));
    assert_eq!(trial.suggestions.len(), 1);
    assert_eq!(before, a);
}
