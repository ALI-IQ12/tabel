use crate::{
    pages::{lesson_colors, mix},
    render::*,
    *,
};
const SOURCE: u32 = 0x7548bd;
const TARGET: u32 = 0x17824f;

impl Native {
    pub(crate) fn card_colors(&self, b: &Board, l: Lesson, teacher: bool) -> (u32, u32) {
        let s = &self.app.a().subjects[l.s];
        if s.tint.is_some() {
            return lesson_colors(s, b.surface, b.dark);
        }
        let accents = [
            0x6140bb, 0x0b756d, 0x2856a6, 0x994628, 0x993d6a, 0x376836, 0x0a667e, 0x705429,
            0x4c5389,
        ];
        let ink = accents[(if teacher { l.c } else { l.s }) % accents.len()];
        if b.dark {
            (mix(ink, WHITE, 73), mix(0, ink, 39))
        } else {
            (mix(ink, 0, 16), mix(WHITE, ink, 13))
        }
    }
    pub(crate) fn swap_hit(&self, b: &mut Board, r: R, cmd: &str) {
        if let Some((c, k)) = self.app.swap {
            let mut ids = cmd.split(':').skip(1);
            let section: Option<usize> = ids.next().and_then(|s| s.parse().ok());
            let slot: Option<usize> = ids.next().and_then(|s| s.parse().ok());
            if let (Some(class), Some(pos)) = (section, slot) {
                if c == class && (k == pos || self.targets.contains(&pos)) {
                    let source = k == pos;
                    let color = if source { SOURCE } else { TARGET };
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
                    let mark = R(x + 1., y + 1., 14., 14.);
                    b.fill(mark, 6., color);
                    b.icon(mark, if source { 0xe249 } else { 0xe070 }, 11., WHITE);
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
            for (idx, (color, line)) in [
                (SOURCE, format!("{name} · {} · حصة {slot}", DAYS[k / 16])),
                (TARGET, format!("{} · الأخضر للتبديل", class.trim())),
            ]
            .into_iter()
            .enumerate()
            {
                let top = y + idx as f32 * 25.;
                b.fill(R(b.w - 42., top + 6., 12., 12.), 5., color);
                b.rt(
                    R(94., top, w - 12., 24.),
                    &line,
                    12.,
                    if b.dark { mix(color, WHITE, 60) } else { color },
                    true,
                );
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
            b.fill(
                r,
                12.,
                if self.app.highlight == Some(*s) {
                    fg
                } else {
                    bg
                },
            );
            b.fill(r.pad(2.), 10., bg);
            b.mid(r.pad(4.), &sub.name, 13., fg, true);
            b.hit(r, format!("highlight:{s}"));
        }
        *y += height + 12.;
    }
}
