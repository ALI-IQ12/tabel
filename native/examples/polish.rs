//! Reproducible captures from the Android renderer using the sample school.
use jadwali::{model::*, render::Fonts, solver::check_change, Native};
fn main() {
    let mut fonts = Fonts::default();
    let mut capture = |ui: &mut Native, id: &str, delta: f32| {
        ui.render(&mut fonts, 390., 844., 1.);
        ui.drag(0., -delta);
        ui.render(&mut fonts, 390., 844., 2.)
            .save_png(format!("target/p-{id}.png"))
            .unwrap();
    };
    let mut ui = Native::with_test_school();
    ui.dispatch("weekday:0");
    capture(&mut ui, "home", 0.);
    capture(&mut ui, "home2", 615.);
    for (name, cmds, delta) in [
        ("quality", &["nav:home", "flip:homequality"][..], 560.),
        ("data", &["nav:setup"], 190.),
        ("teacheredit", &["nav:teachers", "open:teacher:1"], 0.),
        ("colors", &["nav:settings", "open:look", "swatch:0"], 455.),
        ("week", &["nav:week"], 0.),
        ("key", &["nav:week", "highlight:1"], 950.),
        ("templates", &["rep:all"], 0.),
        ("class", &["rep:class"], 0.),
        ("teacher", &["theme:1", "rep:teacher"], 0.),
        ("load", &["rep:allocations"], 0.),
        ("loadnight", &["theme:1", "rep:allocations"], 0.),
        ("library", &["nav:reports"], 205.),
        ("reportfull", &["openfull"], 0.),
        ("amoled", &["theme:1", "nav:settings"], 0.),
    ] {
        let mut ui = Native::with_test_school();
        for cmd in cmds {
            ui.dispatch(cmd);
        }
        capture(&mut ui, name, delta);
    }
    let a = School::demo();
    let (l, m) = a
        .lessons
        .iter()
        .filter(|l| l.c == 0 && l.k < 5)
        .find_map(|l| {
            a.lessons
                .iter()
                .find(|m| {
                    m.c == 0
                        && m.s != l.s
                        && m.k < 5
                        && check_change(
                            &a,
                            &[(0, l.k), (0, m.k)],
                            &[Lesson { k: m.k, ..*l }, Lesson { k: l.k, ..**m }],
                        )
                        .is_ok()
                })
                .map(|m| (*l, *m))
        })
        .unwrap();
    eprintln!("selected {l:?}, target {m:?}");
    for (name, cmd, offset) in [
        ("week-swap", "nav:week", 200.),
        ("all-swap", "openfull", 230.),
    ] {
        let mut ui = Native::with_test_school();
        ui.dispatch(cmd);
        if name == "week-swap" {
            ui.dispatch("toggle-swap");
        }
        ui.dispatch(&format!("cell:0:{}", l.k));
        capture(&mut ui, name, offset);
        ui.dispatch(&format!("cell:0:{}", m.k));
        if name == "week-swap" {
            capture(&mut ui, "confirm", 0.);
            ui.dispatch("clear-pair");
            capture(&mut ui, "cancel", 0.);
        }
    }
    let mut store = Store {
        school: School::sample(),
        ..Default::default()
    };
    store.school.lessons.truncate(171);
    let mut ui = Native::new(&serde_json::to_string(&store).unwrap());
    for cmd in [
        "nav:distribute",
        "method:0",
        "set:budget:2",
        "checkdist",
        "start",
    ] {
        ui.dispatch(cmd);
    }
    assert!(ui.busy());
    let start = std::time::Instant::now();
    while ui.busy() && start.elapsed().as_secs() < 60 {
        ui.tick();
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    capture(&mut ui, "result", 0.);
    ui.dispatch("open:changes");
    capture(&mut ui, "review", 0.);
    ui.dispatch("apply");
    capture(&mut ui, "applied", 0.);
    let mut saved = Native::new(&ui.snapshot());
    saved.dispatch("rep:allocations");
    assert_eq!(
        saved.report()[0].rows.last().unwrap().last().unwrap().text,
        "180"
    );
}
