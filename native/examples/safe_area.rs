//! Exercise native window rendering on a host with simulated Android system insets.
use jadwali::{
    render::Fonts,
    viewport::{Insets, Viewport},
    Native,
};
fn main() {
    let mut ui = Native::with_test_school();
    let mut fonts = Fonts::default();
    ui.dispatch("nav:settings");
    let width = 562;
    let height = 1280;
    for (name, top, night) in [
        ("phone", 44, false),
        ("notch", 84, false),
        ("night", 84, true),
    ] {
        if night {
            ui.dispatch("dark")
        }
        let window = Viewport::new(
            width,
            height,
            230. / 160.,
            Insets {
                left: 0,
                right: 0,
                top,
                bottom: 46,
            },
        )
        .unwrap();
        let image = window.render(&mut ui, &mut fonts);
        let mut surface = tiny_skia::Pixmap::new(width as u32, height as u32).unwrap();
        for (y, row) in surface.data_mut().chunks_exact_mut(4 * width).enumerate() {
            row.copy_from_slice(window.row(&image, y));
        }
        surface
            .save_png(format!("target/insets-{name}.png"))
            .unwrap();
        let button_start = window.top as f32 + 8. * window.scale;
        assert!(button_start - top as f32 >= 11.5 * window.scale);
        println!("{name}: end of system bar = {top} px, start of controls = {button_start} px");
    }
}
