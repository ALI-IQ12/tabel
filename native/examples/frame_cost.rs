//! Compare steady-state scroll frames using the same data and viewport.
use jadwali::{render::Fonts, Native};
use std::time::Instant;
fn main() {
    let mut fonts = Fonts::default();
    let long = std::env::args().any(|a| a == "--full-swipe");
    for route in [
        "nav:home",
        "open:menu",
        "nav:reports",
        "rep:teacher",
        "rep:all",
        "nav:teachers",
        "nav:settings",
        "rep:allocations",
        "nav:week",
    ] {
        let mut ui = Native::with_test_school();
        ui.dispatch(route);
        let mut frames = vec![];
        // Also exercise a full traversal that crosses the strip boundaries.
        let (steps, dy) = if long { (140, 27.5) } else { (35, 11.) };
        for i in 0..steps {
            let start = Instant::now();
            std::hint::black_box(ui.render(&mut fonts, 390., 844., 2.75));
            if i >= 5 {
                frames.push(start.elapsed().as_micros());
            }
            let up = if long { i < steps / 2 } else { i % 20 < 10 };
            ui.drag(0., if up { -dy } else { dy });
        }
        frames.sort();
        let n = frames.len();
        println!(
            "{route} median {} us, p90 {} us, p99 {} us, max {} us",
            frames[n / 2],
            frames[9 * n / 10 - 1],
            frames[99 * n / 100],
            frames[n - 1]
        );
    }
}
