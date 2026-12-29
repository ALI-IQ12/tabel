use jadwali::{model::*, reports::*};
#[test]
fn original_sample_reports() {
    for &(kind, _) in &TYPES {
        for model in 1..=if kind == "all" { 3 } else { 1 } {
            let o = Options {
                model,
                ..Options::default()
            };
            let name = if kind == "all" {
                format!("all{model}")
            } else {
                kind.to_string()
            };
            let data = std::fs::read(format!("tests/reference/{name}.json")).unwrap();
            let grid: Vec<Vec<String>> = serde_json::from_slice(&data).unwrap();
            assert_eq!(
                build(&School::demo(), kind, 0, &o)[0].csv_cells(),
                grid,
                "{name}"
            );
        }
    }
}
#[test]
fn weekly_dates_and_class_splits() {
    let mut a = School::demo();
    let base = a.classes.clone();
    a.classes.extend(base.clone());
    a.classes.extend(base);
    let mut o = Options {
        date: "٢٧/٠٢/٢٠٢٤".into(),
        ..Options::default()
    };
    assert_eq!(o.date_at(1), "2024/03/05");
    let p = build(&a, "all", 0, &o);
    assert_eq!(p.len(), 2);
    assert_eq!(p[1].rows[0].len(), 26);
    o.template = false;
    assert_eq!(build(&a, "all", 0, &o)[1].rows[0].len(), 14);
    o.model = 3;
    o.weeks = 4;
    let p = build(&a, "all", 0, &o);
    assert_eq!(p.len(), 4);
    assert!(p[3].details.contains("٢٠٢٤/٠٣/١٩"));
}
#[test]
fn pagination_never_drops_data() {
    use jadwali::document::split;
    let mut a = School::demo();
    for i in 6..29 {
        let mut c = a.classes[i % 6].clone();
        c.name = format!("سنة {i} / ب");
        a.classes.push(c)
    }
    for paper in 0..3 {
        let o = Options {
            paper,
            ..Default::default()
        };
        for name in ["matrix", "needs", "allocations"] {
            let p = build(&a, name, 0, &o).remove(0);
            let sheets = split(&p, &o);
            let mut seen = std::collections::HashSet::new();
            // Name, subject and load repeat on every slice of the teacher roster.
            let pinned = if name == "allocations" { 3 } else { 1 };
            for sheet in sheets {
                assert_eq!(sheet.rows.first(), Some(&0));
                assert!(sheet.cols.iter().take(pinned).copied().eq(0..pinned));
                assert_eq!(sheet.cols.last(), Some(&(p.rows[0].len() - 1)));
                assert_eq!(sheet.rows.last(), Some(&(p.rows.len() - 1)));
                for &row in &sheet.rows[1..sheet.rows.len() - 1] {
                    for &col in &sheet.cols[pinned..sheet.cols.len() - 1] {
                        assert!(seen.insert((row, col)))
                    }
                }
            }
            assert_eq!(
                seen.len(),
                (p.rows.len() - 2) * (p.rows[0].len() - pinned - 1)
            );
        }
    }
}
#[test]
fn repeated_card_weeks_and_office() {
    use jadwali::{document, office};
    use std::io::{Cursor, Read};
    let get = |doc: Vec<u8>, part: &str| {
        let mut z = zip::ZipArchive::new(Cursor::new(doc)).unwrap();
        let mut out = String::new();
        z.by_name(part).unwrap().read_to_string(&mut out).unwrap();
        out
    };
    let mut a = School::demo();
    a.subjects[0].tint = Some(0xf7ebc5);
    a.name = "مدرسة <النور> & الأمل".into();
    let o = Options {
        model: 3,
        weeks: 4,
        date: "2026-12-27".into(),
        manager: "احمد".into(),
        ..Default::default()
    };
    let p = build(&a, "all", 0, &o);
    assert_eq!(p.len(), 4);
    let word = get(office::word(&p, &o).unwrap(), "word/document.xml");
    assert!(
        word.contains("الأسبوع الرابع")
            && word.contains("٢٠٢٧/٠١/١٧")
            && word.contains("مدرسة &lt;النور&gt; &amp; الأمل")
    );
    let sheet = get(office::excel(&p, &o).unwrap(), "xl/worksheets/sheet4.xml");
    assert!(sheet.contains("الأسبوع الرابع") && sheet.contains("٢٠٢٧/٠١/١٧"));
    let doc = document::pdf(&p, &o);
    let obj = String::from_utf8_lossy(&doc);
    assert!(obj.contains("/Count 4 ") && obj.contains("/ToUnicode"));
}
#[test]
fn surplus_does_not_hide_another_shortfall() {
    let mut a = School::demo();
    a.classes[0].goals[0] -= 1;
    a.classes[0].goals[1] += 1;
    let p = build(&a, "needs", 0, &Default::default()).remove(0);
    assert_eq!(p.rows.last().unwrap()[5].text, "1");
    let neg = p.rows.iter().position(|r| r[5].text == "-1").unwrap();
    assert_eq!(p.colors(neg, 5).1, 0xb62938);
}

