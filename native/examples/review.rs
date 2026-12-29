//! Capture native, non-interactive QA renders of the real comparison flow.
use jadwali::{
    model::{School, Store, Version},
    render::Fonts,
    Native,
};
use std::time::{Duration, Instant};
fn main() {
    let mut f = Fonts::default();
    let mut store = Store {
        school: School::sample(),
        ..Default::default()
    };
    store.school.approved = false;
    let original = store.school.clone();
    store.school.lessons.truncate(171);
    store.versions.push(Version {
        school: original,
        title: "الأسبوع السابق".into(),
        date: String::new(),
    }.into());
    let mut ui = Native::new(&serde_json::to_string(&store).unwrap());
    let mut render = |ui: &mut Native, id: &str| {
        ui.render(&mut f, 390., 844., 1.)
            .save_png(format!("target/qa-{id}.png"))
            .unwrap();
    };
    for cmd in [
        "nav:distribute",
        "comparesearch",
        "set:seconds:30",
        "deepsearch",
    ] {
        ui.dispatch(cmd);
    }
    assert!(ui.busy());
    let until = Instant::now() + Duration::from_secs(100);
    while ui.busy() && Instant::now() < until {
        ui.tick();
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        std::thread::sleep(Duration::from_millis(3));
    }
    assert!(
        !ui.busy(),
        "three 30-second profiles exceeded the search budget"
    );
    let before = ui.snapshot();
    render(&mut ui, "profiles");
    ui.dispatch("profile:0");
    render(&mut ui, "changes");
    ui.dispatch("open:walk");
    ui.dispatch("walk:next");
    ui.dispatch("walk:play");
    render(&mut ui, "walk");
    for cmd in ["back", "back", "back"] {
        ui.dispatch(cmd);
    }
    assert_eq!(ui.snapshot(), before);
    for cmd in ["theme:1", "nav:archive", "open:compare:0"] {
        ui.dispatch(cmd);
    }
    render(&mut ui, "archive");
    ui.dispatch("back");
    for (kind, cmd) in [
        ("teacher", "theme:0"),
        ("class", "theme:1"),
        ("allocations", "theme:1"),
        ("needs", "theme:0"),
        ("matrix", "theme:0"),
        ("all", "theme:0"),
    ] {
        ui.dispatch(cmd);
        ui.dispatch("nav:reports");
        ui.dispatch(&format!("rep:{kind}"));
        if kind == "teacher" {
            ui.dispatch("value:t:1");
        }
        render(&mut ui, kind);
    }
    ui.dispatch("fresh");
    ui.dispatch("rep:teacher");
    render(&mut ui, "empty-teacher");
}
