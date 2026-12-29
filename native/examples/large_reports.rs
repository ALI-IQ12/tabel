//! Scroll the same synthetic 60-section school without changing the phone's data.
use jadwali::{
    model::{School, Store},
    render::Fonts,
    Native,
};
use std::{hint::black_box, time::Instant};
fn main() {
    let mut school = School::sample();
    let block = school.clone();
    for g in 1..10 {
        let teachers = school.teachers.len();
        let classes = school.classes.len();
        for mut cl in block.classes.clone() {
            cl.name = format!("{} / {}", cl.name, g + 1);
            school.classes.push(cl);
        }
        for mut t in block.teachers.clone() {
            t.name = format!("{} {}", t.name, g + 1);
            for c in &mut t.classes {
                *c += classes;
            }
            for (c, _) in &mut t.allowed {
                *c += classes;
            }
            school.teachers.push(t);
        }
        for mut l in block.lessons.clone() {
            l.c += classes;
            l.t += teachers;
            school.lessons.push(l);
        }
    }
    assert!(school.verify());
    println!(
        "{} classes, {} teachers, {} lessons",
        school.classes.len(),
        school.teachers.len(),
        school.lessons.len()
    );
    let snapshot = serde_json::to_string(&Store {
        school,
        ..Default::default()
    })
    .unwrap();
    let mut fonts = Fonts::default();
    for (cmd, m) in [
        ("all", 1),
        ("all", 3),
        ("allocations", 1),
        ("matrix", 1),
        ("needs", 1),
        ("allocations", 1),
    ] {
        let mut app = Native::new(&snapshot);
        app.dispatch(&format!("rep:{cmd}"));
        if cmd == "all" {
            app.dispatch(&format!("option:model:{m}"));
            app.dispatch("full");
        }
        let mut frames = vec![];
        for step in 0..37 {
            let start = Instant::now();
            black_box(app.render(&mut fonts, 390., 844., 1.5));
            if step >= 5 {
                frames.push(start.elapsed().as_micros());
            }
            app.drag(
                if step % 12 < 6 { 14. } else { -14. },
                if cmd == "allocations" { -380. } else { -8. },
            );
        }
        frames.sort();
        println!("{cmd}/{m} median {} us p90 {} us", frames[16], frames[28]);
    }
}
