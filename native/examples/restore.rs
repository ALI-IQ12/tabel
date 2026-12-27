//! Import an original JSON file into disposable storage, then round-trip
//! the restored schedule and every archive entry through a native restart.
use jadwali::{model::Store, render::Fonts, storage::LocalStore, Native};
use std::{fs, path::Path};
fn main() {
    let source = std::env::args()
        .nth(1)
        .expect("path to a local Jadwali JSON backup");
    let data = fs::read_to_string(source).unwrap();
    let dest = std::env::args()
        .nth(2)
        .expect("new, empty output directory");
    fs::create_dir(&dest).unwrap();
    let root = Path::new(&dest);
    let storage = LocalStore::new(root);
    let mut ui = Native::with_test_school();
    let before = ui.snapshot();
    let mut fonts = Fonts::default();
    let mut shot = |ui: &mut Native, name: &str| {
        ui.render(&mut fonts, 390., 844., 1.5)
            .save_png(root.join(format!("{name}.png")))
            .unwrap();
    };
    ui.dispatch("nav:backup");
    shot(&mut ui, "backup");
    ui.import(&data);
    shot(&mut ui, "preview");
    assert_eq!(before, ui.snapshot());
    ui.dispatch("close");
    assert_eq!(before, ui.snapshot());
    ui.import(&data);
    ui.dispatch("applyimport");
    shot(&mut ui, "restored");
    assert!(
        ui.dirty() && ui.emergency.is_some(),
        "No restore. Inspect preview.png"
    );
    storage
        .save(&ui.snapshot(), ui.emergency.as_deref())
        .unwrap();
    ui.saved();
    assert_eq!(storage.previous().unwrap(), before);
    let mut reopened = Native::new(&storage.read().unwrap());
    let restored: Store = serde_json::from_str(&reopened.snapshot()).unwrap();
    assert_eq!(ui.snapshot(), reopened.snapshot());
    println!(
        "Restored {} lessons in {} with {} archive entries",
        restored.school.lessons.len(),
        restored.school.year,
        restored.versions.len()
    );
    for v in &restored.versions {
        println!(
            "Archive {} · {} lessons",
            v.school.year,
            v.school.lessons.len()
        );
    }
    reopened.dispatch("rep:allocations");
    shot(&mut reopened, "teacher");
    let docs = reopened.report();
    assert_eq!(
        docs[0].rows.last().unwrap().last().unwrap().text,
        restored.school.lessons.len().to_string()
    );
    reopened.dispatch("nav:archive");
    shot(&mut reopened, "archive");
    reopened.dispatch("nav:backup");
    reopened.dispatch("export");
    let payload = reopened.outgoing.take().unwrap().data;
    let mut checked = Native::with_test_school();
    checked.import(std::str::from_utf8(&payload).unwrap());
    checked.dispatch("applyimport");
    assert_eq!(checked.snapshot(), reopened.snapshot());
    println!("Opening, cancel, restore, disk restart, recovery, export and re-import OK");
}
