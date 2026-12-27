//! Capture the actual rendered controls for inspection without changing any device.
use jadwali::{
    model::Store,
    render::Fonts,
    solver::{conflicts, shortage},
    Native,
};
#[path = "../tests/fixtures/weekly_181.rs"]
mod weekly_181;
fn main() {
    let mut fonts = Fonts::default();
    let store = Store {
        school: weekly_181::fixture(),
        ..Default::default()
    };
    let mut ui = Native::new(&serde_json::to_string(&store).unwrap());
    let mut shot = |ui: &mut Native, id: &str| {
        ui.render(&mut fonts, 390., 882., 1.)
            .save_png(format!("target/qa-{id}.png"))
            .unwrap();
    };
    for cmd in ["nav:distribute", "method:0", "set:budget:2"] {
        ui.dispatch(cmd)
    }
    shot(&mut ui, "week");
    ui.dispatch("drop:mode");
    shot(&mut ui, "options");
    ui.dispatch("back");
    ui.dispatch("checkdist");
    shot(&mut ui, "capacity");
    ui.dispatch("close");
    ui.dispatch("open:deep");
    shot(&mut ui, "ten");
    ui.dispatch("flip:advanced");
    shot(&mut ui, "advanced");
    ui.dispatch("flip:advanced");
    ui.dispatch("deepsearch");
    assert!(ui.busy());
    for _ in 0..8 {
        ui.tick()
    }
    shot(&mut ui, "progress");
    ui.dispatch("pause");
    assert!(!ui.busy());
    shot(&mut ui, "paused");
    ui.dispatch("resume");
    assert!(ui.busy());
    // The selected deep search is allowed 600 seconds. Emulated Android
    // may still be refining the result well past a 20-second host timeout.
    let start = std::time::Instant::now();
    let cutoff = start + std::time::Duration::from_secs(610);
    while ui.busy() && std::time::Instant::now() < cutoff {
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        std::thread::sleep(std::time::Duration::from_millis(2));
        if !ui.busy() {
            break;
        }
        ui.tick()
    }
    assert!(
        !ui.busy(),
        "search exceeded the selected 600 s plus 10 s grace"
    );
    println!(
        "Finished after resume in {:.2} seconds",
        start.elapsed().as_secs_f32()
    );
    shot(&mut ui, "result");
    ui.dispatch("open:why");
    shot(&mut ui, "details");
    ui.dispatch("back");
    let original = serde_json::from_str::<Store>(&ui.snapshot()).unwrap();
    assert_eq!(original.school, store.school);
    ui.dispatch("open:changes");
    ui.dispatch("apply");
    let result = serde_json::from_str::<Store>(&ui.snapshot())
        .unwrap()
        .school;
    assert_eq!(result.lessons.len(), 181);
    assert_eq!(shortage(&result), 0);
    assert!(conflicts(&result, false).is_empty());
    assert!(result.at(5, 6).is_some());
    assert!(store
        .school
        .lessons
        .iter()
        .filter(|l| l.lock)
        .all(|l| result.lessons.contains(l)));
    ui.dispatch("undo");
    assert_eq!(
        serde_json::from_str::<Store>(&ui.snapshot())
            .unwrap()
            .school,
        store.school
    );
    println!("181 of 181, valid, pins retained, Sunday period 7, apply and undo passed");
}
