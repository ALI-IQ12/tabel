//! Reproduce the scrolled Android layouts and a wide school print sample.
use jadwali::{document, model::*, render::Fonts, reports, solver::check_change, Native};
fn main() {
    std::fs::create_dir_all("target/tables").unwrap();
    let mut fonts = Fonts::default();
    for (kind, w, h, dx, dy, label) in [
        ("allocations", 390., 738., 0., 0., "allocations"),
        ("allocations", 390., 738., 500., 220., "allocations-scroll"),
        ("matrix", 365., 690., 500., 206., "matrix"),
        ("needs", 320., 626., 450., 220.6, "needs"),
        ("needs", 390., 740., 0., 0., "needsall"),
        ("teacher", 390., 685., 500., 300., "teacher"),
        ("class", 390., 685., 0., 196., "class"),
        ("allocations", 390., 775., 0., 0., "teachers"),
        ("all", 390., 790., 0., 0., "gallery"),
    ] {
        let mut ui = Native::with_test_school();
        if label == "needs" {
            ui.dispatch("value:scale:140");
        }
        if kind == "all" {
            ui.dispatch("nav:reports")
        } else {
            ui.dispatch(&format!("rep:{kind}"));
        }
        if label == "matrix" || label == "teacher" {
            ui.dispatch("theme:1");
        }
        for i in 0..3 {
            if i == 1 {
                ui.drag(dx, -dy);
            }
            let p = ui.render(&mut fonts, w, h, 1.5);
            if i == 2 {
                p.save_png(format!("target/tables/{label}.png")).unwrap();
            }
        }
    }

    let school = School::demo();
    let (l, m) = school
        .lessons
        .iter()
        .filter(|l| l.c == 0 && l.k < 5)
        .find_map(|l| {
            school
                .lessons
                .iter()
                .find(|m| {
                    m.c == 0
                        && m.s != l.s
                        && m.k < 5
                        && check_change(
                            &school,
                            &[(0, l.k), (0, m.k)],
                            &[Lesson { k: m.k, ..*l }, Lesson { k: l.k, ..**m }],
                        )
                        .is_ok()
                })
                .map(|m| (*l, *m))
        })
        .unwrap();
    for (label, cmd, dist) in [
        ("swap", "rep:class", 214.),
        ("weekly", "nav:week", 308.),
        ("full", "openfull", 452.),
    ] {
        let mut ui = Native::with_test_school();
        ui.dispatch(cmd);
        if label == "weekly" {
            ui.dispatch("toggle-swap");
        }
        ui.dispatch(&format!("cell:0:{}", l.k));
        let mut draw = |ui: &mut Native| ui.render(&mut fonts, 390., 755., 1.5);
        draw(&mut ui);
        ui.drag(0., -dist);
        draw(&mut ui)
            .save_png(format!("target/tables/{label}.png"))
            .unwrap();
        if label == "swap" {
            ui.dispatch(&format!("cell:0:{}", m.k));
            ui.dismiss();
            draw(&mut ui).save_png("target/tables/undo.png").unwrap();
        }
    }
    let mut a = School::sample();
    let base = a.clone();
    for (section, family) in [("ب", "الراوي"), ("ج", "التميمي")] {
        let addition = a.teachers.len();
        let classes = a.classes.len();
        for mut c in base.classes.clone() {
            c.name = format!("{} / {section}", c.name.split_once(" / ").unwrap().0);
            a.classes.push(c);
        }
        for mut t in base.teachers.clone() {
            t.name = format!("{} {family}", t.name.split_once(' ').unwrap().0);
            for c in &mut t.classes {
                *c += classes;
            }
            for (c, _) in &mut t.allowed {
                *c += classes;
            }
            a.teachers.push(t);
        }
        for mut l in base.lessons.clone() {
            l.c += classes;
            l.t += addition;
            a.lessons.push(l);
        }
    }
    assert!(a.verify());
    let opt = reports::Options {
        model: 3,
        paper: 1,
        ..Default::default()
    };
    let pages = reports::build(&a, "all", 0, &opt);
    assert_eq!(document::split(&pages[0], &opt).len(), 3);
    std::fs::write("target/tables/18-classes.pdf", document::pdf(&pages, &opt)).unwrap();
}
