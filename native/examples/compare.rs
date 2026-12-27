//! Emit identical constraints and Rust results for the original Dart validator.
use jadwali::{model::*, solver::*};
use serde_json::{json, Value};
use std::time::Instant;
fn input(a: &School) -> Value {
    let mut sections = vec![];
    let mut req = vec![];
    let mut auth = vec![];
    for (c, cl) in a.classes.iter().enumerate() {
        let limits = a
            .days
            .iter()
            .filter(|&&d| !cl.flexible[d])
            .map(|&d| ((d + 1).to_string(), json!(cl.limits[d])))
            .collect::<serde_json::Map<String, Value>>();
        let legacy_max = a
            .days
            .iter()
            .copied()
            .find(|&d| cl.flexible[d])
            .map_or(a.periods, |d| cl.limits[d]);
        sections.push(json!({"id":c+1,"grade_id":c+1,"grade_name":cl.name,"section_name":"أ","daily_limits_json":Value::Object(limits).to_string(),"max_daily_lessons":legacy_max}));
        for (s, &g) in cl.goals.iter().enumerate() {
            if g == 0 {
                continue;
            }
            let max = if cl.caps[s] > 0 {
                cl.caps[s]
            } else {
                a.subjects[s].cap
            };
            req.push(json!({"section_id":c+1,"subject_id":s+1,"subject_name":a.subjects[s].name,"weekly_lessons":g,"allow_same_day":usize::from(max>1),"max_daily_lessons":max}));
            for t in a.qualifies(c, s) {
                auth.push(json!({"teacher_id":t+1,"subject_id":s+1,"grade_id":c+1}))
            }
        }
    }
    let mut teachers = vec![];
    let mut off = vec![];
    let mut qual = vec![];
    let mut blocked = vec![];
    for (t, x) in a.teachers.iter().enumerate() {
        teachers.push(json!({"id":t+1,"name":x.name,"weekly_load":x.load,"max_daily_lessons":x.max,"max_consecutive_lessons":x.chain}));
        for s in &x.subjects {
            qual.push(json!({"teacher_id":t+1,"subject_id":s+1}))
        }
        for &k in &x.off {
            off.push(json!({"teacher_id":t+1,"day_id":k/16+1,"slot_id":k%16+1,"is_available":0}))
        }
        for &(k, c, s) in &x.scoped {
            off.push(json!({"teacher_id":t+1,"day_id":k/16+1,"slot_id":k%16+1,"is_available":0,"grade_id":c.map(|i|i+1),"subject_id":s.map(|i|i+1)}))
        }
    }
    for (s, x) in a.subjects.iter().enumerate() {
        for p in &x.blocked {
            blocked.push(json!({"subject_id":s+1,"slot_id":p+1}))
        }
    }
    let days = a
        .days
        .iter()
        .map(|&d| json!({"id":d+1,"position":d,"name":DAYS[d],"is_active":1}))
        .collect::<Vec<_>>();
    let slots = (0..a.periods)
        .map(|p| json!({"id":p+1,"position":p,"name":NUM[p],"kind":"lesson","is_available":1}))
        .collect::<Vec<_>>();
    json!({"subjectPreferences":a.subjects.iter().enumerate().map(|(i,s)|json!({"id":i+1,"name":s.name,"morning_priority":s.morning})).collect::<Vec<_>>(),"requirements":req,"teachers":teachers,"days":days,"slots":slots,"qualifications":qual,"teacherSubjectGrades":auth,"sections":sections,"teacherAvailability":off,"subjectBlockedSlots":blocked,"lockedPlacements":a.lessons.iter().filter(|l|l.lock).map(export).collect::<Vec<_>>(),"initialPlacements":a.lessons.iter().map(export).collect::<Vec<_>>()})
}
fn export(l: &Lesson) -> Value {
    json!({"section_id":l.c+1,"subject_id":l.s+1,"teacher_id":l.t+1,"day_id":l.k/16+1,"slot_id":l.k%16+1})
}
fn fixture() -> School {
    let j: Value = serde_json::from_str(include_str!("../bench/whole_week_repair.json")).unwrap();
    let mut a = School::sample();
    a.days = vec![0, 1, 2];
    a.periods = 3;
    a.times.clear();
    a.lessons.clear();
    a.teachers.truncate(4);
    a.classes.truncate(3);
    a.subjects.truncate(3);
    for c in &mut a.classes {
        c.goals = vec![0; 3];
        c.caps = vec![1; 3];
        c.limits = [3; 7]
    }
    let num = |v: &Value, k: &str| v[k].as_u64().unwrap() as usize;
    for r in j["requirements"].as_array().unwrap() {
        a.classes[num(r, "section_id") - 1].goals[num(r, "subject_id") - 1] =
            num(r, "weekly_lessons")
    }
    for (t, v) in a.teachers.iter_mut().enumerate() {
        let orig = &j["teachers"][t];
        v.load = num(orig, "weekly_load");
        v.chain = num(orig, "max_consecutive_lessons");
        v.max = num(orig, "max_daily_lessons");
        v.classes.clear();
        v.subjects = j["qualifications"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|x| num(x, "teacher_id") == t + 1)
            .map(|x| num(x, "subject_id") - 1)
            .collect();
        v.off = j["teacherAvailability"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|x| num(x, "teacher_id") == t + 1 && num(x, "is_available") == 0)
            .map(|x| 16 * (num(x, "day_id") - 1) + num(x, "slot_id") - 1)
            .collect();
    }
    a
}
fn bench(name: &str, a: School) -> Value {
    assert!(a.verify());
    let src = input(&a);
    let start = Instant::now();
    let mut best = vec![];
    for i in 0..30 {
        let mut b = a.clone();
        b.lessons = attempt(&a, 4321 + i * 719, 1, true);
        if conflicts(&b, false).is_empty() && b.lessons.len() > best.len() {
            best = b.lessons;
        }
        if best.len() == a.want() || start.elapsed().as_secs() >= 3 {
            break;
        }
    }
    let us = start.elapsed().as_micros();
    let mut full = a.clone();
    full.lessons = best.clone();
    let adjusted = compact_day(&full);
    full.lessons = adjusted;
    improve_range(&mut full, &a, 2, [2; 3], 0, 3000);
    finish_gaps(&mut full, &a, [2; 3]);
    let compact_us = start.elapsed().as_micros();
    let adjusted = full.lessons.clone();
    let scores = (0..3)
        .map(|m| preference_score(&full, &a, m, [2; 3]).1)
        .collect::<Vec<_>>();
    json!({"name":name,"input":src,"blocking":preflight(&a),"scores":scores,"us":us,"compact_us":compact_us,"compact":adjusted.iter().map(export).collect::<Vec<_>>(),"rust":best.iter().map(export).collect::<Vec<_>>()})
}
#[path = "../tests/fixtures/weekly_181.rs"]
mod weekly_181;
fn main() {
    let mut a = School::sample();
    a.lessons.clear();
    let mut results = vec![bench("توزيع جديد", a.clone())];
    let mut b = School::sample();
    b.lessons.retain(|l| l.lock);
    results.push(bench("حصة مثبتة", b.clone()));
    b.teachers[1].off = (32..38).collect();
    results.push(bench("منع يوم مع التثبيت", b.clone()));
    let mut d = a.clone();
    d.subjects[3].blocked = vec![0];
    results.push(bench("منع مادة في الحصة الأولى", d));
    let mut e = a.clone();
    e.teachers[0].scoped = (16..22).map(|k| (k, Some(0), Some(0))).collect();
    results.push(bench("منع مخصص لشعبة ومادة", e));
    results.push(bench("اختبار الإصلاح الأسبوعي", fixture()));
    results.push(bench(
        "نصاب ١٨١ حصة مع السابعة للسادس يوم الأحد",
        weekly_181::fixture(),
    ));
    for (name, setup) in [
        ("حد عددي قديم مع منع الفترة الأولى", 0),
        ("إلغاء تكرار المادة عند منع يوم", 1),
        ("تكرار استثنائي في السادسة", 2),
        ("المنع المخصص مع معلم بديل", 3),
        ("الصف مغلق يوم الثلاثاء", 4),
    ] {
        let mut school = a.clone();
        school.classes.truncate(1);
        school.classes[0].goals.fill(0);
        school.classes[0].goals[0] = 5;
        school.classes[0].caps[0] = 1;
        school.teachers.truncate(1);
        school.teachers[0].classes.clear();
        match setup {
            0 => {
                school.classes[0].flexible = [true; 7];
                school.classes[0].limits = [1; 7];
                school.subjects[0].blocked = vec![0, 1, 2, 3, 4];
            }
            1 => {
                school.teachers[0].off = (16..22).collect();
            }
            2 => {
                school.classes[0].goals[0] = 6;
            }
            3 => {
                let mut alt = school.teachers[0].clone();
                alt.name = "معلّم بديل".into();
                school.teachers.push(alt);
                school.teachers[0].scoped = (16..22).map(|k| (k, Some(0), Some(0))).collect();
            }
            _ => {
                school.classes[0].goals[0] = 4;
                school.classes[0].limits[2] = 0;
            }
        }
        results.push(bench(name, school));
    }
    a.classes[0].goals[0] += 1;
    results.push(bench("سعة غير كافية", a.clone()));
    if std::env::args().any(|arg| arg == "--capacity") {
        a.classes[1].goals[0] -= 1;
        assert_eq!(a.want(), a.capacity());
        results.push(bench("نقص شعبة مع تساوي الإجماليين", a));
    }
    println!("{}", json!(results))
}
