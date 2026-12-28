//! A second ordering for the very symmetric MIP produced by parallel sections.
//! It changes only how the exact same alternatives reach the solver.
use super::*;

/// Only when every teaching period is needed does an at-most-one occupancy
/// become an equality. Count actual period domains, not the school's longest day.
pub(super) fn full_week(a: &School, c: usize) -> bool {
    let wanted: usize = a.classes[c].goals.iter().sum();
    wanted > 0 && wanted == a.days.iter().map(|&d| a.period_limit(c, d)).sum::<usize>()
}

/// Emit subject/day and weekly rows together, followed by the class and
/// teacher collision rows, then grouped teacher limits (as in the Dart solver).
/// The first column mentioning a cell gives its insertion order.
pub(super) fn grouped_key(
    key: &Key,
    idx: &[i32],
    teacher_rank: &[usize],
) -> (usize, usize, usize, usize) {
    use Key::*;
    let first = idx[0] as usize;
    let last = idx[idx.len() - 1] as usize;
    match *key {
        Day(..) => (0, last, 0, 0),
        Early(..) => (0, last, 1, 0),
        Need(..) => (0, last, 2, 0),
        Retained => (1, 0, 0, 0),
        Class(..) => (2, first, 0, 0),
        Teacher(..) => (3, first, 0, 0),
        ClassDay(..) => (4, first, 0, 0),
        Week(t) => (5, teacher_rank[t], 0, 0),
        Daily(t, d) => (5, teacher_rank[t], d + 1, 0),
        Chain(t, d, start) => (5, teacher_rank[t], d + 1, start + 1),
    }
}

pub(super) struct Order {
    pub classes: Vec<usize>,
    pub subjects: Vec<usize>,
    pub teacher_rank: Vec<usize>,
}
impl Order {
    pub fn new(a: &School, grouped: bool) -> Self {
        let mut classes: Vec<_> = (0..a.classes.len()).collect();
        let mut subjects: Vec<_> = (0..a.subjects.len()).collect();
        let mut teacher_rank: Vec<_> = (0..a.teachers.len()).collect();
        if grouped {
            // Keep the grade order of the school, putting parallel sections
            // next to each other. Names never determine eligibility or IDs.
            let mut grades = BTreeMap::new();
            let rank: Vec<_> = a
                .classes
                .iter()
                .map(|cl| {
                    let name = cl.name.split('·').next().unwrap_or_default().trim();
                    let next = grades.len();
                    *grades.entry((&cl.stage, name)).or_insert(next)
                })
                .collect();
            classes.sort_by_key(|&c| (rank[c], &a.classes[c].name));
            subjects.sort_by_key(|&s| &a.subjects[s].name);
            let mut teachers = teacher_rank.clone();
            teachers.sort_by_key(|&t| &a.teachers[t].name);
            for (rank, t) in teachers.into_iter().enumerate() {
                teacher_rank[t] = rank;
            }
        }
        Self {
            classes,
            subjects,
            teacher_rank,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_week_uses_the_class_calendar_and_the_special_sunday() {
        let mut a = School::sample();
        a.periods = 7;
        a.classes[5].limits[0] = 7;
        a.classes[5].goals[0] += 1;
        assert!(full_week(&a, 5));
        assert!(full_week(&a, 0));
        a.classes[0].goals[0] -= 1;
        assert!(!full_week(&a, 0));
        a.classes[0].limits[1] = 5;
        assert!(full_week(&a, 0));
        a.classes[0].flexible[1] = true;
        assert!(!full_week(&a, 0));
    }

    #[test]
    fn grouped_and_retry_keep_pin_and_allow_a_partly_filled_class() {
        let mut a = School::sample();
        a.days = vec![0];
        a.periods = 2;
        a.times.clear();
        a.classes.truncate(2);
        a.teachers.truncate(2);
        for (c, cl) in a.classes.iter_mut().enumerate() {
            cl.name = format!("Grade · {}", 2 - c);
            cl.goals.fill(0);
            cl.goals[1] = 2 - c;
            cl.limits.fill(2);
        }
        for t in &mut a.teachers {
            t.subjects = vec![1];
            t.classes.clear();
            t.restricted = false;
            t.allowed.clear();
            t.all_grades.clear();
            t.off.clear();
            t.scoped.clear();
        }
        let pin = Lesson {
            c: 1,
            s: 1,
            t: 0,
            k: 1,
            lock: true,
        };
        a.lessons = vec![pin];
        a.teachers[1].off = vec![0];
        let mut wrong_hint = pin;
        wrong_hint.k = 0;
        wrong_hint.lock = false;
        for goal in [Goal::Feasible { max_changes: None }, Goal::Retry] {
            let solved = Job::launch(a.clone(), vec![wrong_hint], 2000, goal, 30000)
                .unwrap()
                .wait()
                .unwrap();
            assert_eq!(solved.lessons.len(), 3);
            assert!(solved.lessons.contains(&pin));
            assert!(solved.at(1, 0).is_none());
            assert!(conflicts(&solved, false).is_empty());
            assert_eq!(shortage(&solved), 0);
        }
        a.teachers[1].off.push(1);
        assert!(Job::start(a, 2000, 0).unwrap().wait().is_none());
    }
}
