use jadwali::{model::*, solver::*};
#[test]
fn demo() {
    let a = School::sample();
    assert!(a.verify());
    assert_eq!(a.want(), 180);
    assert!(
        conflicts(&a, false).is_empty(),
        "{:?}",
        conflicts(&a, false)
    );
    assert!(preflight(&a).is_empty());
}
#[test]
fn search_demo() {
    let mut a = School::sample();
    a.lessons.retain(|l| l.lock);
    let mut best = 0;
    for seed in 1..=16 {
        let mut b = a.clone();
        b.lessons = attempt(&a, seed, 1, true);
        assert!(
            conflicts(&b, false).is_empty(),
            "{:?}",
            conflicts(&b, false)
        );
        assert!(b.lessons.contains(&a.lessons[0]));
        best = best.max(b.lessons.len())
    }
    assert_eq!(best, 180);
}
#[test]
fn blocked_day() {
    let mut a = School::sample();
    a.classes.truncate(1);
    a.classes[0].goals = vec![0; 9];
    a.classes[0].goals[1] = 5;
    a.subjects[1].cap = 1;
    a.lessons.clear();
    a.teachers[1].off = vec![32];
    assert_eq!(a.rule(0, 1).0, 1);
    a.teachers[1].off = (32..38).collect();
    assert_eq!(a.rule(0, 1).0, 5);
    a.lessons = attempt(&a, 123, 1, true);
    assert_eq!(a.lessons.len(), 5);
    assert!(!a.lessons.iter().any(|l| l.k / 16 == 2));
    assert!(conflicts(&a, false).is_empty());
    a.teachers[10].classes.push(0);
    assert_eq!(a.rule(0, 1).0, 1);
    a.teachers[10].classes.pop();
    a.teachers[1].off.clear();
    assert_eq!(a.rule(0, 1).0, 1);
}
#[test]
fn edits_and_locks() {
    let mut a = School::sample();
    assert!(check_change(&a, &[(0, 0)], &[]).is_err());
    assert!(a.remove("class", 0).is_err());
    assert!(a.remove("teacher", 1).is_err());
    assert!(a.remove("subject", 1).is_err());
    let mut l = a.at(0, 1).unwrap();
    assert!(check_change(&a, &[(0, 1)], &[l]).is_ok());
    l.t = 1;
    assert!(check_change(&a, &[(0, 1)], &[l]).is_err());
    a.subjects[0].blocked.push(1);
    assert!(!conflicts(&a, false).is_empty());
    a.subjects[0].blocked.clear();
    a.remove("subject", 4).unwrap();
    assert!(a.verify());
    assert!(conflicts(&a, false).is_empty());
}
#[test]
fn impossible_capacity_is_reported() {
    let mut a = School::sample();
    a.classes[0].goals[0] = 20;
    assert!(!preflight(&a).is_empty());
    assert_eq!(shortage(&a), 13);
    a.teachers[1].off.push(0);
    assert!(!conflicts(&a, true).is_empty());
}
#[test]
fn blocked_day_is_scoped_to_one_class_and_reversible() {
    let mut a = School::sample();
    a.subjects[1].cap = 1;
    // Isolate the scoped exemption from the automatic sixth-period exception.
    a.subjects[1].blocked.push(5);
    a.teachers[1].scoped = (16..22).map(|k| (k, Some(0), Some(1))).collect();
    assert_eq!(a.rule(0, 1), (6, vec![0, 2, 3, 4]));
    assert_eq!(a.rule(1, 1), (1, vec![0, 1, 2, 3, 4]));
    assert_eq!(a.rule(0, 0), (2, vec![0, 1, 2, 3, 4]));
    a.teachers[1].scoped.pop();
    assert_eq!(a.rule(0, 1), (1, vec![0, 1, 2, 3, 4]));
}
#[test]
fn exception_requires_a_late_period() {
    let mut a = School::sample();
    a.subjects[1].cap = 1;
    a.lessons.clear();
    assert_eq!(a.rule(0, 1).0, 2);
    let mut l = Lesson {
        c: 0,
        t: 1,
        s: 1,
        k: 0,
        lock: false,
    };
    a.lessons.push(l);
    l.k = 1;
    a.lessons.push(l);
    assert!(!conflicts(&a, false).is_empty());
    a.lessons[1].k = 5;
    assert!(conflicts(&a, false).is_empty());
}
#[test]
fn simultaneous_shortage_and_sixth_grade_sunday() {
    let mut a = School::sample();
    a.times.clear();
    a.periods = 7;
    a.classes[5].limits[0] = 7;
    assert_eq!(a.cap(5, 0), 6);
    a.classes[5].goals[0] += 1;
    assert_eq!(a.cap(5, 0), 7);
    let mut a = School::sample();
    a.lessons.clear();
    for t in &mut a.teachers[5..] {
        t.off.push(0)
    }
    let p = jadwali::capacity::inspect(&a);
    assert!(p.iter().any(|s| s.contains("الوقت نفسه")));
}
#[test]
fn reducing_gaps_retains_day_and_lock() {
    let mut a = School::sample();
    let before = (0..a.teachers.len()).map(|i| gaps(&a, i)).sum::<usize>();
    let old = a.lessons.clone();
    a.lessons = compact_day(&a);
    let after = (0..a.teachers.len()).map(|i| gaps(&a, i)).sum::<usize>();
    assert!(after <= before);
    assert!(conflicts(&a, false).is_empty());
    assert_eq!(old.len(), a.lessons.len());
    assert!(a.lessons.contains(&old[0]));
}