#[test]
fn trial_layouts_preserve_all_lessons_and_print_rows() {
    use jadwali::document;
    let mut a = School::demo();
    for i in 6..29 {
        let mut class = a.classes[i % 6].clone();
        class.name = format!("شعبة {i}");
        a.classes.push(class);
    }
    a.periods = 12;
    let last = Lesson {
        c: 28,
        k: a.days[0] * 16 + 11,
        ..a.lessons[0]
    };
    a.lessons.push(last);
    for (model, groups) in [(4, 5), (5, 4), (6, 2)] {
        let weeks = if model == 6 { 4 } else { 1 };
        let mut o = Options {
            model,
            weeks: 4,
            date: "2026-12-27".into(),
            ..Default::default()
        };
        let p = build(&a, "all", 0, &o);
        assert_eq!(p.len(), groups * weeks);
        for (week, sheets) in p.chunks_exact(groups).enumerate() {
            let mut seen = std::collections::HashMap::new();
            for part in sheets {
                assert_eq!(part.week, week);
                if week == 3 {
                    assert!(part.details.contains("٢٠٢٧/٠١/١٧"))
                }
                for cell in part.rows.iter().flatten() {
                    if let Some(l) = cell.lesson {
                        *seen.entry(l).or_insert(0) += 1;
                    }
                }
                for paper in 0..3 {
                    o.paper = paper;
                    let mut actual = vec![];
                    for sub in document::split(part, &o) {
                        let h = part.header_rows();
                        assert_eq!(&sub.rows[..h], (0..h).collect::<Vec<_>>());
                        actual.extend_from_slice(&sub.rows[h..]);
                    }
                    assert_eq!(
                        actual,
                        (part.header_rows()..part.rows.len()).collect::<Vec<_>>()
                    );
                }
            }
            assert_eq!(seen.len(), a.lessons.len());
            assert!(seen.values().all(|&n| n == if model == 4 { 2 } else { 1 }));
        }
        let file = String::from_utf8(csv(&p)).unwrap();
        let rows: Vec<_> = file.split("\r\n").collect();
        assert_eq!(
            rows.len(),
            1 + a.days.len() * weeks * if model == 6 { 29 } else { 12 }
        );
        assert_eq!(
            rows[0].split(',').count(),
            match model {
                4 => 60,
                5 => 31,
                _ => 15,
            }
        );
        assert!(file.contains("شعبة 28") && file.contains("الثانية عشرة"));
        assert_eq!(file.matches("\"اليوم\"").count(), 1);
    }
}

#[test]
fn teacher_allocation_totals_include_unassigned_and_never_repeat() {
    let mut a = School::demo();
    a.teachers[0].subjects = (0..a.subjects.len()).collect();
    let mut extra = a.teachers[0].clone();
    extra.name = "بدون مادة".into();
    extra.subjects.clear();
    a.teachers.push(extra);
    let p = &build(&a, "allocations", 0, &Options::default())[0];
    let mut teacher = None;
    let mut counted = 0;
    let mut seen = std::collections::BTreeSet::new();
    let mut pairs = std::collections::BTreeSet::new();
    assert_eq!(p.rows[0].len(), a.classes.len() + 4);
    assert_eq!(p.rows[0][1].text, "المادة");
    for row in &p.rows[1..p.rows.len() - 1] {
        if !row[0].text.is_empty() {
            let t = a
                .teachers
                .iter()
                .position(|t| t.name == row[0].text)
                .unwrap();
            assert!(seen.insert(t));
            teacher = Some(t);
            assert_eq!(row[2].text, a.teachers[t].load.to_string());
            assert_eq!(
                row[p.total()].text,
                a.lessons.iter().filter(|l| l.t == t).count().to_string()
            );
        } else {
            assert!(row[2].text.is_empty() && row[p.total()].text.is_empty());
        }
        assert!(!row[1].text.is_empty() && pairs.insert((teacher.unwrap(), row[1].text.clone())));
        for c in 0..a.classes.len() {
            let v = a
                .lessons
                .iter()
                .filter(|l| {
                    l.t == teacher.unwrap() && l.c == c && a.subjects[l.s].name == row[1].text
                })
                .count();
            assert_eq!(
                row[c + 3].text,
                if v == 0 { String::new() } else { v.to_string() }
            );
            counted += v;
        }
    }
    assert_eq!(seen.len(), a.teachers.len());
    assert_eq!(counted, a.lessons.len());
    assert_eq!(
        p.rows.last().unwrap()[p.total()].text,
        a.lessons.len().to_string()
    );
    for _ in 0..2 {
        a.classes.extend(a.classes.clone());
    }
    for paper in 0..3 {
        let o = Options {
            paper,
            ..Options::default()
        };
        let docs = build(&a, "allocations", 0, &o);
        let p = &docs[0];
        let pages = jadwali::document::split(p, &o);
        assert!(pages.len() > 1);
        let mut seen = std::collections::BTreeSet::new();
        for page in pages {
            assert_eq!(&page.cols[..3], &[0, 1, 2]);
            assert_eq!(page.cols.last(), Some(&p.total()));
            for c in page.cols {
                for &r in &page.rows {
                    seen.insert((r, c));
                }
            }
        }
        assert_eq!(seen.len(), p.rows.len() * p.rows[0].len());
        assert!(jadwali::document::pdf(&docs, &o).starts_with(b"%PDF"));
        assert!(jadwali::office::excel(&docs, &o)
            .unwrap()
            .starts_with(b"PK"));
        assert!(jadwali::office::word(&docs, &o).unwrap().starts_with(b"PK"));
    }
}

