use jadwali::{model::*, render::Fonts, solver::*, Native};
fn saved(ui: &Native) -> Store {
    serde_json::from_str(&ui.snapshot()).unwrap()
}
fn actions(ui: &mut Native, items: &[&str]) {
    for &s in items {
        ui.dispatch(s)
    }
}
fn edit(ui: &mut Native, id: &str, val: &str) {
    ui.dispatch(&format!("edit:{id}"));
    assert_eq!(ui.edit_request().unwrap().key, id);
    ui.finish_edit(Some(val));
}
#[test]
fn ui_session() {
    let mut u = Native::with_test_school();
    let mut fonts = Fonts::default();
    u.render(&mut fonts, 390., 882., 1.);
    u.tap(120., 833.);
    u.render(&mut fonts, 390., 882., 1.);
    u.tap(313., 230.);
    assert_eq!(u.report()[0].kind, "all");
    actions(
        &mut u,
        &["option:model:3", "option:weeks:4", "open:document"],
    );
    edit(&mut u, "manager", "حسن");
    edit(&mut u, "date", "2024/12/25");
    edit(&mut u, "number", "3");
    u.dispatch("document");
    let v = Native::new(&u.snapshot());
    let db = saved(&v);
    assert_eq!(db.report.manager, "حسن");
    assert_eq!(db.report.weeks, 4);
    assert_eq!(db.report.model, 3);
    let pages = u.report();
    assert_eq!(pages.len(), 4);
    assert!(pages[1].details.contains("٢٠٢٥/٠١/٠١"));
    assert!(pages[1].footer.contains("حسن"));
    for kind in ["allocations", "needs", "matrix", "all", "teacher", "class"] {
        u.dispatch(&format!("rep:{kind}"));
        for j in 0..4 {
            u.dispatch("open:output");
            u.dispatch(&format!("option:format:{j}"));
            u.dispatch("write");
            let d = u.outgoing.take().unwrap();
            assert!(d
                .data
                .starts_with([b"%PDF".as_slice(), b"PK", b"PK", b"\xef\xbb\xbf"][j]));
        }
    }
}
#[test]
fn review_change_undo() {
    let mut ui = Native::with_test_school();
    let before = saved(&ui).school;
    ui.dispatch("rep:all");
    ui.dispatch("cell:0:0");
    assert_eq!(saved(&ui).school, before);
    let mut pair = None;
    for l in &before.lessons {
        for m in &before.lessons {
            if l.c == m.c
                && l.s != m.s
                && check_change(
                    &before,
                    &[(l.c, l.k), (m.c, m.k)],
                    &[Lesson { k: m.k, ..*l }, Lesson { k: l.k, ..*m }],
                )
                .is_ok()
            {
                pair = Some((*l, *m));
                break;
            }
        }
        if pair.is_some() {
            break;
        }
    }
    let (l, m) = pair.unwrap();
    ui.dispatch(&format!("cell:{}:{}", l.c, l.k));
    ui.dispatch(&format!("cell:{}:{}", (l.c + 1) % 6, m.k));
    assert_eq!(saved(&ui).school, before);
    ui.dispatch("retry");
    ui.dispatch(&format!("cell:{}:{}", m.c, m.k));
    let after = saved(&ui).school;
    assert_ne!(after, before);
    assert!(conflicts(&after, false).is_empty());
    ui.dispatch("undo");
    assert_eq!(saved(&ui).school, before);
    ui.dispatch("redo");
    assert_eq!(saved(&ui).school, after);
}
#[test]
fn edit_block_and_restore() {
    let mut u = Native::with_test_school();
    let orig = u.snapshot();
    actions(
        &mut u,
        &[
            "nav:availability",
            "value:t:1",
            "select-day:2",
            "availability-set:block",
        ],
    );
    let db = saved(&u);
    assert_eq!(db.school.rule(0, 1), (6, vec![0, 1, 3, 4]));
    assert_eq!(db.school.teachers[1].off.len(), 7);
    actions(&mut u, &["nav:matrix", "set:g0_0:8", "matrix"]);
    assert_eq!(saved(&u).school.want(), 181);
    actions(&mut u, &["nav:subjects", "block:3:0"]);
    assert!(saved(&u).school.subjects[3].blocked.contains(&0));
    u.import(&orig);
    assert_eq!(saved(&u).school.want(), 181);
    u.dispatch("applyimport");
    assert_eq!(saved(&u).school, School::demo());
}
#[test]
fn school_from_scratch() {
    let mut ui = Native::with_test_school();
    actions(&mut ui, &["fresh", "nav:classes", "open:class:new"]);
    edit(&mut ui, "name", "الأول / أ");
    ui.dispatch("submit");
    actions(&mut ui, &["nav:subjects", "open:subject:new"]);
    edit(&mut ui, "name", "علوم");
    ui.dispatch("submit");
    actions(&mut ui, &["nav:teachers", "open:teacher:new"]);
    edit(&mut ui, "name", "أحمد");
    actions(
        &mut ui,
        &[
            "flip:expand0",
            "grade:0:all",
            "submit",
            "nav:matrix",
            "set:g0_0:5",
            "matrix",
            "nav:distribute",
            "method:0",
            "checkdist",
            "start",
        ],
    );
    let cutoff = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while ui.busy() && std::time::Instant::now() < cutoff {
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        std::thread::sleep(std::time::Duration::from_millis(2));
        ui.tick();
    }
    assert!(!ui.busy());
    assert!(saved(&ui).school.lessons.is_empty());
    ui.dispatch("open:changes");
    ui.dispatch("apply");
    let a = saved(&ui).school;
    assert_eq!(a.lessons.len(), 5);
    assert!(conflicts(&a, false).is_empty());
}
#[test]
fn recovery_file_preserves_last_school() {
    use jadwali::storage::LocalStore;
    let root = std::env::temp_dir().join(format!("jadwali-store-test-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let file = LocalStore::new(&root);
    let mut ui = Native::with_test_school();
    let old = ui.snapshot();
    ui.dispatch("fresh");
    file.save(&ui.snapshot(), ui.emergency.as_deref()).unwrap();
    ui.saved();
    assert_eq!(file.previous().unwrap(), old);
    assert_eq!(file.read().unwrap(), ui.snapshot());
    ui.import(&file.previous().unwrap());
    assert_eq!(saved(&ui).school.want(), 0);
    ui.dispatch("applyimport");
    assert_eq!(saved(&ui).school.want(), 180);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn trial_is_read_only() {
    let mut ui = Native::with_test_school();
    let before = ui.snapshot();
    for i in 0..4 {
        actions(
            &mut ui,
            &["nav:whatif", &format!("set:kind:{i}"), "scenario", "start"],
        );
        for _ in 0..240 {
            if !ui.busy() {
                break;
            }
            ui.tick()
        }
        assert!(!ui.busy());
        ui.dispatch("open:changes");
        ui.dispatch("apply");
        assert_eq!(before, ui.snapshot());
        ui.dispatch("close")
    }
}
#[test]
fn small_and_large_screens() {
    let mut fonts = Fonts::default();
    for (w, h) in [(339., 620.), (882., 390.), (710., 850.)] {
        let mut ui = Native::with_test_school();
        for (id, _, _) in jadwali::NAV {
            ui.dispatch(&format!("nav:{id}"));
            ui.render(&mut fonts, w, h, 0.5);
            ui.drag(200., -740.);
            ui.render(&mut fonts, w, h, 0.5);
        }
        for cmd in [
            "rep:all",
            "full",
            "option:model:1",
            "option:model:2",
            "option:model:3",
            "option:weeks:4",
            "open:output",
            "back",
            "rep:allocations",
            "rep:matrix",
            "rep:needs",
            "rep:teacher",
            "rep:class",
        ] {
            ui.dispatch(cmd);
            ui.render(&mut fonts, w, h, 0.5);
            ui.drag(62., -600.);
            ui.render(&mut fonts, w, h, 0.5);
        }
    }
}
#[test]
fn shared_subject_color() {
    let mut ui = Native::with_test_school();
    actions(
        &mut ui,
        &[
            "nav:subjects",
            "open:subject:1",
            "set:tint:6",
            "submit",
            "color:7",
            "value:scale:140",
        ],
    );
    let mut restored = Native::new(&ui.snapshot());
    let data = saved(&restored);
    assert_eq!(data.hue, 7);
    assert_eq!(data.school.subjects[1].tint, Some(0xf5dce7));
    actions(&mut restored, &["rep:all", "option:model:3"]);
    let p = restored.report();
    assert_eq!(p[0].rows[1][2].bg, Some(0xf5dce7));
}
#[test]
fn rejected_import_and_damaged_options() {
    let mut ui = Native::with_test_school();
    let before = ui.snapshot();
    let mut bad: serde_json::Value = serde_json::from_str(&before).unwrap();
    bad["report"]["weeks"] = 56.into();
    ui.import(&bad.to_string());
    ui.dispatch("applyimport");
    assert_eq!(before, ui.snapshot());
}
#[test]
fn scoped_ban_does_not_erase_another_scope() {
    let mut ui = Native::with_test_school();
    actions(
        &mut ui,
        &[
            "nav:availability",
            "value:t:1",
            "value:scope-c:1",
            "value:scope-s:2",
            "select-day:2",
            "availability-set:block",
        ],
    );
    let a = saved(&ui).school;
    assert_eq!(a.rule(0, 1).0, 6);
    assert_eq!(a.rule(1, 1).0, 2);
    assert_eq!(a.teachers[1].scoped.len(), 7);
    assert!(a.teachers[1].off.is_empty());
}

#[test]
fn touch_report_models_weeks_preview_and_export() {
    let mut u = Native::with_test_school();
    let mut f = Fonts::default();
    let mut press = |ui: &mut Native, x, y| {
        ui.render(&mut f, 390., 882., 1.);
        ui.tap(x, y);
    };
    press(&mut u, 99., 288.);
    for (x, y, id) in [
        (301., 237., 1),
        (194., 237., 2),
        (80., 237., 3),
        (301., 313., 4),
        (194., 313., 5),
        (80., 313., 6),
    ] {
        press(&mut u, x, y);
        assert_eq!(u.report()[0].model, id, "model hit at {x}/{y}");
        assert_eq!(saved(&Native::new(&u.snapshot())).report.model, id);
    }
    press(&mut u, 192., 374.);
    press(&mut u, 196., 273.);
    assert_eq!(u.report().len(), 4);
    let before = u.snapshot();
    press(&mut u, 302., 477.);
    press(&mut u, 192., 713.);
    assert!(u.outgoing.is_none(), "preview must not save");
    press(&mut u, 30., 30.);
    u.drag(145., -460.);
    press(&mut u, 75., 30.);
    press(&mut u, 100., 838.);
    let data = u.outgoing.take().expect("save preview");
    assert!(data.data.starts_with(b"%PDF") && !data.view);
    assert_eq!(u.snapshot(), before);
    press(&mut u, 302., 477.);
    press(&mut u, 60., 590.);
    assert_eq!(saved(&u).report.format, 3);
    press(&mut u, 192., 770.);
    let csv = u.outgoing.take().expect("save CSV through export sheet");
    assert!(csv.name.ends_with(".csv"));
    assert_eq!(csv.data, jadwali::reports::csv(&u.report()));
}

#[test]
fn report_open_scrolls_to_export_at_all_gallery_widths() {
    let mut fonts = Fonts::default();
    for (w, h) in [(340., 700.), (628., 620.), (1090., 700.), (1200., 620.)] {
        let mut ui = Native::with_test_school();
        ui.dispatch("rep:needs");
        ui.render(&mut fonts, w, h, 1.);
        ui.tap(w / 2., 86.);
        ui.render(&mut fonts, w, h, 1.);
        ui.tap(w / 2., h - 45.);
        let file = ui.outgoing.take().expect("visible PDF export");
        assert_eq!(file.name, "Jadwali-needs.pdf");
    }
}

#[test]
fn print_view_uses_print_data_and_disallows_unintended_mutations() {
    let mut fonts = Fonts::default();
    let mut ui = Native::with_test_school();
    for kind in ["teacher", "class", "all", "allocations", "needs", "matrix"] {
        ui.dispatch(&format!("rep:{kind}"));
        ui.dispatch("open:output");
        let saved = ui.snapshot();
        ui.dispatch("preview");
        for (w, h) in [(390., 882.), (882., 390.)] {
            for cmd in ["bigger", "bigger", "smaller"] {
                ui.dispatch(cmd);
                ui.render(&mut fonts, w, h, 0.6);
                ui.tap(w * 0.5, h * 0.5);
                ui.drag(400., -500.);
            }
        }
        assert_eq!(ui.snapshot(), saved);
        assert!(ui.outgoing.is_none());
        ui.dispatch("back");
        ui.render(&mut fonts, 390., 882., 1.);
        ui.tap(
            33.,
            if ["allocations", "needs", "matrix"].contains(&kind) {
                448.
            } else {
                388.
            },
        );
        assert!(ui.outgoing.is_none());
    }
}

#[test]
fn system_theme_changes_before_the_moon_button_is_tapped() {
    let mut ui = Native::with_test_school();
    let mut fonts = Fonts::default();
    ui.dispatch("nav:settings");
    ui.render(&mut fonts, 390., 882., 1.);
    ui.tap(78., 198.);
    assert!(saved(&ui).auto);
    ui.system_dark = true;
    ui.render(&mut fonts, 390., 882., 1.);
    ui.tap(83., 31.);
    let current = saved(&ui);
    assert!(!current.dark && !current.auto);
    ui.render(&mut fonts, 390., 882., 1.);
    ui.tap(83., 31.);
    assert!(saved(&ui).dark);
    for (x, n) in [
        (337., 0),
        (282., 13),
        (220., 12),
        (166., 15),
        (105., 19),
        (55., 16),
    ] {
        ui.render(&mut fonts, 390., 882., 0.75);
        ui.tap(x, 269.);
        assert_eq!(saved(&Native::new(&ui.snapshot())).hue, n);
    }
    ui.render(&mut fonts, 390., 882., 1.);
    assert!(!ui.snapshot().contains("\"font\":"));
    ui.dispatch("compact");
    ui.dispatch("motion");
    assert!(saved(&ui).compact && saved(&ui).still);
}

#[test]
fn daily_view_weekend_and_class_link_do_not_edit_schedule() {
    let mut fonts = Fonts::default();
    let mut ui = Native::with_test_school();
    let saved = ui.snapshot();
    ui.dispatch("open:calendar");
    edit(&mut ui, "home_date", "٢٦/١٢/٢٠٢٦");
    ui.dispatch("pickdate");
    let weekend = ui.render(&mut fonts, 390., 882., 1.);
    ui.dispatch("weekday:0");
    let school_day = ui.render(&mut fonts, 390., 882., 1.);
    assert!(weekend.data() != school_day.data());
    // The date now has a full row above the clickable class headings.
    ui.tap(212., 328.);
    let calendar = ui.render(&mut fonts, 390., 882., 1.);
    assert!(calendar.data() != school_day.data());
    ui.dispatch("close");
    assert!(ui.render(&mut fonts, 390., 882., 1.).data() == school_day.data());
    ui.tap(212., 366.);
    let class = ui.render(&mut fonts, 390., 882., 1.);
    ui.dispatch("find:week:2");
    assert!(class.data() == ui.render(&mut fonts, 390., 882., 1.).data());
    assert_eq!(ui.snapshot(), saved);
}

#[test]
fn report_picker_avoids_an_empty_week_and_still_allows_selecting_one() {
    let mut store = Store {
        school: School::sample(),
        ..Default::default()
    };
    let first = jadwali::reports::people(&store.school)[0];
    store.school.approved = false;
    store.school.lessons.retain(|l| l.t != first && l.c != 0);
    let mut ui = Native::new(&serde_json::to_string(&store).unwrap());
    let occupied = |ui: &Native| {
        ui.report()[0]
            .rows
            .iter()
            .flatten()
            .filter(|c| c.lesson.is_some())
            .count()
    };
    for (kind, id, empty) in [("class", "c", 0), ("teacher", "t", first)] {
        ui.dispatch(&format!("rep:{kind}"));
        assert!(occupied(&ui) > 0);
        ui.dispatch(&format!("open:pick:{id}"));
        ui.dispatch(&format!("value:{id}:{empty}"));
        assert_eq!(occupied(&ui), 0);
        ui.render(&mut Fonts::default(), 390., 844., 1.);
        ui.tap(180., 285.);
        ui.dispatch("back");
        assert_eq!(saved(&ui).school, store.school);
    }
}

#[test]
fn colored_class_cards_swap_by_touch_then_undo_and_export() {
    let mut ui = Native::with_test_school();
    let mut fonts = Fonts::default();
    let initial = saved(&ui).school;
    let (first, second) = initial
        .lessons
        .iter()
        .find_map(|l| {
            initial
                .lessons
                .iter()
                .find(|m| {
                    l.c == m.c
                        && l.s != m.s
                        && !l.lock
                        && !m.lock
                        && check_change(
                            &initial,
                            &[(l.c, l.k), (m.c, m.k)],
                            &[Lesson { k: m.k, ..*l }, Lesson { k: l.k, ..**m }],
                        )
                        .is_ok()
                })
                .map(|m| (*l, *m))
        })
        .unwrap();
    ui.dispatch("rep:class");
    ui.dispatch(&format!("value:c:{}", first.c));
    let report = jadwali::reports::csv(&ui.report());
    for (index, l) in [first, second].iter().enumerate() {
        let day = initial.days.iter().position(|d| *d == l.k / 16).unwrap();
        let w = 640.;
        let available = w - 80.;
        let x = w - 66. - (day as f32 + 0.5) * available / initial.days.len() as f32;
        let y = 391. + index as f32 * 28. + (l.k % 16) as f32 * 80.;
        ui.render(&mut fonts, w, 1000., 1.);
        ui.tap(x, y);
        if index == 0 {
            assert_eq!(saved(&ui).school, initial);
        }
    }
    let updated = saved(&ui).school;
    assert_eq!(updated.at(first.c, first.k).unwrap().s, second.s);
    assert_ne!(jadwali::reports::csv(&ui.report()), report);
    assert!(conflicts(&updated, false).is_empty());
    ui.render(&mut fonts, 640., 1000., 1.);
    ui.tap(320., 282.);
    assert_eq!(saved(&ui).school, initial);
    actions(&mut ui, &["open:output", "option:format:3", "write"]);
    assert_eq!(ui.outgoing.take().unwrap().data, report);
}

#[test]
fn scoped_periods_survive_edits_backup_and_class_changes() {
    let mut ui = Native::with_test_school();
    actions(
        &mut ui,
        &[
            "nav:subjects",
            "unfold:3",
            "set:banclass:1",
            "set:banday:2",
            "block:3:0",
        ],
    );
    let stored = saved(&ui);
    let s = &stored.school.subjects[3];
    assert!(s.forbidden(0, 1, 0));
    assert!(!s.forbidden(1, 1, 0) && !s.forbidden(0, 0, 0));
    let mut ui = Native::new(&ui.snapshot());
    actions(
        &mut ui,
        &[
            "nav:subjects",
            "open:subject:3",
            "set:banclass:2",
            "set:banday:0",
            "flip:ban-2-0-1",
            "set:banclass:0",
            "set:banday:3",
            "flip:ban-0-3-2",
            "flip:p4",
            "submit",
        ],
    );
    let mut a = saved(&ui).school;
    assert!(a.verify());
    let s = &a.subjects[3];
    assert!(s.forbidden(0, 1, 0));
    assert!(s.forbidden(1, 0, 1) && s.forbidden(1, 4, 1) && !s.forbidden(2, 4, 1));
    assert!(s.forbidden(0, 2, 2) && s.forbidden(3, 2, 2) && !s.forbidden(1, 1, 2));
    assert!(s.forbidden(2, 4, 4));
    a.lessons.clear();
    a.remove("class", 0).unwrap();
    assert!(!a.subjects[3].forbidden(0, 1, 0));
    assert!(a.subjects[3].forbidden(0, 3, 1));
    assert!(!a.subjects[3].forbidden(1, 3, 1));
}
