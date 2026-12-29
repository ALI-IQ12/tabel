//! Render the tested routes using the same board as the native Android activity.
use jadwali::{render::Fonts, Native};
fn main() {
    let mut fonts = Fonts::default();
    for (name, subject_delta) in [("deficit", 0), ("local-deficit", 1)] {
        let mut data = jadwali::model::Store::default();
        data.school = jadwali::model::School::sample();
        data.school.classes[0].goals[0] += 1;
        data.school.classes[1].goals[0] -= subject_delta;
        data.school.lessons.clear();
        data.school.approved = false;
        let mut preview = Native::new(&serde_json::to_string(&data).unwrap());
        preview.dispatch("nav:distribute");
        preview.dispatch("open:deep");
        assert!(!preview.busy());
        preview
            .render(&mut fonts, 390., 844., 2.)
            .save_png(format!("target/test-{name}.png"))
            .unwrap();
    }
    for (name, actions) in [
        (
            "subjects",
            &[
                "nav:teachers",
                "open:teacher:0",
                "flip:expand1",
                "grade:1:all",
            ][..],
        ),
        ("classgroups", &["nav:classes", "flip:group0"]),
        (
            "subjectedit",
            &["nav:subjects", "open:subject:0", "set:morning:2"],
        ),
        ("backup", &["nav:backup"]),
        ("restore", &["nav:backup", "restore"]),
        ("reports", &["theme:1", "nav:reports"]),
        ("allocations", &["theme:1", "rep:allocations"]),
        ("needs", &["rep:needs"]),
        ("matrix", &["rep:matrix"]),
        ("teacher", &["rep:teacher", "value:t:1"]),
        ("night", &["theme:1", "nav:settings"]),
        ("class", &["theme:1", "rep:class"]),
        (
            "availability",
            &[
                "theme:1",
                "nav:availability",
                "select-day:0",
                "availability-set:block",
                "select-period:1",
            ],
        ),
    ] {
        let mut ui = Native::with_test_school();
        for act in actions {
            if *act == "restore" {
                let content = ui.snapshot();
                std::fs::write("target/qa-copy.json", &content).unwrap();
                ui.import(&content);
            } else {
                ui.dispatch(act);
            }
        }
        ui.render(&mut fonts, 390., 844., 1.)
            .save_png(format!("target/test-{name}.png"))
            .unwrap();
    }
}
