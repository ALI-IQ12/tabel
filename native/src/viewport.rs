//! Keep Android's system bars and screen cutouts outside both the drawn and
//! touchable area. Insets are physical pixels, independent of the app scaling.
#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub struct Insets {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}
impl Insets {
    pub fn union(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
    pub fn for_content(w: usize, h: usize, rect: [i32; 4]) -> Self {
        let [l, t, r, b] = rect;
        if l < 0 || t < 0 || r <= l || b <= t || r as usize > w || b as usize > h {
            return Self::default();
        }
        Self {
            left: l as usize,
            top: t as usize,
            right: w - r as usize,
            bottom: h - b as usize,
        }
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Viewport {
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
    pub scale: f32,
}
impl Viewport {
    pub fn new(w: usize, h: usize, density: f32, edges: Insets) -> Option<Self> {
        let width = w.checked_sub(edges.left)?.checked_sub(edges.right)?;
        // Keep clear of status icons and the rounded edge even with no cutout.
        let top = edges.top + (4. * density).round() as usize;
        let height = h.checked_sub(top)?.checked_sub(edges.bottom)?;
        if width < 80 || height < 96 {
            return None;
        }
        let scale = density
            .min(width as f32 / 340.)
            .min(height as f32 / 390.)
            .max(0.2);
        Some(Self {
            left: edges.left,
            top,
            width,
            height,
            scale,
        })
    }
    pub fn point(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let x = x - self.left as f32;
        let y = y - self.top as f32;
        if !(0.0..self.width as f32).contains(&x) || !(0.0..self.height as f32).contains(&y) {
            return None;
        }
        Some((x / self.scale, y / self.scale))
    }
    pub fn render(
        &self,
        ui: &mut crate::Native,
        fonts: &mut crate::render::Fonts,
    ) -> tiny_skia::Pixmap {
        ui.render(
            fonts,
            self.width as f32 / self.scale,
            self.height as f32 / self.scale,
            self.scale,
        )
    }
    // The same top scanline is drawn behind Android's status icons. Sample
    // both ends so custom palettes and light dialog headers work as well.
    pub fn dark_status_icons(&self, image: &tiny_skia::Pixmap) -> bool {
        let top = self.row(image, 0);
        let lightness = |x: usize| {
            let pixel = &top[x * 4..];
            299 * u32::from(pixel[0]) + 587 * u32::from(pixel[1]) + 114 * u32::from(pixel[2])
        };
        lightness(self.width / 10) + lightness(self.width * 9 / 10) > 2 * 148_000
    }
    // Extend only the background through system space. The first and last app
    // scanlines are clear of controls. No second full-screen buffer is required.
    pub fn navigation_row(&self, image: &tiny_skia::Pixmap) -> Vec<u8> {
        self.row(image, self.top + self.height - 1)[..4].repeat(self.width)
    }
    pub fn row<'a>(&self, image: &'a tiny_skia::Pixmap, y: usize) -> &'a [u8] {
        let i = y.saturating_sub(self.top).min(self.height - 1);
        let stride = self.width * 4;
        &image.data()[i * stride..(i + 1) * stride]
    }
}
// A drag that crosses the slop once must not turn into a tap when the
// finger returns to the starting lesson. Track the axis for the entire
// gesture, including the velocity used to coast after release.
#[cfg(any(target_os = "android", test))]
#[derive(Clone, Copy)]
enum Direction {
    Pending,
    Horizontal,
    Vertical,
    Free,
}
#[cfg(any(target_os = "android", test))]
pub(crate) struct Touch {
    start: (f32, f32),
    last: (f32, f32),
    direction: Direction,
    stopped_glide: bool,
    cross_axis: f32,
}
#[cfg(any(target_os = "android", test))]
impl Touch {
    pub fn down(x: f32, y: f32, stopped_glide: bool) -> Self {
        Self {
            start: (x, y),
            last: (x, y),
            direction: Direction::Pending,
            stopped_glide,
            cross_axis: 0.,
        }
    }
    fn crossed(&self, x: f32, y: f32) -> bool {
        (x - self.start.0).abs() + (y - self.start.1).abs() > 6.
    }
    pub fn advance(&mut self, x: f32, y: f32, both_axes: bool) -> Option<(f32, f32)> {
        let (dx, dy) = (x - self.last.0, y - self.last.1);
        if matches!(self.direction, Direction::Pending) {
            if !self.crossed(x, y) {
                return None;
            }
            self.direction = if !both_axes {
                Direction::Free
            } else if dx.abs() > dy.abs() * 1.5 {
                Direction::Horizontal
            } else if dy.abs() > dx.abs() * 1.5 {
                Direction::Vertical
            } else {
                Direction::Free
            };
        }
        // A finger may enter the table horizontally and then scroll down
        // without lifting. Ignore jitter, but release the axis lock on a
        // deliberate change of direction. Never re-arm tap or long press.
        let (across, along) = match self.direction {
            Direction::Horizontal => (dy, dx),
            Direction::Vertical => (dx, dy),
            _ => (0., 0.),
        };
        if !both_axes {
            self.direction = Direction::Free;
        } else if across.abs() > along.abs() * 1.3 {
            self.cross_axis += across;
            if self.cross_axis.abs() >= 9. {
                self.direction = match self.direction {
                    Direction::Horizontal => Direction::Vertical,
                    Direction::Vertical => Direction::Horizontal,
                    other => other,
                };
                self.cross_axis = 0.;
            }
        } else {
            self.cross_axis = 0.;
        }
        self.last = (x, y);
        Some(match self.direction {
            Direction::Horizontal => (dx, 0.),
            Direction::Vertical => (0., dy),
            _ => (dx, dy),
        })
    }
    pub fn tap_origin(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        (!self.stopped_glide && matches!(self.direction, Direction::Pending) && !self.crossed(x, y))
            .then_some(self.start)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render::Fonts, Native};
    #[test]
    fn system_icons_contrast_with_the_actual_header() {
        let v = Viewport::new(
            390,
            844,
            1.,
            Insets {
                top: 24,
                ..Default::default()
            },
        )
        .unwrap();
        let mut ui = Native::with_test_school();
        let mut fonts = Fonts::default();
        for (action, dark_icons) in [
            ("nav:home", false),
            ("open:search", true),
            ("close", false),
            ("dark", false),
            ("open:search", false),
        ] {
            ui.dispatch(action);
            let frame = v.render(&mut ui, &mut fonts);
            assert_eq!(v.dark_status_icons(&frame), dark_icons, "{action}");
        }
    }
    #[test]
    fn status_cutout_and_system_gestures_do_not_stack() {
        let status = Insets {
            top: 52,
            bottom: 43,
            ..Default::default()
        };
        let cutout = Insets {
            top: 72,
            ..Default::default()
        };
        let content = Insets::for_content(562, 1280, [0, 52, 562, 1237]);
        let v = Viewport::new(562, 1280, 1.45, status.union(cutout).union(content)).unwrap();
        assert_eq!(v.top, 78);
        assert_eq!(v.height, 1159);
        assert!(v.point(32., 68.).is_none());
        assert!(v.point(100., 1237.).is_none());
        assert_eq!(v.point(0., 78.), Some((0., 0.)));
        assert_eq!(Insets::for_content(562, 1280, [0; 4]), Insets::default());
    }
    #[test]
    fn top_controls_stay_tappable_after_insets_and_rotation() {
        let mut fonts = Fonts::default();
        for (w, h, dp, edges) in [
            (
                562,
                1280,
                1.45,
                Insets {
                    top: 44,
                    bottom: 46,
                    ..Default::default()
                },
            ),
            (
                1080,
                2400,
                2.75,
                Insets {
                    top: 119,
                    bottom: 66,
                    ..Default::default()
                },
            ),
            (
                1280,
                562,
                1.45,
                Insets {
                    left: 63,
                    right: 83,
                    top: 33,
                    bottom: 0,
                },
            ),
            (390, 882, 1., Insets::default()),
        ] {
            let vp = Viewport::new(w, h, dp, edges).unwrap();
            let mut ui = Native::with_test_school();
            ui.dispatch("nav:settings");
            for (dx, modal) in [(38., "notifications"), (127., "search"), (83., "")] {
                let img = vp.render(&mut ui, &mut fonts);
                assert_eq!(
                    (img.width() as usize, img.height() as usize),
                    (vp.width, vp.height)
                );
                assert_eq!(vp.row(&img, 0), vp.row(&img, vp.top));
                assert_eq!(vp.row(&img, h - 1), vp.row(&img, vp.top + vp.height - 1));
                let (x, y) = (
                    vp.left as f32 + dx * vp.scale,
                    vp.top as f32 + 31. * vp.scale,
                );
                assert!(vp.point(x, edges.top as f32).is_none());
                let pt = vp.point(x, y).unwrap();
                let old = ui.app.db.dark;
                ui.tap(pt.0, pt.1);
                assert_eq!(ui.app.modal, modal);
                if modal.is_empty() {
                    assert_ne!(ui.app.db.dark, old)
                } else {
                    ui.dispatch("back")
                }
            }
        }
    }
}

#[cfg(test)]
mod gesture_tests {
    use super::Touch;
    #[test]
    fn moving_across_a_table_does_not_slide_the_other_axis() {
        let mut t = Touch::down(90., 220., false);
        assert_eq!(t.advance(91., 217., true), None);
        assert_eq!(t.advance(92., 209., true), Some((0., -11.)));
        assert_eq!(t.advance(99., 205., true), Some((0., -4.)));
        assert_eq!(t.tap_origin(90., 220.), None);
        let mut t = Touch::down(50., 50., false);
        assert_eq!(t.advance(65., 53., true), Some((15., 0.)));
        assert_eq!(t.advance(68., 58., true), Some((3., 0.)));
        let mut t = Touch::down(50., 50., false);
        assert_eq!(t.advance(65., 65., true), Some((15., 15.)));
    }
    #[test]
    fn wide_report_can_change_scroll_axis_in_a_single_swipe() {
        let mut t = Touch::down(50., 210., false);
        assert_eq!(t.advance(65., 211., true), Some((15., 0.)));
        assert_eq!(t.advance(66., 205., true), Some((1., 0.)));
        assert_eq!(t.advance(66., 198., true), Some((0., -7.)));
        assert_eq!(t.advance(68., 166., true), Some((0., -32.)));
        assert_eq!(t.advance(69., 205., true), Some((0., 39.)));
        assert_eq!(t.advance(50., 206., true), Some((-19., 0.)));
        assert!(t.tap_origin(50., 210.).is_none());
    }
    #[test]
    fn skipped_motion_and_stopping_a_fling_are_not_lesson_taps() {
        let tap = Touch::down(100., 150., false);
        assert_eq!(tap.tap_origin(101., 152.), Some((100., 150.)));
        assert_eq!(tap.tap_origin(100., 183.), None);
        assert_eq!(Touch::down(100., 150., true).tap_origin(100., 150.), None);
    }
}

#[cfg(test)]
mod school_scroll_tests {
    use super::Touch;
    use crate::{render::Fonts, Native};
    #[test]
    fn swiping_a_cell_reaches_both_ends_and_never_selects_a_lesson() {
        let mut f = Fonts::default();
        for route in [
            "nav:home",
            "nav:matrix",
            "nav:limits",
            "nav:week",
            "openfull",
            "rep:teacher",
            "rep:class",
            "rep:needs",
            "rep:work",
            "rep:matrix",
            "rep:allocations",
        ] {
            let mut ui = Native::with_test_school();
            ui.dispatch("weekday:0");
            ui.dispatch(route);
            let original = ui.snapshot();
            let draw = |ui: &mut Native, f: &mut Fonts| ui.render(f, 390., 844., 1.);
            let first = draw(&mut ui, &mut f);
            assert!(ui.height > 20., "no vertical travel for {route}");
            let mut t = Touch::down(90., 480., false);
            for (x, y) in [(112., 479.), (114., 455.), (115., 357.), (115., 156.)] {
                if let Some((dx, dy)) = t.advance(x, y, ui.width > 0.5 && ui.height > 0.5) {
                    ui.drag(dx, dy);
                    draw(&mut ui, &mut f);
                }
            }
            assert!(ui.y > 20., "{route}");
            assert!(t.tap_origin(90., 480.).is_none());
            assert!(ui.app.swap.is_none());
            ui.drag(10000., -10000.);
            draw(&mut ui, &mut f);
            assert!((ui.y - ui.height).abs() < 1., "bottom {route}");
            ui.drag(-10000., 10000.);
            let reset = draw(&mut ui, &mut f);
            assert_eq!((ui.x, ui.y), (0., 0.), "top {route}");
            assert_eq!(original, ui.snapshot(), "changed school {route}");
            assert!(first.data() == reset.data(), "stale pixels {route}");
        }
    }
    #[test]
    fn calendar_arrows_cross_week_boundaries_without_modifying_the_school() {
        let mut ui = Native::with_test_school();
        ui.dispatch("weekday:0");
        let before = ui.home_date.stamp();
        let data = ui.snapshot();
        ui.dispatch("shift-day:prev");
        assert_eq!(ui.home_date.day(), 6);
        ui.dispatch("shift-day:next");
        assert_eq!(before, ui.home_date.stamp());
        assert_eq!(data, ui.snapshot());
    }
}
