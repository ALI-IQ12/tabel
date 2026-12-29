use jadwali::{render::Fonts, Native, NAV};
fn main() {
    let mut fonts = Fonts::default();
    let mut ui = Native::with_test_school();
    ui.dispatch("weekday:0");
    for (key, _, _) in NAV {
        ui.dispatch(&format!("nav:{key}"));
        let img = ui.render(&mut fonts, 390., 882., 1.);
        img.save_png(format!("target/{key}.png")).unwrap();
    }
    ui.dispatch("openfull");
    ui.render(&mut fonts, 390., 882., 1.)
        .save_png("target/big.png")
        .unwrap();
    for id in 1..=6 {
        ui.dispatch(&format!("option:model:{id}"));
        ui.render(&mut fonts, 390., 882., 1.5)
            .save_png(format!("target/model{id}.png"))
            .unwrap();
    }
    ui.dispatch("option:model:4");
    ui.dispatch("open:output");
    ui.render(&mut fonts, 390., 882., 1.)
        .save_png("target/out.png")
        .unwrap();
    ui.dispatch("preview");
    ui.render(&mut fonts, 390., 882., 1.)
        .save_png("target/print.png")
        .unwrap();
    for id in ["all", "teacher", "class", "allocations", "needs", "matrix"] {
        ui.dispatch(&format!("rep:{id}"));
        ui.render(&mut fonts, 390., 882., 1.)
            .save_png(format!("target/report-{id}.png"))
            .unwrap();
    }
}