#[test]
fn component_exchange_keeps_pins_and_matches_reference_scores() {
    let mut seed = School::sample();
    seed.lessons.clear();
    let mut a = seed.clone();
    a.lessons = attempt(&seed, 4321, 1, true);
    assert_eq!(a.lessons.len(), 180);
    a.lessons = compact_day(&a);
    let before = preference_score(&a, &seed, 2, [2; 3]);
    let mut batched = a.clone();
    improve_range(&mut a, &seed, 2, [2; 3], 0, 3000);
    for start in (0..3000).step_by(200) {
        improve_range(&mut batched, &seed, 2, [2; 3], start, start + 200);
    }
    finish_gaps(&mut a, &seed, [2; 3]);
    finish_gaps(&mut batched, &seed, [2; 3]);
    assert_eq!(batched, a);
    assert_eq!(shortage(&a), 0);
    assert!(conflicts(&a, false).is_empty());
    let scores = [0, 1, 2].map(|mode| preference_score(&a, &seed, mode, [2; 3]).1);
    assert_eq!(
        scores,
        [180002412, 45280, 95652],
        "compare with reference in bench/results.jsonl"
    );
    assert!(preference_score(&a, &seed, 2, [2; 3]) < before);
    let mut pinned = School::sample();
    let original = pinned.clone();
    improve_range(&mut pinned, &original, 1, [2; 3], 0, 200);
    assert!(original
        .lessons
        .iter()
        .filter(|l| l.lock)
        .all(|l| pinned.lessons.contains(l)));
    assert!(conflicts(&pinned, false).is_empty());
}
#[test]
fn removing_last_restricted_section_does_not_authorize_every_other_section() {
    let mut school = School::sample();
    school.lessons.clear();
    school.teachers[0].allowed = vec![(0, 0)];
    school.remove("class", 0).unwrap();
    assert!(!school.teachers[0].qualified(0, 0));
}

#[test]
fn forbidden_first_period_regression() {
    let mut input = School::sample();
    input.lessons.clear();
    input.subjects[3].blocked = vec![0];
    let mut v = input.clone();
    v.lessons = attempt(&input, 4321, 1, true);
    v.lessons = compact_day(&v);
    for start in (0..3000).step_by(200) {
        improve_range(&mut v, &input, 2, [2; 3], start, start + 200)
    }
    finish_gaps(&mut v, &input, [2; 3]);
    assert_eq!(v.lessons.len(), 180);
    assert_eq!(shortage(&v), 0);
    assert!(v.lessons.iter().all(|l| l.s != 3 || l.k % 16 != 0));
    assert!(conflicts(&v, false).is_empty());
    assert_eq!((0..v.teachers.len()).map(|t| gaps(&v, t)).sum::<usize>(), 9);
}

