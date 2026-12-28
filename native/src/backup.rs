use crate::model::*;
use serde_json::Value as V;
fn num(v: &V, k: &str) -> usize {
    v[k].as_u64()
        .and_then(|x| usize::try_from(x).ok())
        .unwrap_or(0)
}
fn txt(v: &V, k: &str) -> String {
    v[k].as_str().unwrap_or("").trim().to_string()
}
fn index(rows: &[&V], id: usize) -> Option<usize> {
    rows.iter().position(|r| num(r, "id") == id)
}
pub fn load(s: &str) -> Result<Store, String> {
    let mut raw = s.trim_matches(|c: char| {
        c.is_whitespace() || matches!(c, '\u{feff}' | '\u{200e}' | '\u{200f}')
    });
    if let Some(block) = raw
        .strip_prefix("```json")
        .or_else(|| raw.strip_prefix("```"))
    {
        raw = block.trim().strip_suffix("```").unwrap_or(block).trim();
    }
    if raw.is_empty() {
        return Err("النسخة فارغة. اختر ملف النسخة الاحتياطية.".into());
    }
    if !raw.starts_with('{') {
        return Err(
            "المحتوى ليس نسخة JSON. اختر الملف من «استعادة نسخة احتياطية» أو انسخ نصّه كاملًا.".into(),
        );
    }
    // Inspect just the envelope before deserializing. Avoid keeping a second
    // tree of all the archived schools during a native restore.
    #[derive(serde::Deserialize)]
    struct Header {
        format: Option<String>,
    }
    let header: Header = serde_json::from_str(raw).map_err(|err| {
        if err.is_eof() {
            "بيانات JSON غير مكتملة. اختر الملف الأصلي من الاستعادة.".to_string()
        } else {
            format!(
                "خطأ في JSON عند السطر {} والعمود {}.",
                err.line(),
                err.column()
            )
        }
    })?;
    let data = match header.format.as_deref() {
        Some("jadwali_rust_1") => serde_json::from_str::<Store>(raw).map_err(|err| {
            format!(
                "بيانات النسخة غير متوافقة قرب السطر {} والعمود {}.",
                err.line(),
                err.column()
            )
        })?,
        Some("iraqi_school_timetable_backup") => {
            let old: V =
                serde_json::from_str(raw).map_err(|_| "تعذّرت قراءة بيانات النسخة السابقة")?;
            legacy(&old["tables"])?
        }
        _ => return Err("اختر نسخة JSON من جدولي أو من إصدار سابق.".into()),
    };
    if !data.school.verify()
        || data.studio.iter().flatten().any(|s| !s.valid())
        || data.hue >= crate::theme::PALETTE.len()
        || data.report.paper > 2
        || data.report.format > 3
        || !(1..=6).contains(&data.report.model)
        || !(1..=4).contains(&data.report.weeks)
        || data.shortcuts.iter().any(|&i| i >= crate::NAV.len())
        || data.weights.iter().any(|v| !(1..=3).contains(v))
        || data.font_weight > 4
        || !(85..=140).contains(&data.scale)
        || data.shortcuts.len() > 4
        || data.versions.iter().any(|v| !v.school.verify())
    {
        return Err("بيانات الملف تتجاوز حدود التطبيق أو تحتوي على مراجع غير صالحة.".into());
    }
    Ok(data)
}
fn legacy(db: &V) -> Result<Store, String> {
    let rows = |key: &str| {
        db[key]
            .as_array()
            .map(|xs| xs.iter().collect::<Vec<_>>())
            .unwrap_or_default()
    };
    // In Flutter is_active on a version is scoped to its academic year.
    // Pick the year first, even when the database returned the old year first.
    let years = rows("academic_years");
    if years.len() > 1 {
        let mut ids = std::collections::HashSet::new();
        for y in &years {
            let id = num(y, "id");
            if id == 0 || !ids.insert(id) {
                return Err("معرّف عام دراسي مفقود أو مكرّر في النسخة.".into());
            }
        }
    }
    let mut selected_years = years.iter().copied().filter(|y| num(y, "is_active") == 1);
    let current_year = selected_years.next().or_else(|| {
        if years.len() == 1 {
            Some(years[0])
        } else {
            None
        }
    });
    if selected_years.next().is_some() || (years.len() > 1 && current_year.is_none()) {
        return Err("تعذر تحديد العام الدراسي النشط في النسخة الاحتياطية.".into());
    }
    let mut a = School::empty();
    let settings = rows("school_settings")
        .first()
        .copied()
        .ok_or("لم أجد إعدادات المدرسة")?;
    a.name = txt(settings, "school_name");
    a.city = txt(settings, "directorate");
    if let Some(year) = current_year {
        a.year = txt(year, "name")
    }
    let mut days = rows("school_days");
    days.retain(|r| num(r, "is_active") == 1);
    days.sort_by_key(|r| num(r, "position"));
    let mut slots = rows("time_slots");
    slots.retain(|r| r["kind"] == "lesson" && r["is_available"] != 0);
    slots.sort_by_key(|r| num(r, "position"));
    if days.is_empty() || days.len() > 7 || slots.is_empty() || slots.len() > 12 {
        return Err("تحقق من أيام الدراسة وفترات الدوام في النسخة.".into());
    }
    a.days = days
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let normalize = |n: &str| n.replace(['إ', 'أ'], "ا");
            DAYS.iter()
                .position(|&n| normalize(n) == normalize(&txt(r, "name")))
                .unwrap_or(i)
        })
        .collect();
    a.periods = slots.len();
    a.times = slots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let st = integer_time(&txt(s, "start_time")).unwrap_or(480 + 45 * i);
            (st, integer_time(&txt(s, "end_time")).unwrap_or(st + 45))
        })
        .collect();
    a.start = a.times[0].0;
    a.length = a.times[0].1.saturating_sub(a.start);
    a.after = 0;
    a.pause = 0;
    let day_order = a.days.clone();
    let key = |r: &V| -> Option<usize> {
        Some(day_order[index(&days, num(r, "day_id"))?] * 16 + index(&slots, num(r, "slot_id"))?)
    };
    let mut sec = rows("sections");
    let real_sections = sec.len();
    let grades = rows("grades");
    // Flutter can store a grade before its first section exists. Keep that
    // grade editable with an empty initial section, just like "new grade".
    // Never resolve timetable rows or requirements against these placeholders.
    let mut templates = Vec::new();
    for &g in &grades {
        let id = num(g, "id");
        if id != 0 && !sec.iter().any(|c| num(c, "grade_id") == id) {
            templates.push(serde_json::json!({
                "grade_id":id, "name":"أ", "max_daily_lessons":g["max_daily_lessons"],
                "daily_limits_json":g["daily_limits_json"]
            }));
        }
    }
    sec.extend(templates.iter());
    let sub = rows("subjects");
    let ts = rows("teachers");
    if sec.len() > 90 || ts.len() > 300 || sub.len() > 70 {
        return Err("هذه المدرسة أكبر من حدود التطبيق.".into());
    }
    for (i, r) in sub.iter().enumerate() {
        let id = num(r, "id");
        a.subjects.push(Subject {
            tint: None,
            name: txt(r, "name"),
            icon: i % ICONS.len(),
            cap: if num(r, "allow_same_day") == 0 {
                1
            } else {
                num(r, "max_daily_lessons").max(1)
            },
            exceptions: vec![],
            bans: vec![],
            blocked: rows("subject_blocked_slots")
                .into_iter()
                .filter(|x| num(x, "subject_id") == id)
                .filter_map(|x| index(&slots, num(x, "slot_id")))
                .collect(),
            morning: num(r, "morning_priority").clamp(1, 3),
            code: txt(r, "code"),
        })
    }
    for r in &sec {
        let g = grades
            .get(index(&grades, num(r, "grade_id")).ok_or("صف غير معروف")?)
            .unwrap();
        let stage = rows("stages")
            .into_iter()
            .find(|row| num(row, "id") == num(g, "stage_id"))
            .map_or_else(String::new, |row| txt(row, "name"));
        let mut cl = Class {
            stage,
            name: format!("{} · {}", txt(g, "name"), txt(r, "name")),
            flexible: [true; 7],
            explicit_limits: false,
            limits: [match num(r, "max_daily_lessons") {
                0 => 6,
                n => n.min(6),
            }; 7],
            goals: vec![0; sub.len()],
            caps: vec![0; sub.len()],
        };
        let lim: V = if r["daily_limits_json"].is_object() {
            r["daily_limits_json"].clone()
        } else {
            serde_json::from_str(&txt(r, "daily_limits_json")).unwrap_or(V::Null)
        };
        for (i, d) in days.iter().enumerate() {
            let raw = &lim[num(d, "id").to_string()];
            if let Some(n) = raw
                .as_u64()
                .or_else(|| raw.as_str()?.parse().ok())
                .filter(|&n| n <= 12)
            {
                cl.flexible[a.days[i]] = false;
                if n > 6 {
                    cl.explicit_limits = true;
                }
                cl.limits[a.days[i]] = n as usize
            }
        }
        for x in rows("section_subject_requirements")
            .into_iter()
            .filter(|x| num(r, "id") != 0 && num(x, "section_id") == num(r, "id"))
        {
            if let Some(s) = index(&sub, num(x, "subject_id")) {
                cl.goals[s] = num(x, "weekly_lessons");
                cl.caps[s] = if num(x, "allow_same_day") == 0 {
                    1
                } else {
                    num(x, "max_daily_lessons")
                }
            }
        }
        // Match the sixth-grade Sunday rule in backups with seven lesson slots.
        let sunday = days.iter().zip(&a.days).find(|(_, day)| **day == 0);
        if sunday.is_some() && a.periods >= 7 && cl.sixth_grade() {
            if cl.flexible[0] && cl.limits[0] >= 6 {
                cl.limits[0] = 7; // School::cap evaluates demand when scheduling.
            }
        }
        a.classes.push(cl)
    }
    let modern = !rows("teacher_subject_grades").is_empty();
    for r in &ts {
        let own = |table: &str| {
            rows(table)
                .into_iter()
                .filter(|x| num(x, "teacher_id") == num(r, "id"))
                .collect::<Vec<_>>()
        };
        let mut t = Teacher {
            code: txt(r, "code"),
            all_grades: vec![],
            name: txt(r, "name"),
            load: num(r, "weekly_load"),
            max: num(r, "max_daily_lessons"),
            chain: num(r, "max_consecutive_lessons"),
            subjects: own("teacher_subjects")
                .iter()
                .filter_map(|x| index(&sub, num(x, "subject_id")))
                .collect(),
            classes: vec![],
            restricted: !own("teacher_subject_grades").is_empty()
                || (modern && own("teacher_grades").is_empty()),
            allowed: vec![],
            off: vec![],
            scoped: vec![],
        };
        let legacy = own("teacher_grades");
        let grants = own("teacher_subject_grades");
        for (c, cl) in sec.iter().enumerate() {
            if legacy
                .iter()
                .any(|g| num(g, "grade_id") == num(cl, "grade_id"))
            {
                t.classes.push(c);
            }
        }
        if t.restricted {
            for &s in &t.subjects {
                let rules = grants
                    .iter()
                    .filter(|r| num(r, "subject_id") == num(sub[s], "id"))
                    .collect::<Vec<_>>();
                if rules.iter().any(|r| r["grade_id"].as_u64() == Some(0)) {
                    t.all_grades.push(s);
                } else if !rules.is_empty() {
                    // A modern grant for a different subject disables the
                    // teacher-wide legacy fallback (TeacherAssignmentPolicy).
                    for (c, cl) in sec.iter().enumerate() {
                        if rules
                            .iter()
                            .any(|r| num(r, "grade_id") == num(cl, "grade_id"))
                        {
                            t.allowed.push((c, s));
                        }
                    }
                }
            }
            t.classes.clear();
        } else if !legacy.is_empty() && t.classes.is_empty() {
            t.restricted = true;
        }
        for x in own("teacher_availability") {
            if num(x, "is_available") != 0 {
                continue;
            }
            if let Some(k) = key(x) {
                let subj = index(&sub, num(x, "subject_id"));
                let grade = num(x, "grade_id");
                if grade == 0 && subj.is_none() {
                    t.off.push(k)
                } else if grade == 0 {
                    t.scoped.push((k, None, subj))
                } else {
                    for (c, cl) in sec.iter().enumerate() {
                        if num(cl, "grade_id") == grade {
                            t.scoped.push((k, Some(c), subj))
                        }
                    }
                }
            }
        }
        a.teachers.push(t)
    }
    let tables = rows("timetable_versions");
    let entries = rows("timetable_entries");
    let mut version_ids = std::collections::HashSet::new();
    let mut current = None;
    for &version in &tables {
        let id = num(version, "id");
        if id == 0 || !version_ids.insert(id) {
            return Err("معرّف جدول مفقود أو مكرر في النسخة الاحتياطية.".into());
        }
        let year_id = num(version, "academic_year_id");
        if (!years.is_empty() && year_id != 0 && index(&years, year_id).is_none())
            || (years.len() > 1 && year_id == 0)
        {
            return Err("تعذّر تحديد العام الدراسي لأحد الجداول.".into());
        }
        // Older exports may omit the year ID in a single-year school.
        let in_current = year_id == 0 || current_year.is_none_or(|year| year_id == num(year, "id"));
        if in_current && num(version, "is_active") == 1 {
            if current.is_some() {
                return Err("يوجد أكثر من جدول نشط للعام الدراسي نفسه.".into());
            }
            current = Some(version);
        }
    }
    if entries
        .iter()
        .any(|row| !version_ids.contains(&num(row, "version_id")))
    {
        return Err("تعذّر تحديد النسخة المرتبطة ببعض الحصص.".into());
    }
    // Index entries once, including legacy backups with hundreds of archived weeks.
    let mut by_version = std::collections::HashMap::<usize, Vec<&V>>::new();
    for row in entries {
        by_version
            .entry(num(row, "version_id"))
            .or_default()
            .push(row);
    }
    let read_version = |a: &mut School, v: &V| -> Result<(), String> {
        a.approved = v["status"] == "معتمد";
        for &row in by_version.get(&num(v, "id")).into_iter().flatten() {
            let (Some(k), Some(c), Some(t), Some(s)) = (
                key(row),
                index(&sec[..real_sections], num(row, "section_id")),
                index(&ts, num(row, "teacher_id")),
                index(&sub, num(row, "subject_id")),
            ) else {
                return Err(
                    "حصة بلا معلّم أو بفترة غير نشطة. راجعها في التطبيق قبل الاستيراد.".into(),
                );
            };
            a.lessons.push(Lesson {
                c,
                t,
                s,
                k,
                lock: num(row, "is_locked") == 1,
            })
        }
        Ok(())
    };
    let mut versions: Vec<std::sync::Arc<Version>> = Vec::new();
    let current_id = current.map(|v| num(v, "id"));
    for version in tables
        .into_iter()
        .filter(|v| Some(num(v, "id")) != current_id)
    {
        let mut school = a.clone();
        read_version(&mut school, version)?;
        if let Some(y) = years
            .iter()
            .copied()
            .find(|r| num(r, "id") == num(version, "academic_year_id"))
        {
            school.year = txt(y, "name");
        }
        let mut title = txt(version, "name");
        if title.is_empty() {
            title = format!("جدول {}", num(version, "id"));
        }
        versions.push(
            Version {
                title,
                date: txt(version, "created_at"),
                school,
            }
            .into(),
        );
    }
    versions.sort_by(|a, b| b.date.cmp(&a.date));
    if let Some(v) = current {
        read_version(&mut a, v)?;
    }
    Ok(Store {
        school: a,
        versions,
        sample: false,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn own_format_round_trip_and_bounds() {
        let mut store = Store {
            school: School::demo(),
            ..Store::default()
        };
        store.versions.push(
            Version {
                title: "قبل التعديل".into(),
                date: "يوم الاختبار".into(),
                school: store.school.clone(),
            }
            .into(),
        );
        let s = serde_json::to_string(&store).unwrap();
        let read = load(&s).unwrap();
        assert_eq!(read.school, store.school);
        assert_eq!(read.versions[0].school, store.school);
        store.school.lessons[0].k = 13;
        assert!(load(&serde_json::to_string(&store).unwrap()).is_err());
        assert!(load("{}").is_err());
    }
    #[test]
    fn seventh_period_from_legacy_backup_respects_explicit_sunday_limit() {
        let mut db = json!({
            "school_settings":[{"school_name":"مدرسة"}],
            "school_days":(0..5).map(|i|json!({"id":i+9,"name":DAYS[i],"position":i,"is_active":1})).collect::<Vec<_>>(),
            "time_slots":(0..7).map(|i|json!({"id":i+1,"position":i,"kind":"lesson","is_available":1})).collect::<Vec<_>>(),
            "grades":[{"id":1,"name":"الصف ٦"}],
            "sections":[{"id":1,"grade_id":1,"name":"أ"}],
            "subjects":[{"id":1,"name":"مادة"}],
            "section_subject_requirements":[{"section_id":1,"subject_id":1,"weekly_lessons":31}]
        });
        assert_eq!(legacy(&db).unwrap().school.capacity(), 31);
        for (value, expected) in [(6, 30), (7, 31), (0, 24)] {
            db["sections"][0]["daily_limits_json"] = json!({"9":value});
            assert_eq!(legacy(&db).unwrap().school.capacity(), expected);
        }
        db["section_subject_requirements"][0]["weekly_lessons"] = json!(30);
        db["sections"][0]["daily_limits_json"] = json!({"9":7});
        assert_eq!(legacy(&db).unwrap().school.capacity(), 31);
    }
    #[test]
    fn clipboard_and_large_legacy_archive_roundtrip() {
        let mut backup = flutter_fixture();
        let t = &mut backup["tables"];
        for id in 100..150 {
            t["timetable_versions"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":id,"name":format!("نسخة {id}"),"is_active":0}));
            t["timetable_entries"].as_array_mut().unwrap().push(json!({"version_id":id,"section_id":20,"teacher_id":18,"subject_id":98,"day_id":13,"slot_id":35,"is_locked":1}));
        }
        let data = load(&format!(" \u{feff}{backup} ")).unwrap();
        assert_eq!(data.versions.len(), 51);
        assert!(data.versions.iter().all(|v| v.school.lessons.len() == 1));
        let file = serde_json::to_string(&data).unwrap();
        let result = load(&format!("```json\n{file}\n```")).unwrap();
        assert_eq!(result.versions.len(), 51);
        assert_eq!(result.school, data.school);
        for (a, b) in result.versions.iter().zip(&data.versions) {
            assert_eq!(a.title, b.title);
            assert_eq!(a.school, b.school);
        }
        assert!(load(&file[..file.len() - 1])
            .err()
            .unwrap()
            .contains("مكتملة"));
    }
    fn flutter_fixture() -> V {
        json!({"format":"iraqi_school_timetable_backup","schema_version":10,"tables":{
         "school_settings":[{"school_name":"الرافدين","directorate":"بغداد"}],
         "academic_years":[{"name":"2026","is_active":1}],
         "school_days":[{"id":9,"name":"الأحد","position":0,"is_active":1},{"id":13,"name":"الاثنين","position":1,"is_active":1}],
         "time_slots":[{"id":35,"position":1,"kind":"lesson","start_time":"08:30","end_time":"09:15","is_available":1},{"id":36,"position":2,"kind":"break","is_available":1},{"id":37,"position":3,"kind":"lesson","start_time":"09:30","end_time":"10:15","is_available":1}],
         "grades":[{"id":10,"name":"الأول"}],
         "sections":[{"id":20,"grade_id":10,"name":"أ","daily_limits_json":"{\"9\":2,\"13\":1}","max_daily_lessons":2}],
         "subjects":[{"id":98,"name":"الرياضيات","allow_same_day":0,"max_daily_lessons":2,"morning_priority":3}],
         "section_subject_requirements":[{"section_id":20,"subject_id":98,"weekly_lessons":1,"max_daily_lessons":1}],
         "teachers":[{"id":18,"name":"هبة","weekly_load":2,"max_daily_lessons":1,"max_consecutive_lessons":1}],
         "teacher_subjects":[{"teacher_id":18,"subject_id":98}],
         "teacher_grades":[{"teacher_id":18,"grade_id":10}],
         "teacher_subject_grades":[{"teacher_id":18,"grade_id":10,"subject_id":98}],
         "teacher_availability":[{"teacher_id":18,"day_id":13,"slot_id":35,"subject_id":98,"grade_id":10,"is_available":0}],
         "timetable_versions":[{"id":51,"status":"معتمد","is_active":1},{"id":53,"name":"قبل التعديل","created_at":"2026-09-01","is_active":0}],
         "timetable_entries":[{"version_id":51,"section_id":20,"teacher_id":18,"subject_id":98,"day_id":9,"slot_id":37,"is_locked":1},{"version_id":53,"section_id":20,"teacher_id":18,"subject_id":98,"day_id":13,"slot_id":35,"is_locked":1}]
        }})
    }
    #[test]
    fn grade_templates_keep_limits_but_never_adopt_orphan_entries() {
        let mut f = flutter_fixture();
        let t = &mut f["tables"];
        t["grades"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":24,"name":"الثاني","daily_limits_json":{"9":1,"13":2}}));
        let restored = legacy(t).unwrap();
        assert_eq!(restored.school.grade_groups().len(), 2);
        assert_eq!(restored.school.classes[1].name, "الثاني · أ");
        assert_eq!(restored.school.classes[1].goals, vec![0]);
        assert_eq!(restored.school.classes[1].limits[..2], [1, 2]);
        assert_eq!(restored.school.lessons[0].c, 0);
        assert!(!restored.school.teachers[0].qualified(1, 0));
        t["timetable_entries"][0]["section_id"] = V::Null;
        assert!(legacy(t).is_err());
        t["sections"] = json!([]);
        t["timetable_entries"] = json!([]);
        t["section_subject_requirements"] = json!([]);
        let school = legacy(t).unwrap().school;
        assert_eq!(school.classes.len(), 2);
        assert_eq!(school.want(), 0);
        assert!(school.verify());
    }

    fn two_years() -> V {
        let mut data = flutter_fixture();
        let db = &mut data["tables"];
        db["academic_years"] = json!([
            {"id": 7, "name":"2024-2025", "is_active":0},
            {"id": 9, "name":"2026-2027", "is_active":1}
        ]);
        let vs = db["timetable_versions"].as_array_mut().unwrap();
        vs[0]["academic_year_id"] = json!(9);
        vs[1]["academic_year_id"] = json!(7);
        vs[1]["is_active"] = json!(1);
        vs.reverse();
        data
    }
    #[test]
    fn flutter_active_version_is_per_year() {
        let file = two_years();
        let db = load(&file.to_string()).unwrap();
        assert_eq!(db.school.year, "2026-2027");
        assert!(db.school.approved && db.school.at(0, 1).unwrap().lock);
        assert_eq!(db.versions.len(), 1);
        let older = &db.versions[0].school;
        assert_eq!(older.year, "2024-2025");
        assert!(!older.approved && older.at(0, 16).unwrap().lock);
        let reopened = load(&serde_json::to_string(&db).unwrap()).unwrap();
        assert_eq!(reopened.school, db.school);
        assert_eq!(reopened.versions[0].school, *older);
    }
    #[test]
    fn empty_active_year_never_inherits_older_lessons() {
        let mut data = two_years();
        data["tables"]["timetable_versions"][1]["is_active"] = json!(0);
        let db = load(&data.to_string()).unwrap();
        assert!(db.school.lessons.is_empty() && !db.school.approved);
        assert_eq!(db.school.year, "2026-2027");
        assert_eq!(db.versions.len(), 2);
        assert!(db
            .versions
            .iter()
            .any(|v| v.school.year == "2024-2025" && v.school.at(0, 16).is_some()));
    }
    #[test]
    fn ambiguous_year_or_broken_references_cannot_replace_a_school() {
        for (table, key, value) in [
            ("academic_years", "is_active", 1),
            ("academic_years", "id", 9),
            ("timetable_versions", "academic_year_id", 9),
            ("timetable_versions", "academic_year_id", 35),
            ("timetable_versions", "id", 51),
            ("timetable_entries", "version_id", 99),
        ] {
            let mut data = two_years();
            data["tables"][table][0][key] = json!(value);
            assert!(load(&data.to_string()).is_err(), "{table} {key} {value}");
        }
    }
    #[test]
    fn import_active_flutter_schedule() {
        let mut file = flutter_fixture();
        let b = load(&file.to_string()).unwrap();
        assert!(!b.sample);
        assert_eq!(b.versions.len(), 1);
        assert_eq!(b.versions[0].title, "قبل التعديل");
        assert_eq!(b.versions[0].school.lessons.len(), 1);
        assert!(b.versions[0].school.at(0, 16).unwrap().lock);
        assert!(!b.versions[0].school.approved);
        assert_eq!(
            load(&serde_json::to_string(&b).unwrap()).unwrap().versions[0].school,
            b.versions[0].school
        );
        let a = b.school;
        assert!(a.approved);
        assert_eq!(a.lessons.len(), 1);
        assert_eq!(a.cap(0, 1), 1);
        assert!(a.at(0, 1).unwrap().lock);
        assert_eq!(a.time(1), (570, 615));
        assert!(!a.teachers[0].available(0, 0, 16));
        assert!(a.teachers[0].qualified(0, 0));
        assert!(crate::solver::conflicts(&a, false).is_empty());
        let mut mixed = file.clone();
        mixed["tables"]["subjects"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":99,"name":"العلوم"}));
        mixed["tables"]["teacher_subjects"]
            .as_array_mut()
            .unwrap()
            .push(json!({"teacher_id":18,"subject_id":99}));
        let mixed = load(&mixed.to_string()).unwrap();
        assert!(mixed.school.teachers[0].qualified(0, 0));
        assert!(!mixed.school.teachers[0].qualified(0, 1));
        let mut legacy = file.clone();
        legacy["tables"]["sections"][0]["max_daily_lessons"] = json!(1);
        legacy["tables"]["sections"][0]["daily_limits_json"] = json!({"13":1});
        let old = load(&legacy.to_string()).unwrap().school;
        assert_eq!((old.cap(0, 0), old.period_limit(0, 0)), (1, 2));
        assert_eq!((old.cap(0, 1), old.period_limit(0, 1)), (1, 1));
        assert!(crate::solver::conflicts(&old, false).is_empty());
        file["tables"]["teacher_grades"][0]["grade_id"] = json!(42);
        file["tables"]["teacher_subject_grades"][0]["grade_id"] = json!(0);
        assert!(load(&file.to_string()).unwrap().school.teachers[0].qualified(0, 0));
        file["tables"]["teacher_subject_grades"][0]["grade_id"] = json!(15);
        assert!(!load(&file.to_string()).unwrap().school.teachers[0].qualified(0, 0));
        file["tables"]["teacher_grades"] = json!([]);
        file["tables"]["teacher_subject_grades"][0]["teacher_id"] = json!(20);
        assert!(!load(&file.to_string()).unwrap().school.teachers[0].qualified(0, 0));
        file["tables"]["timetable_entries"][0]["teacher_id"] = V::Null;
        assert!(load(&file.to_string()).is_err());
    }
}
