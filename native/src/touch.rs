use crate::{
    pages::{lesson_colors, mix},
    render::*,
    *,
};
const LIFT: u32 = 0xd76808;
const TARGET: u32 = 0x17824f;

impl Native {
    pub(crate) fn card_colors(&self, b: &Board, l: Lesson, teacher: bool) -> (u32, u32) {
        let s = &self.app.a().subjects[l.s];
        if s.tint.is_some() {
            return lesson_colors(s, b.surface, b.dark);
        }
        let (ink, paper) = reports::lesson_palette(l.s, &s.name, teacher.then_some(l.c));
        if b.dark {
            (mix(ink, WHITE, 69), mix(b.surface, ink, 32))
        } else {
            (ink, paper)
        }
    }
    pub(crate) fn empty_target(&self, b: &mut Board, r: R, c: usize, k: usize) {
        if self.app.swap.is_some_and(|(src, _)| src == c)
            && (self.targets.contains(&k) || self.lift_targets.contains(&k))
            && self.app.a().at(c, k).is_none()
        {
            self.swap_hit(b, r, &format!("cell:{c}:{k}"));
        }
    }
    pub(crate) fn swap_hit(&self, b: &mut Board, r: R, cmd: &str) {
        if let Some(ids) = cmd.strip_prefix("vacant:") {
            if let Some((c, k)) = ids.split_once(':') {
                self.empty_target(b, r, num(c), num(k));
            }
            return;
        }
        if let Some((c, k)) = self.app.swap {
            let mut ids = cmd.split(':').skip(1);
            let section: Option<usize> = ids.next().and_then(|s| s.parse().ok());
            let slot: Option<usize> = ids.next().and_then(|s| s.parse().ok());
            if let (Some(class), Some(pos)) = (section, slot) {
                let lift = self.lift_targets.contains(&pos);
                if c == class && (k == pos || self.targets.contains(&pos) || lift) {
                    let source = k == pos;
                    let color = if source {
                        if b.dark {
                            WHITE
                        } else {
                            BRAND
                        }
                    } else if lift {
                        LIFT
                    } else {
                        TARGET
                    };
                    let line = if source { 3.5 } else { 2.3 };
                    let R(x, y, w, h) = r;
                    b.alpha(r, 5., color, if source { 47 } else { 27 });
                    for side in [
                        R(x, y, w, line),
                        R(x, y + h - line, w, line),
                        R(x, y, line, h),
                        R(x + w - line, y, line, h),
                    ] {
                        b.fill(side, 1., color);
                    }
                    // Dense week cards need the full text area.
                    if w >= 72. && h >= 32. {
                        let mark = R(x + 1., y + 1., 13., 13.);
                        b.fill(mark, 6., color);
                        if lift {
                            b.mid(mark, "!", 10., WHITE, true);
                        } else {
                            b.icon(mark, if source { 0xe249 } else { 0xe070 }, 10., WHITE);
                        }
                    }
                }
            }
        }
        b.hit(r, cmd);
    }
    pub(crate) fn fixed_swap_actions(&self, b: &mut Board) -> f32 {
        let top = 62.;
        if !b.anchors.swap.is_some_and(|y| y < top) || b.h < 248. {
            return top;
        }
        // Cover underlying cells both visually and for hit testing.
        let panel = R(0., top, b.w, 53.);
        b.fill(panel, 0., b.bg);
        b.hit(panel, "");
        if self.app.swap.is_some() {
            self.swap_hint(b, top + 1.);
        } else {
            self.undo_hint(b, top + 2.);
        }
        b.fill(R(14., top + 52., b.w - 28., 1.), 0., b.edge);
        top + 53.
    }
    pub(crate) fn undo_hint(&self, b: &mut Board, y: f32) {
        b.anchors.swap = Some(y);
        b.btn(R(14., y, b.w - 28., 47.), "تراجع عن التعديل", "undo", false);
    }
    pub(crate) fn swap_hint(&self, b: &mut Board, y: f32) {
        if let Some((c, k)) = self.app.swap {
            let a = self.app.a();
            let name = a
                .at(c, k)
                .map(|l| a.subjects[l.s].name.as_str())
                .unwrap_or("");
            b.anchors.swap = Some(y);
            let w = b.w - 135.;
            let (grade, section) = reports::grade(&a.classes[c].name);
            let class = format!("{grade} {section}");
            let slot = reports::ar(k % 16 + 1);
            b.rt(
                R(99., y, w + 18., 24.),
                &format!("{name} · {} · {} · حصة {slot}", class.trim(), DAYS[k / 16]),
                12.,
                b.ink,
                true,
            );
            let mut right = b.w - 18.;
            let split = !self.lift_targets.is_empty();
            let space = (w + 18.) / if split { 2. } else { 1. };
            for (color, label) in [(TARGET, "متاح للتبديل"), (LIFT, "رفع منع المادة")]
            {
                b.fill(R(right - 11., y + 32., 10., 10.), 4., color);
                b.rt(
                    R(right - space, y + 25., space - 16., 24.),
                    label,
                    11.5,
                    if b.dark {
                        mix(color, WHITE, 58)
                    } else {
                        mix(color, 0, 15)
                    },
                    true,
                );
                if !split {
                    break;
                }
                right -= space;
            }
            b.btn(R(21., y + 3., 70., 43.), "إلغاء", "clear-pair", false);
        } else {
            b.mid(
                R(24., y, b.w - 48., 48.),
                "اختر حصة للتبديل. اضغط «تبديل» مجددًا للإنهاء.",
                12.,
                b.accent,
                true,
            );
        }
    }
    pub(crate) fn subject_key(&self, b: &mut Board, y: &mut f32) {
        let a = self.app.a();
        let teacher = self.app.mode == "teacher";
        let ids: Vec<_> = a
            .subjects
            .iter()
            .enumerate()
            .filter(|(s, _)| !teacher || a.lessons.iter().any(|l| l.s == *s && l.t == self.app.t))
            .collect();
        let cols = (((b.w - 50.) / (135. * b.zoom)).floor() as usize).clamp(1, 5);
        let unit = (b.w - 48.) / cols as f32;
        let height = 65. + ids.len().div_ceil(cols) as f32 * 49.;
        b.card(R(16., *y, b.w - 32., height));
        b.rt(
            R(90., *y + 10., b.w - 121., 34.),
            "مفتاح ألوان المواد",
            16.,
            b.ink,
            true,
        );
        if self.app.highlight.is_some() {
            b.btn(R(27., *y + 6., 60., 39.), "إلغاء", "highlight:999", false);
        }
        for (i, (s, sub)) in ids.iter().enumerate() {
            let r = R(
                b.w - 24. - unit * (1 + i % cols) as f32,
                *y + 51. + 49. * (i / cols) as f32,
                unit,
                47.,
            )
            .pad(3.);
            let (fg, bg) = self.card_colors(
                b,
                Lesson {
                    c: 0,
                    t: 0,
                    s: *s,
                    k: 0,
                    lock: false,
                },
                false,
            );
            let selected = self.app.highlight == Some(*s);
            b.fill(r, 12., if selected { fg } else { b.edge });
            b.fill(
                r.pad(if selected { 1.8 } else { 0.8 }),
                11.,
                if selected { bg } else { b.surface },
            );
            let marker = R(r.0 + r.2 - 33., r.1 + 8., 24., 25.);
            b.fill(marker, 8., bg);
            if selected {
                b.icon(marker, 0xe070, 15., fg)
            } else {
                b.fill(marker.pad(6.), 4., fg);
            }
            b.rt(
                R(r.0 + 6., r.1, r.2 - 46., r.3),
                &sub.name,
                12.8,
                if selected { fg } else { b.ink },
                true,
            );
            b.hit(r, format!("highlight:{s}"));
        }
        *y += height + 12.;
    }
}