#[test]
fn every_engine_enforces_subject_and_teacher_bans_and_pinned_time() {
    let mut a = School::empty();
    a.periods = 3;
    a.subjects.push(Subject {
        name: "رياضيات".into(),
        icon: 1,
        tint: None,
        cap: 1,
        morning: 1,
        code: String::new(),
        exceptions: vec![],
        bans: vec![(1, Some(0), Some(1))],
        blocked: vec![0],
    });
    a.classes.push(Class {
        stage: String::new(),
        name: "الأول".into(),
        limits: [3; 7],
        explicit_limits: true,
        flexible: [false; 7],
        goals: vec![5],
        caps: vec![1],
    });
    a.teachers.push(Teacher {
        code: String::new(),
        all_grades: vec![],
        name: "علي".into(),
        subjects: vec![0],
        classes: vec![0],
        allowed: vec![],
        restricted: false,
        load: 5,
        chain: 2,
        max: 2,
        off: vec![2],
        scoped: (32..35).map(|k| (k, Some(0), Some(0))).collect(),
    });
    let pin = Lesson {
        c: 0,
        s: 0,
        t: 0,
        k: 1,
        lock: true,
    };
    a.lessons.push(pin);
    assert!(a.verify() && preflight(&a).is_empty());
    assert_eq!(a.rule(0, 0), (5, vec![0, 1, 3, 4]));
    let check = |name: &str, lessons: Vec<Lesson>| {
        let mut result = a.clone();
        result.lessons = lessons;
        assert_eq!(result.lessons.len(), 5, "{name}");
        assert!(result.lessons.contains(&pin));
        assert!(result
            .lessons
            .iter()
            .all(|l| l.k != 2 && l.k != 17 && l.k % 16 != 0 && l.k / 16 != 2));
        for day in [0, 1, 3, 4] {
            let count = result.lessons.iter().filter(|l| l.k / 16 == day).count();
            assert!((1..=2).contains(&count), "{name}, day {day}");
        }
        assert!(conflicts(&result, false).is_empty(), "{name}");
    };
    for mode in 0..3 {
        check("construct", attempt(&a, 131, mode, true));
        let mut partial = a.clone();
        for seed in 1..=4 {
            partial.lessons = repair_partial(&partial, seed, mode);
        }
        check("chain", partial.lessons);
    }
    check("neighborhood", rebuild_area(&a, 111));
    let mut tree = Tree::default();
    check("tree", (0..100).find_map(|_| tree.advance(&a, 2)).unwrap());
    #[cfg(any(target_os = "android", feature = "host-highs"))]
    check(
        "HiGHS",
        jadwali::highs::Job::start(a.clone(), 5000, 1)
            .unwrap()
            .wait()
            .unwrap()
            .lessons,
    );
}

#[test]
fn five_lessons_cannot_cover_six_mandatory_days() {
    let mut a = School::sample();
    a.days.push(5);
    a.classes[0].goals[0] = 5;
    assert!(preflight(&a).iter().any(|msg| msg.contains("تغطية الأيام")));
}

#[path = "fixtures/weekly_181.rs"]
mod weekly_181;
#[test]
fn report_totals_use_grade_six_sunday_and_repair_171_of_181() {
    let mut a = weekly_181::fixture();
    assert_eq!(a.want(), 181);
    let capacities = (0..6)
        .map(|c| a.days.iter().map(|&d| a.cap(c, d)).sum::<usize>())
        .collect::<Vec<_>>();
    assert_eq!(capacities, [30, 30, 30, 30, 30, 31]);
    assert!(preflight(&a).is_empty(), "{:?}", preflight(&a));
    let pin = a.lessons[0];
    let solution = (0..150)
        .find_map(|i| {
            let mut v = a.clone();
            v.lessons = attempt(&a, 4321 + i * 719, 1, true);
            (shortage(&v) == 0 && conflicts(&v, false).is_empty()).then_some(v)
        })
        .expect("valid 181-lesson week with grade six on Sunday");
    let seventh = solution.at(5, 6).unwrap();
    assert_eq!(solution.lessons.iter().filter(|l| l.k % 16 == 6).count(), 1);
    a.lessons = solution
        .lessons
        .iter()
        .copied()
        .filter(|l| *l != seventh)
        .take(171)
        .collect();
    assert!(a.lessons.contains(&pin));
    assert_eq!(shortage(&a), 10);
    let mut store = Store::default();
    store.school = a.clone();
    let mut ui = jadwali::Native::new(&serde_json::to_string(&store).unwrap());
    for cmd in [
        "nav:distribute",
        "method:2",
        "open:deep",
        "set:seconds:600",
        "deepsearch",
    ] {
        ui.dispatch(cmd)
    }
    assert!(ui.busy());
    let cutoff = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while ui.busy() && std::time::Instant::now() < cutoff {
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        std::thread::sleep(std::time::Duration::from_millis(2));
        ui.tick();
    }
    assert!(!ui.busy());
    ui.dispatch("open:changes");
    ui.dispatch("apply");
    let result = serde_json::from_str::<Store>(&ui.snapshot())
        .unwrap()
        .school;
    assert!(result.lessons.contains(&pin));
    assert!(result.at(5, 6).is_some());
    assert_eq!(result.lessons.len(), 181);
    assert_eq!(shortage(&result), 0);
    assert!(conflicts(&result, false).is_empty());
    a.classes[5].limits[0] = 6;
    assert!(!preflight(&a).is_empty());
    a.classes[5].limits[0] = 7;
    a.classes[5].goals[5] -= 1;
    assert_eq!(a.cap(5, 0), 6);
}

