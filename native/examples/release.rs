//! Reproduce the primary-school regression with a disposable 181-lesson board.
#[path = "../tests/fixtures/weekly_181.rs"]
mod weekly;
use jadwali::{document, model::*, render::Fonts, reports, solver::*, Native};
use std::{
    fs,
    time::{Duration, Instant},
};
fn main() {
    let mut orig = weekly::fixture();
    for c in &mut orig.classes {
        c.limits = [7; 7];
    }
    assert_eq!(orig.capacity(), 181);
    let good = (0..200)
        .find_map(|i| {
            let mut a = orig.clone();
            a.lessons = attempt(&a, 4321 + i * 719, 1, true);
            (shortage(&a) == 0 && conflicts(&a, false).is_empty()).then_some(a)
        })
        .expect("test fixture solvable");
    let mut broken = good.clone();
    // Reproduce the holes on Sunday without changing the subject totals.
    for c in [0, 1, 3, 4] {
        let l = broken
            .lessons
            .iter_mut()
            .find(|l| l.c == c && l.k < 6 && !l.lock)
            .unwrap();
        l.k = 6;
    }
    assert_eq!(broken.outside_count(), 4);
    assert_eq!(broken.want(), broken.lessons.len());
    let store = Store {
        school: broken.clone(),
        ..Default::default()
    };
    let mut ui = Native::new(&serde_json::to_string(&store).unwrap());
    fs::create_dir_all("target/main/demo").unwrap();
    let mut f = Fonts::default();
    let mut shot = |ui: &mut Native, label: &str, w, h| {
        ui.render(&mut f, w, h, 1.5)
            .save_png(format!("target/main/demo/{label}.png"))
            .unwrap();
    };
    ui.dispatch("weekday:0");
    shot(&mut ui, "before", 390., 844.);
    ui.dispatch("repair-limits");
    shot(&mut ui, "preflight", 390., 844.);
    ui.dispatch("start");
    assert!(ui.busy(), "repair did not start");
    let start = Instant::now();
    while ui.busy() && start.elapsed() < Duration::from_secs(35) {
        ui.tick();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!ui.busy());
    let previous: Store = serde_json::from_str(&ui.snapshot()).unwrap();
    assert_eq!(previous.school, broken);
    ui.dispatch("open:changes");
    ui.dispatch("apply");
    let data: Store = serde_json::from_str(&ui.snapshot()).unwrap();
    let a = &data.school;
    assert_eq!(a.outside_count(), 0);
    assert_eq!(a.lessons.len(), 181);
    assert_eq!(shortage(a), 0);
    assert!(conflicts(a, false).is_empty());
    assert!(data.versions.iter().any(|v| v.school == broken));
    assert!(a
        .lessons
        .iter()
        .filter(|l| l.k % 16 == 6)
        .all(|l| l.c == 5 && l.k == 6));
    for c in 0..6 {
        for &d in &a.days {
            let n = 6 + usize::from(c == 5 && d == 0);
            for p in 0..n {
                assert!(a.at(c, d * 16 + p).is_some());
            }
        }
    }
    println!(
        "Verified Sunday repair, 181/181, full periods 1..6, one seventh, original archived. {:?}",
        start.elapsed()
    );
    ui.dispatch("nav:home");
    ui.dispatch("weekday:0");
    shot(&mut ui, "sunday", 390., 844.);
    ui.dispatch("nav:week");
    for (c, id) in [(0, "first"), (5, "sixth")] {
        ui.dispatch(&format!("value:c:{c}"));
        shot(&mut ui, id, 390., 844.);
        shot(&mut ui, &format!("{id}-small"), 350., 738.);
    }
    ui.dispatch("mode:teacher");
    ui.dispatch("value:t:0");
    shot(&mut ui, "week-teacher", 375., 790.);
    ui.dispatch("nav:school");
    shot(&mut ui, "school", 390., 844.);
    ui.dispatch("open:class:5");
    shot(&mut ui, "counter", 390., 844.);
    ui.dispatch("back");
    ui.dispatch("nav:settings");
    shot(&mut ui, "settings", 390., 844.);
    ui.dispatch("nav:reports");
    shot(&mut ui, "gallery", 390., 844.);
    ui.drag(0., -520.);
    shot(&mut ui, "gallery-scroll", 390., 844.);
    ui.dispatch("rep:class");
    shot(&mut ui, "class", 390., 844.);
    ui.dispatch("rep:allocations");
    shot(&mut ui, "teachers", 390., 844.);
    ui.dispatch("theme:1");
    shot(&mut ui, "night", 390., 844.);
    let o = reports::Options {
        paper: 1,
        ..Default::default()
    };
    let pages = ui.report();
    let sheets = document::split(&pages[0], &o);
    println!(
        "Portrait A4 sheets {} for {} data rows",
        sheets.len(),
        pages[0].rows.len() - 2
    );
    fs::write(
        "target/main/demo/Teacher-Load.pdf",
        document::pdf(&pages, &o),
    )
    .unwrap();
}