#[test]
fn teacher_blocks_are_distinct_and_include_empty_cells() {
    let a = School::demo();
    let mut colours = std::collections::BTreeSet::new();
    let p = &build(&a, "allocations", 0, &Options::default())[0];
    let mut selected = None;
    for (i, row) in p.rows.iter().enumerate().take(p.rows.len() - 1).skip(1) {
        let color = p.daycolors[i].unwrap();
        if !row[0].text.is_empty() {
            assert!(colours.insert(color));
            selected = Some(color);
        }
        assert_eq!(selected, Some(color));
        for c in 0..row.len() {
            let (background, ink) = p.colors(i, c);
            assert_ne!(background, 0xffffff);
            assert_ne!(background, ink);
        }
    }
    assert_eq!(colours.len(), a.teachers.len());
}

#[test]
fn print_school_cards_by_whole_days_and_complete_class_groups() {
    use jadwali::document::split;
    let mut a = School::sample();
    for paper in 0..3 {
        let o = Options {
            paper,
            model: 3,
            ..Default::default()
        };
        assert_eq!(split(&build(&a, "all", 0, &o)[0], &o).len(), 1);
    }
    for i in 6..29 {
        let mut c = a.classes[i % 6].clone();
        c.name = format!("صف {i}");
        a.classes.push(c);
    }
    a.days = (0..7).collect();
    a.periods = 12;
    a.times.clear();
    for c in &mut a.classes {
        c.limits = [12; 7];
    }
    for paper in 0..3 {
        let o = Options {
            paper,
            model: 3,
            weeks: 2,
            ..Default::default()
        };
        for kind in ["teacher", "class"] {
            assert_eq!(split(&build(&a, kind, 0, &o)[0], &o).len(), 1);
        }
        let p = build(&a, "all", 0, &o);
        assert_eq!(p.len(), 2);
        for page in p {
            let sheets = split(&page, &o);
            assert!(sheets.len() > 2);
            let mut seen = std::collections::HashSet::new();
            for s in &sheets {
                assert_eq!(s.rows[0], 0);
                assert_eq!(&s.cols[..2], &[0, 1]);
                assert!(page.starts.contains(&s.rows[1]));
                assert_eq!((s.rows.len() - 1) % 12, 0);
                assert!(s.cols.len() > 2 && o.size().0 / s.cols.len() as f32 >= 70.);
                for &r in &s.rows[1..] {
                    for &c in &s.cols[2..] {
                        assert!(seen.insert((r, c)));
                    }
                }
            }
            assert_eq!(seen.len(), 7 * 12 * 29);
        }
    }
}

#[test]
fn teacher_load_counts_all_assignments_even_with_double_bookings() {
    let mut a = School::sample();
    let mut copy = a.lessons[0];
    copy.c = (copy.c + 1) % a.classes.len();
    a.lessons.push(copy);
    let o = Options::default();
    let p = build(&a, "allocations", 0, &o).remove(0);
    for (t, teacher) in a.teachers.iter().enumerate() {
        let row = p.rows.iter().find(|r| r[0].text == teacher.name).unwrap();
        assert_eq!(row[2].text, teacher.load.to_string());
        assert_eq!(
            row.last().unwrap().text,
            a.lessons.iter().filter(|l| l.t == t).count().to_string()
        );
    }
    let needs = build(&a, "needs", 0, &o).remove(0);
    assert_eq!(
        needs.rows.last().unwrap()[4].text,
        a.lessons.len().to_string()
    );
}

#[test]
fn portrait_keeps_the_six_grades_and_whole_teacher_blocks() {
    let mut a = School::demo();
    let o = Options {
        paper: 1,
        ..Default::default()
    };
    for copies in 0..2 {
        if copies > 0 {
            let teachers = a.teachers.clone();
            for i in 0..5 {
                for mut t in teachers.clone() {
                    t.name = format!("{} {i}", t.name);
                    a.teachers.push(t);
                }
            }
        }
        let p = build(&a, "allocations", 0, &o).remove(0);
        let sheets = jadwali::document::split(&p, &o);
        if copies == 0 {
            assert_eq!(sheets.len(), 1)
        } else {
            assert!(sheets.len() > 1)
        }
        let mut data = Vec::new();
        for s in sheets {
            assert_eq!(s.cols, (0..10).collect::<Vec<_>>());
            assert!(!p.rows[s.rows[1]][0].text.is_empty());
            // No block in this fixture needs to shrink past twelve points.
            assert!((s.rows.len() - 2) as f32 * 12. + 167. <= o.size().1 + 0.1);
            data.extend_from_slice(&s.rows[1..s.rows.len() - 1]);
        }
        assert_eq!(data, (1..p.rows.len() - 1).collect::<Vec<_>>());
    }
}