#[test]
fn number_of_lessons_and_last_usable_period_are_separate() {
    let mut a = School::sample();
    a.lessons.clear();
    a.classes.truncate(1);
    for t in &mut a.teachers {
        t.classes.clear();
    }
    assert!(a.verify());
    a.classes[0].limits = [1; 7];
    a.classes[0].flexible = [true; 7];
    a.classes[0].goals.fill(0);
    a.classes[0].goals[0] = 5;
    a.subjects[0].blocked = vec![0, 1, 2, 3, 4];
    assert_eq!(a.capacity(), 5);
    assert!(preflight(&a).is_empty());
    let mut tree = Tree::default();
    let check = |v: Vec<Lesson>| {
        assert_eq!(v.len(), 5);
        assert!(v.iter().all(|l| l.k % 16 == 5));
        let mut b = a.clone();
        b.lessons = v;
        assert!(conflicts(&b, false).is_empty());
    };
    check(attempt(&a, 10, 0, true));
    check(repair_partial(&a, 10, 0));
    check(rebuild_area(&a, 10));
    check(tree.advance(&a, 1000).unwrap());
    #[cfg(feature = "host-highs")]
    check(
        jadwali::highs::Job::start(a.clone(), 3000, 0)
            .unwrap()
            .wait()
            .unwrap()
            .lessons,
    );
    a.classes[0].flexible[2] = false;
    assert!(!preflight(&a).is_empty());
    a.subjects[0].blocked.clear();
    a.classes[0].goals[1] = 1;
    let l = Lesson {
        c: 0,
        s: 0,
        k: 5,
        t: 0,
        lock: false,
    };
    assert!(check_change(&a, &[], &[l]).is_ok());
    assert!(check_change(&a, &[], &[Lesson { k: 2 * 16 + 5, ..l }]).is_err());
    a.lessons.push(l);
    assert!(check_change(
        &a,
        &[],
        &[Lesson {
            k: 0,
            s: 1,
            t: 1,
            ..l
        }]
    )
    .is_err());
}

#[test]
fn primary_legacy_schoolwide_seven_is_not_a_per_class_override() {
    for flexible in [true, false] {
        let mut school = weekly_181::fixture();
        for cl in &mut school.classes {
            cl.limits = [7; 7];
            cl.flexible = [flexible; 7];
        }
        assert_eq!(school.capacity(), 181);
        for c in 0..6 {
            assert_eq!(school.class_periods(c), 6 + usize::from(c == 5));
            for &day in &school.days {
                let limit = 6 + usize::from(c == 5 && day == 0);
                assert_eq!(school.cap(c, day), limit);
                assert_eq!(school.period_limit(c, day), limit);
            }
        }
        let mut illegal = school.lessons[0];
        illegal.k = 6;
        assert!(check_change(&school, &[], &[illegal]).is_err());
        school.lessons.push(illegal);
        assert!(!preflight(&school).is_empty());
        school.lessons.pop();
        for mode in 0..3 {
            let mut r = school.clone();
            r.lessons = attempt(&school, 4321, mode, true);
            assert_eq!(r.outside_count(), 0);
        }
        school.classes[5].limits[0] = 6;
        assert_eq!(school.period_limit(5, 0), 6);
        assert!(!preflight(&school).is_empty());
    }
}

#[test]
fn availability_is_measured_in_each_sections_real_periods() {
    let mut a = School::sample();
    a.periods = 7;
    a.times.clear();
    a.lessons.clear();
    a.classes[1].explicit_limits = true;
    a.classes[1].limits[1] = 7;
    for cl in &mut a.classes {
        cl.goals.fill(0);
    }
    a.classes[0].goals[1] = 5;
    a.classes[1].goals[1] = 5;
    a.subjects[1].cap = 1;
    a.subjects[1].blocked = vec![0];
    a.teachers[1].off = (16..22).collect();
    // Monday's seventh period is real only in the second section.
    assert_eq!(a.rule(0, 1), (5, vec![0, 2, 3, 4]));
    assert_eq!(a.rule(1, 1), (1, vec![0, 1, 2, 3, 4]));
    assert!(preflight(&a).is_empty());
    // The teacher is now present, but only when the subject is blocked.
    // A partial absence must not silently relax coverage or daily limits.
    a.teachers[1].off.remove(0);
    assert_eq!(a.rule(0, 1), (1, vec![0, 1, 2, 3, 4]));
    assert!(preflight(&a).iter().any(|msg| msg.contains("الاثنين")));
    a.teachers[1].off.clear();
    a.classes[0].limits[1] = 0;
    a.classes[0].explicit_limits = true;
    assert_eq!(a.rule(0, 1), (1, vec![0, 2, 3, 4]));
}
