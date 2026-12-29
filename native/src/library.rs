use crate::{
    native::GLYPHS,
    pages::mix,
    render::*,
    reports::{ar, TYPES},
    *,
};
use tiny_skia::{PixmapPaint, Transform};
struct LoadLayout {
    widths: Vec<f32>,
    width: f32,
    fixed: f32,
    rh: f32,
    pinned: usize,
    compact: bool,
    merged: bool,
}
impl LoadLayout {
    fn new(b: &Board, p: &reports::Page) -> Self {
        let available = b.w - 28.;
        let n = p.rows[0].len();
        if p.kind == "allocations" {
            let scale = b.zoom.clamp(0.9, 1.3);
            let fixed = (available * 0.255).clamp(74., 128.);
            let mut widths = vec![48. * scale; n];
            widths[0] = fixed;
            widths[1] = 83. * scale;
            widths[2] = 49. * scale;
            widths[n - 1] = 66. * scale;
            let spare = (available - widths.iter().sum::<f32>()).max(0.) / (n - 1) as f32;
            for v in &mut widths[1..] {
                *v += spare;
            }
            return Self {
                width: widths.iter().sum(),
                fixed,
                widths,
                // Keep the pinned names opaque along the seams of scrolling rows.
                rh: (38. * scale * b.scale).round() / b.scale,
                pinned: 1,
                compact: false,
                merged: false,
            };
        }
        // The print data keeps two class columns. On a phone put section
        // below the class name to make room for the actual counts.
        let compact = p.kind == "needs" && available < 560. * b.zoom;
        let merged = compact && available < 344. * b.zoom;
        let first = if merged {
            available * 0.43
        } else if compact {
            (available * 0.22).max(73. * b.zoom)
        } else {
            (available * 0.35).clamp(104., 164.)
        };
        let room = available - first;
        let min = 63. * b.zoom;
        let visible = (room / min).floor().max(1.).min((n - 1) as f32);
        let mut step = (room / visible).max(min);
        let mut widths = vec![step; n];
        widths[0] = first;
        if compact {
            let subject = if merged {
                0.
            } else {
                (available * 0.27).max(90. * b.zoom)
            };
            // At large font sizes fit two full numeric columns, avoiding
            // a sliver of a third label on either end of the scroll range.
            let numeric = (room - subject).max(1.);
            let count = (numeric / (53. * b.zoom)).floor().clamp(1., 3.);
            step = numeric / count;
            widths = vec![first, 0., subject, step, step, step];
        } else if p.kind == "needs" {
            let subject = 116. * b.zoom;
            let rest = ((room - subject) / 4.).max(min);
            widths = vec![first, rest, subject, rest, rest, rest];
        }
        let rh = if merged {
            64.
        } else if compact {
            54.
        } else {
            48.
        } * b.zoom;
        let pinned = if p.kind == "needs" { 3 } else { 1 };
        let fixed = widths[..pinned].iter().sum::<f32>();
        let width = widths.iter().sum::<f32>();
        Self {
            widths,
            width,
            fixed,
            rh,
            pinned,
            compact,
            merged,
        }
    }
    fn row(&self, b: &mut Board, p: &reports::Page, r: usize, y: f32, offset: f32) {
        let w = b.w;
        let row = &p.rows[r];
        let rh = self.rh;
        let compact = self.compact;
        let right = w - 14.;
        let edge = right - self.fixed;
        let offset = offset.min((self.width - w + 28.).max(0.));
        // Paint the moving cells first. The opaque identity columns cover
        // partially visible text even at fractional scroll offsets.
        for (range, mut x) in [
            (self.pinned..row.len(), edge + offset),
            (0..self.pinned, right),
        ] {
            for c in range {
                let cw = self.widths[c];
                x -= cw;
                if cw == 0. || x + cw <= 14. || (c >= self.pinned && x >= edge) {
                    continue;
                }
                let v = &row[c];
                let rect = R(x, y, cw, rh);
                let (bg, fg) = p.colors(r, c);
                let strong = r == 0 || r + 1 == p.rows.len();
                b.fill(rect, 0., b.edge);
                let inner = R(x + 0.8, y, cw - 0.8, rh - 0.8);
                let tint = matches!(fg, GREEN | 0xb62938 | 0x885000);
                let fg = if b.dark && strong {
                    b.ink
                } else if b.dark && tint {
                    crate::pages::mix(fg, WHITE, 63)
                } else {
                    fg
                };
                let bg = if b.dark && strong {
                    crate::pages::mix(b.surface, b.main, 32)
                } else {
                    bg
                };
                let roster = p.kind == "allocations";
                if strong {
                    b.fill(inner, 0., bg)
                } else if roster {
                    let hue = p.daycolors[r].unwrap_or(b.accent);
                    b.fill(
                        inner,
                        0.,
                        if b.dark {
                            mix(b.surface, hue, if c == 0 { 29 } else { 13 })
                        } else {
                            bg
                        },
                    );
                    if !row[0].text.is_empty() {
                        b.fill(R(x, y, cw, 1.), 0., mix(b.surface, hue, 58));
                    }
                    if c == 0 {
                        b.fill(R(x + cw - 3., y, 3., rh), 0., hue);
                    }
                } else {
                    b.fill(inner, 0., b.surface);
                    if tint {
                        b.alpha(inner, 0., fg, 25)
                    } else if c == 0 {
                        b.alpha(inner, 0., b.main, 20)
                    } else if r % 2 == 0 {
                        b.alpha(inner, 0., b.muted, 8)
                    }
                }
                let label = if roster && r == 0 && c == row.len() - 1 {
                    "مجموع\nالحصص".to_owned()
                } else if roster && !strong && c == 1 {
                    v.text.replacen(' ', "\n", 1)
                } else if self.merged && c == 0 && r == 0 {
                    "الصف والمادة".to_owned()
                } else if compact && c == 0 && !strong {
                    let (grade, _) = reports::grade(&v.text);
                    let name = if row[1].text.is_empty() {
                        grade.to_owned()
                    } else {
                        format!("{} / {}", grade, row[1].text)
                    };
                    if self.merged {
                        format!("{}\n{}", name, row[2].text)
                    } else {
                        name
                    }
                } else if compact && c == 2 && !strong {
                    v.text.replacen(' ', "\n", 1)
                } else {
                    v.text.clone()
                };
                b.mid(
                    rect.pad(4.),
                    &label,
                    if compact && strong || roster {
                        11.
                    } else {
                        12.
                    },
                    if strong || tint || roster && !b.dark {
                        fg
                    } else {
                        b.ink
                    },
                    c == 0 || strong || tint || roster && c >= 2,
                );
            }
        }
        b.fill(R(edge - 1., y, 1.5, rh), 0., b.edge);
        b.fill(R(0., y, 14., rh), 0., b.bg);
    }
}
struct DaysLayout {
    room: f32,
    cw: f32,
    width: f32,
    track: f32,
    edge: f32,
}
impl DaysLayout {
    fn new(b: &Board, n: usize, fit: bool) -> Self {
        let room = (b.w - 80.).max(1.);
        let visible = (room / (95. * b.zoom)).floor().clamp(1., n.max(1) as f32);
        let cw = if fit {
            room / n.max(1) as f32
        } else {
            room / visible
        };
        let width = cw * n as f32;
        Self {
            room,
            cw,
            width,
            track: if width > room + 0.1 { 9. } else { 0. },
            edge: b.w - 66.,
        }
    }
    fn header(&self, b: &mut Board, p: &reports::Page, y: f32, x: f32) {
        let header = R(0., y, b.w, 39.);
        b.fill(header, 0., b.bg);
        b.hit(header, "");
        for (j, cell) in p.rows[0].iter().enumerate().skip(1) {
            let x = self.edge + x - j as f32 * self.cw;
            if x >= self.edge || x + self.cw <= 14. {
                continue;
            }
            let r = R(x, y, self.cw, 39.).pad(2.);
            b.fill(r, 10., mix(b.surface, b.accent, 11));
            b.mid(r.pad(2.), &cell.text, 13., b.accent, true);
        }
        b.fill(R(0., y, 14., 39.), 0., b.bg);
        b.fill(R(self.edge, y, 66., 39.), 0., b.bg);
        let r = R(self.edge, y, 52., 39.).pad(2.);
        b.fill(r, 10., b.main);
        b.mid(r, "الحصة", 11., WHITE, true);
    }
}
fn columns(w: f32) -> usize {
    if w >= 1108. {
        6
    } else if w >= 628. {
        3
    } else {
        2
    }
}
fn row_height(first: usize, cols: usize) -> f32 {
    if (first..first + cols).contains(&3) {
        211.
    } else {
        194.
    }
}
const GALLERY_START: f32 = 179.;
const INFO_HEIGHT: f32 = 77.;
// A report thumbnail never changes during a vertical swipe. Keep the
// six illustrations and the timetable sample only while on this page.
// A data/theme action, rotation or a change in scale discards the cache.
#[derive(Default)]
pub(crate) struct Previews {
    key: Option<(f32, f32, bool)>,
    images: [Option<tiny_skia::Pixmap>; TYPES.len()],
    sample: Option<(f32, f32, tiny_skia::Pixmap)>,
}
impl Previews {
    fn adapt(&mut self, b: &Board) {
        let key = (b.w, b.scale, b.dark);
        if self.key != Some(key) {
            *self = Self {
                key: Some(key),
                ..Default::default()
            };
        }
    }
}
fn tile(b: &mut Board, r: R, id: usize, sub: &str, previews: &mut Previews) {
    let R(x, y, w, h) = r;
    // Bound extra storage to 8 MiB, even for tablets.
    if w * h * b.scale * b.scale > 340_000. {
        paint_tile(b, r, id, sub);
    } else {
        let px = previews.images[id].get_or_insert_with(|| {
            let layer =
                tiny_skia::Pixmap::new((w * b.scale).ceil() as u32, (h * b.scale).ceil() as u32)
                    .unwrap();
            let old = std::mem::replace(&mut b.px, layer);
            let old_h = b.h;
            b.h = h;
            paint_tile(b, R(0., 0., w, h), id, sub);
            b.h = old_h;
            std::mem::replace(&mut b.px, old)
        });
        b.px.draw_pixmap(
            (x * b.scale).round() as i32,
            (y * b.scale).round() as i32,
            px.as_ref(),
            &Default::default(),
            Transform::identity(),
            None,
        );
    }
    b.hit(r, format!("rep:{}", TYPES[id].0));
}
fn paint_tile(b: &mut Board, r: R, id: usize, sub: &str) {
    let (fg, bg) = b.tone(id);
    let (_, title) = TYPES[id];
    let R(x, y, w, h) = r;
    b.fill(r, 21., b.edge);
    b.fill(r.pad(0.9), 20., b.surface);
    b.fill(R(x + 1., y + 1., w - 2., 110.), 20., bg);
    b.fill(R(x + 1., y + 76., w - 2., 35.), 0., bg);
    let pw = w * 0.74;
    let mut mini = Board::new(b.f, pw, 118., b.scale * 1.5);
    mini.px.fill(tiny_skia::Color::TRANSPARENT);
    mini.fill(R(0., 0., pw, 118.), 11., b.surface);
    mini.icon(
        R(pw - 24., 9., 12., 16.),
        [GLYPHS[2], GLYPHS[3], GLYPHS[4], GLYPHS[6], 0xe218, 0xe2f8][id],
        11.,
        fg,
    );
    mini.text(R(8., 10., pw - 36., 15.), title, 9.4, fg, 2, 0);
    let step = (pw - 20.) / 7.;
    for row in 0..7 {
        for c in 0..7 {
            mini.alpha(
                R(
                    10.8 + c as f32 * step,
                    33. + row as f32 * 9.6,
                    step - 1.6,
                    8.,
                ),
                1.5,
                fg,
                31 + ((row * 3 + (6 - c) * 2) % 5) * 23,
            )
        }
    }
    let px = mini.px;
    let m = Transform::from_row(
        0.996 / 1.5,
        -0.09 / 1.5,
        0.09 / 1.5,
        0.996 / 1.5,
        (x + w * 0.13 - 5.) * b.scale,
        (y + 19. + pw * 0.045) * b.scale,
    );
    b.px.draw_pixmap(
        0,
        0,
        px.as_ref(),
        &PixmapPaint {
            quality: tiny_skia::FilterQuality::Bicubic,
            ..Default::default()
        },
        m,
        None,
    );
    b.fill(R(x + 1., y + 111., w - 2., h - 135.), 0., b.surface);
    b.text(
        R(x + 11., y + 124., w - 22., 24.),
        title,
        crate::render::ITEM,
        b.ink,
        1,
        1,
    );
    b.rt(
        R(x + 11., y + 149., w - 22., sub.lines().count() as f32 * 18.),
        sub,
        crate::render::CAPTION,
        b.muted,
        false,
    );
}
impl Native {
    pub(crate) fn gallery(&self, b: &mut Board) -> (f32, f32) {
        let a = self.app.a();
        let w = b.w;
        let top = 74. - self.y;
        b.rt(
            R(14., top, w - 28., 29.),
            "التقارير",
            crate::render::TITLE,
            b.ink,
            true,
        );
        b.rt(
            R(14., top + 43., w - 28., 43.),
            "مكتبة التقارير",
            crate::render::SECTION,
            b.ink,
            true,
        );
        let refresh = R(18., top + 45., 40., 40.);
        b.fill(refresh, 14., b.surface);
        b.icon(refresh, 0xe14c, 18., b.accent);
        b.hit(refresh, "reload");
        let cols = columns(w);
        let cw = (w - 28. + 10.) / cols as f32 - 10.;
        let subs: [String; TYPES.len()] = [
            ar(format!(
                "{} صفوف · {} حصة",
                a.classes.len(),
                a.lessons.len()
            )),
            ar(format!("{} جداول للمعلمين", a.teachers.len())),
            ar(format!("{} جداول للشعب", a.classes.len())),
            "عدد الحصص حسب المادة\nوالصف لكل معلّم".into(),
            "المطلوب والموزع والمتبقي".into(),
            "الحصص الأسبوعية والمجاميع".into(),
        ];
        let mut previews = self.previews.borrow_mut();
        previews.adapt(b);
        let mut y = GALLERY_START - self.y;
        for (i, subtitle) in subs.iter().enumerate() {
            let r = R(
                w - 14. - cw - (i % cols) as f32 * (cw + 10.),
                y,
                cw,
                if i == 3 { 201. } else { 184. },
            );
            if b.visible(r) {
                tile(b, r, i, subtitle, &mut previews)
            }
            if (i + 1) % cols == 0 {
                y += row_height(i + 1 - cols, cols);
            }
        }
        for (icon, t, sub, cmd) in [
            (
                0xe610,
                "تحليل جودة الجدول",
                "توزيع المواد وفراغات المعلمين",
                "open:quality",
            ),
            (
                0xe4f4,
                "بيانات المستند والتوقيع",
                "اسم المدير ورقم الجدول والتاريخ",
                "open:document",
            ),
        ] {
            b.icon(R(w - 59., y, 36., 66.), icon, 22., b.accent);
            b.rt(R(20., y + 9., w - 88., 25.), t, 15., b.ink, false);
            b.rt(R(20., y + 33., w - 88., 24.), sub, 13., b.muted, false);
            b.hit(R(14., y, w - 28., 72.), cmd);
            y += INFO_HEIGHT;
        }
        (y + 4., w)
    }
    pub(crate) fn preview(&self, b: &mut Board) -> (f32, f32) {
        let app = &self.app;
        let w = b.w;
        let a = app.a();
        let opt = &app.db.report;
        let kind = app.report.as_str();
        let school = matches!(kind, "all" | "library");
        let mut y = if self.full {
            b.rt(
                R(14., 74. - self.y, w - 28., 29.),
                "معاينة التقرير",
                21.,
                b.ink,
                true,
            );
            127. - self.y
        } else if kind == "library" {
            self.gallery(b).0
        } else {
            // A short report used to be clamped back into the gallery on
            // tall screens. Each selection now has its own scroll origin.
            74. - self.y
        };
        let ready = match kind {
            "teacher" | "allocations" => !a.teachers.is_empty(),
            "needs" | "matrix" => !a.classes.is_empty() && !a.subjects.is_empty(),
            _ => !a.classes.is_empty(),
        };
        let mut wide = w;
        if !ready {
            let heading = TYPES
                .iter()
                .find(|t| t.0 == kind)
                .map_or("الجدول الكامل", |t| t.1);
            pages::label(b, &mut y, heading);
            b.row(
                R(14., y, w - 28., 80.),
                GLYPHS[1],
                0,
                "أكمل إعداد الجدول",
                match kind {
                    "teacher" | "allocations" => "أضف معلّمًا لعرض هذا التقرير",
                    "needs" | "matrix" => "أضف الصفوف والمواد ثم حدّد النصاب",
                    _ => "أضف صفًا لعرض هذا الجدول",
                },
                "nav:setup",
            );
            return (y + 80., w);
        }
        let extra = match opt.model {
            1 => 56.,
            3 | 6 if opt.weeks == 1 => 76.,
            3 | 6 => 115.,
            _ => 0.,
        };
        if school && !self.full && y >= b.h {
            return (y + 657. + 12. + 59., w);
        }
        let docs = self.displayed_pages();
        let p = &docs[0];
        if school {
            let h = if self.full { 269. + extra } else { 657. };
            b.card(R(14., y, w - 28., h));
            let mut u = y + 14.;
            if self.full {
                b.rt(
                    R(120., u, w - 148., 46.),
                    "الجدول الكامل",
                    17.,
                    b.ink,
                    false,
                );
                b.icon(R(89., u, 34., 46.), 0xe552, 16., b.accent);
                b.mid(R(34., u, 65., 46.), "المكتبة", 14., b.accent, false);
                b.hit(R(25., u, 103., 46.), "rep:library");
                u += 48.;
            }
            b.rt(R(32., u, w - 64., 28.), "نموذج الجدول", 13., b.ink, true);
            let cell = (w - 68.) / 3.;
            for (index, name) in [
                "النموذج الأول",
                "النموذج الثاني",
                "النموذج الثالث",
                "النموذج الرابع",
                "النموذج الخامس",
                "النموذج السادس",
            ]
            .iter()
            .enumerate()
            {
                let x = w - 28. - cell - (index % 3) as f32 * (cell + 6.);
                let rect = R(x, u + 33. + (index / 3) as f32 * 54., cell, 48.);
                let active = opt.model == index + 1;
                b.fill(rect, 13., if active { b.main } else { b.edge });
                if !active {
                    b.fill(rect.pad(1.), 12., b.bg);
                }
                b.mid(
                    rect.pad(3.),
                    name,
                    12.,
                    if active { WHITE } else { b.ink },
                    active,
                );
                b.hit(rect, format!("option:model:{}", index + 1));
            }
            u += 152.;
            if opt.model == 1 {
                let r = R(w - 57., u + 15., 18., 18.);
                b.fill(r, 2., if opt.template { b.main } else { b.edge });
                if opt.template {
                    b.icon(r, 0xe070, 16., WHITE)
                }
                b.rt(
                    R(30., u, w - 114., 48.),
                    "القالب المرجعي بـ ١٢ خانة",
                    13.,
                    b.ink,
                    false,
                );
                b.hit(R(28., u, w - 56., 49.), "option:template");
            } else if matches!(opt.model, 3 | 6) {
                let r = R(28., u + 10., w - 56., 48.);
                b.fill(r, 14., b.edge);
                b.fill(r.pad(1.), 13., b.bg);
                b.rt(R(40., u, w - 80., 20.), "تكرار الجدول", 11., b.muted, false);
                b.rt(
                    R(63., u + 17., w - 107., 33.),
                    ["أسبوع واحد", "أسبوعان", "٣ أسابيع", "٤ أسابيع"][opt.weeks - 1],
                    16.,
                    b.ink,
                    true,
                );
                b.icon(R(36., u + 10., 34., 48.), 0xe071, 14., b.muted);
                b.hit(r, "open:weeks");
                if opt.weeks > 1 {
                    b.rt(
                        R(29., u + 60., w - 58., 40.),
                        "يتكرّر الجدول نفسه في صفحة مستقلة لكل أسبوع\nبدءًا من التاريخ المحدد.",
                        11.5,
                        b.muted,
                        false,
                    )
                }
            }
            u += extra;
            if self.full {
                let width = (w - 62.).min(334.);
                let r = R(w - 28. - width * 0.41, u, width * 0.41, 42.);
                print_button(b, r);
                let back = R(r.0 - 6. - width * 0.45, u, width * 0.45, 42.);
                b.fill(back, 13., b.muted);
                b.fill(back.pad(0.8), 12., b.bg);
                b.icon(R(back.0 + back.2 - 28., u, 23., 42.), 0xe11e, 15., b.accent);
                b.mid(
                    R(back.0 + 5., u, back.2 - 34., 42.),
                    "العودة إلى المعاينة",
                    12.,
                    b.accent,
                    false,
                );
                b.hit(back, "full");
            } else {
                let bounds = R(28., u, w - 56., 415. - extra);
                if b.visible(bounds) {
                    let mut previews = self.previews.borrow_mut();
                    previews.adapt(b);
                    if previews
                        .sample
                        .as_ref()
                        .is_some_and(|(x, _, _)| *x != self.x)
                    {
                        previews.sample = None;
                    }
                    let (_, size, px) = previews.sample.get_or_insert_with(|| {
                        let mut thumb = Board::new(b.f, bounds.2, bounds.3, b.scale);
                        let (size, _) = self.tablet(&mut thumb, p, 0., 0., true);
                        (self.x, size, thumb.px)
                    });
                    wide = wide.max(*size + 56.);
                    b.px.draw_pixmap(
                        (28. * b.scale) as i32,
                        // Match the pixel row on either side of the cached scroll strip.
                        (u * b.scale + 0.5).floor() as i32,
                        px.as_ref(),
                        &PixmapPaint::default(),
                        Transform::identity(),
                        None,
                    );
                }
                b.btn(
                    R(28., y + h - 60., w - 56., 46.),
                    "فتح الجدول الكامل",
                    "full",
                    true,
                );
            }
            y += h + 12.;
        } else if p.individual {
            let count = p
                .rows
                .iter()
                .flatten()
                .filter(|cell| cell.lesson.is_some())
                .count();
            let heading = if kind == "teacher" {
                "جدول المعلّم"
            } else {
                "جدول الصف"
            };
            b.rt(R(110., y, w - 126., 36.), heading, 19., b.ink, true);
            let badge = R(15., y + 2., 83., 32.);
            b.fill(badge, 14., mix(b.surface, b.accent, 12));
            b.mid(badge, &ar(format!("{count} حصة")), 12., b.accent, true);
            y += 45.;
            b.card(R(14., y, w - 28., 76.));
            self.selector(b, y + 14., if kind == "class" { "c" } else { "t" });
            y += 89.;
        }
        if p.individual && !p.rows.iter().flatten().any(|cell| cell.lesson.is_some()) {
            pages::note(
                b,
                &mut y,
                if kind == "teacher" {
                    "لا توجد حصص موزّعة لهذا المعلّم. اختر معلّمًا آخر أو افتح توزيع الحصص."
                } else {
                    "لا توجد حصص موزّعة لهذا الصف. اختر صفًا آخر أو افتح توزيع الحصص."
                },
            );
            pages::button(b, &mut y, "توزيع الحصص", "nav:distribute", false);
        } else if kind == "needs" && p.rows.len() <= 2 {
            pages::note(
                b,
                &mut y,
                "لم تُحدَّد حصص مطلوبة بعد. أدخل نصاب المواد لكل صف.",
            );
            pages::button(b, &mut y, "تحديد النصاب", "nav:matrix", false);
        } else if school && a.lessons.is_empty() {
            pages::note(b, &mut y, "الجدول فارغ. يمكن توزيع الحصص من إعداد الجدول.");
            pages::button(b, &mut y, "توزيع الحصص", "nav:distribute", false);
        }
        if !self.full {
            print_button(b, R(14., y, w - 28., 46.));
            y += 59.;
        }
        if p.list() {
            return self.load_view(b, p, y);
        }
        if self.full || p.individual {
            if app.swap.is_some() {
                self.swap_hint(b, y);
            } else if self.report_undo {
                self.undo_hint(b, y);
            } else {
                b.rt(
                    R(14., y + 2., w - 28., if p.individual { 23. } else { 41. }),
                    if self.full {
                        "اضغط مطوّلًا لخيارات الحصة، أو اختر حصتين للتبديل.\nمرّر أفقيًا لعرض بقية الصفوف."
                    } else {
                        "اضغط حصتين من الشعبة نفسها للتبديل بينهما."
                    },
                    11.5,
                    b.ink,
                    !self.full,
                );
            }
            // Keep lesson coordinates stable while picking or cancelling a swap.
            y += 53.;
            if p.individual {
                return self.individual_cards(b, p, y);
            } else {
                for p in docs {
                    let (size, ht) = self.tablet(b, p, 14., y, false);
                    wide = wide.max(size + 28.);
                    y += ht + 20.
                }
                b.btn(
                    R(w - 179., y, 165., 43.),
                    "بيانات المستند",
                    "open:document",
                    false,
                );
                if self.report_undo {
                    b.btn(R(14., y, w - 201., 43.), "تراجع عن التعديل", "undo", false)
                }
                y += 50.;
            }
        }
        (y, wide)
    }
    // Use the same rows as print/export, but size lesson cards for fingers.
    // Keep the period column fixed on the right during horizontal scrolling.
    fn individual_cards(&self, b: &mut Board, p: &reports::Page, mut y: f32) -> (f32, f32) {
        let a = self.app.a();
        let layout = DaysLayout::new(b, a.days.len(), true);
        let DaysLayout {
            room,
            width,
            cw,
            edge,
            ..
        } = layout;
        let gutter = 52.;
        let class = p.kind == "class";
        let periods = if class {
            a.class_periods(self.app.c)
        } else {
            a.periods
        };
        let rh =
            ((b.viewport_h - (y + self.y) - 39. - 105.) / periods.max(1) as f32).clamp(48., 80.);
        if layout.track > 0. {
            let track = room - 4.;
            let thumb = track * room / width;
            let offset = (track - thumb) * (self.x / (width - room)).clamp(0., 1.);
            b.fill(R(16., y, track, 3.), 1.5, b.edge);
            b.fill(R(16. + track - thumb - offset, y, thumb, 3.), 1.5, b.accent);
            if b.anchors.swap.is_none() {
                b.mid(
                    R(16., y - 25., room, 22.),
                    "مرّر أفقيًا لرؤية بقية الأيام",
                    11.,
                    b.muted,
                    false,
                );
            }
            y += 9.;
        }
        b.anchors.labels = Some(y);
        layout.header(b, p, y, self.x);
        y += 39.;
        for (i, row) in p.rows.iter().enumerate().skip(1).take(periods) {
            let h = rh;
            if y + h <= 0. || y >= b.h {
                y += h;
                continue;
            }
            for (j, cell) in row.iter().enumerate().skip(1) {
                let x = edge + self.x - j as f32 * cw;
                if x >= edge || x + cw <= 14. {
                    continue;
                }
                let r = R(x, y, cw, h).pad(2.);
                if !class
                    && cell.lesson.is_none()
                    && !a
                        .classes
                        .iter()
                        .enumerate()
                        .any(|(index, _)| i <= a.period_limit(index, a.days[j - 1]))
                {
                    continue;
                }
                if class && i > a.period_limit(self.app.c, a.days[j - 1]) {
                    continue;
                }
                if let Some(l) = cell.lesson {
                    let (fg, bg) = self.card_colors(b, l, p.kind == "teacher");
                    b.fill(r, 10., mix(bg, fg, 11));
                    b.fill(r.pad(0.8), 9., bg);
                    let (title, detail) = cell.text.split_once('\n').unwrap_or((&cell.text, ""));
                    let short;
                    let detail = if !class && r.2 < 95. {
                        short = crate::pages::short_class(&a.classes[l.c].name);
                        &short
                    } else {
                        detail
                    };
                    let title = if r.2 < 104. {
                        title.replacen(' ', "\n", 1)
                    } else {
                        title.to_string()
                    };
                    let th = if title.contains('\n') {
                        r.3 * 0.53
                    } else {
                        r.3 * 0.33
                    };
                    let sy = r.1 + (r.3 - th - r.3 * 0.28) / 2.;
                    b.mid(R(r.0 + 2., sy, r.2 - 4., th), &title, 14., fg, true);
                    b.mid(
                        R(r.0 + 4., sy + th + 1., r.2 - 8., r.3 * 0.28),
                        detail,
                        12.5,
                        fg,
                        false,
                    );
                    if l.lock {
                        b.icon(R(r.0 + 2., r.1 + 2., 10., 10.), 0xe535, 9., fg);
                    }
                    self.swap_hit(b, r, &format!("cell:{}:{}", l.c, l.k));
                } else {
                    b.fill(r, 10., mix(b.surface, b.edge, 24));
                    b.mid(r, "—", 12., b.muted, false);
                    if let Some((c, _)) = self.app.swap {
                        if !class || c == self.app.c {
                            self.empty_target(b, r, c, a.days[j - 1] * 16 + i - 1);
                        }
                    }
                }
            }
            for mask in [R(0., y, 14., h), R(edge, y, gutter + 14., h)] {
                b.fill(mask, 0., b.bg);
                b.hit(mask, "");
            }
            let r = R(edge, y, gutter, h).pad(2.);
            b.fill(r, 10., b.edge);
            b.fill(r.pad(0.8), 9., b.surface);
            {
                let (start, end) = a.time(i - 1);
                let time = |t: usize| ar(format!("{:02}:{:02}", t / 60, t % 60));
                b.mid(R(r.0, r.1 + 3., r.2, r.3 * 0.35), &ar(i), 14., b.ink, true);
                b.mid(
                    R(r.0 + 2., r.1 + r.3 * 0.39, r.2 - 4., r.3 * 0.55),
                    &format!("{}\n{}", time(start), time(end)),
                    10.,
                    b.muted,
                    false,
                );
            }
            y += h;
        }
        (y + 9., width + gutter + 28.)
    }
    fn load_view(&self, b: &mut Board, p: &reports::Page, mut y: f32) -> (f32, f32) {
        let w = b.w;
        let available = w - 28.;
        let layout = LoadLayout::new(b, p);
        let width = layout.width;
        let rh = layout.rh;
        let footer = if width > available + 0.1 { 39. } else { 0. };
        let h = 60. + rh * p.rows.len() as f32 + footer;
        b.card(R(14., y, available, h));
        b.rt(R(112., y + 8., w - 140., 44.), &p.heading, 15., b.ink, true);
        let chip = R(28., y + 14., 75., 32.);
        b.alpha(chip, 12., b.main, 23);
        b.mid(
            chip,
            &ar(format!("{} حصة", p.rows.last().unwrap()[p.total()].text)),
            12.,
            b.accent,
            true,
        );
        y += 60.;
        if footer > 0. {
            let track = available - 24.;
            let ratio = (available - layout.fixed) / (width - layout.fixed);
            let thumb = track * ratio;
            let offset = (track - thumb) * (self.x / (width - available)).clamp(0., 1.);
            b.fill(R(26., y - 5., track, 3.), 1.5, b.edge);
            b.fill(
                R(w - 26. - thumb - offset, y - 5., thumb, 3.),
                1.5,
                b.accent,
            );
        }
        let start = y;
        b.anchors.labels = Some(y);
        let first_visible = ((-y / rh).floor() as usize).min(p.rows.len());
        let stop = (((b.h - y) / rh).ceil() as usize).min(p.rows.len());
        for r in first_visible..stop {
            layout.row(b, p, r, y + r as f32 * rh, self.x);
        }
        y += rh * p.rows.len() as f32;
        for x in [0., w - 14.] {
            b.fill(R(x, start, 14., y - start), 0., b.bg)
        }
        if footer > 0. {
            b.mid(
                R(14., y, available, footer),
                "مرّر أفقيًا لعرض بقية الأعمدة",
                11.,
                b.muted,
                false,
            )
        }
        (y + footer, width + 28.)
    }
    // Fixed headers are painted outside the scrolling pixel strip, just
    // before the system toolbar. They never alter print or export data.
    pub(crate) fn fixed_report_labels(&self, b: &mut Board, top: f32) {
        if !b.anchors.labels.is_some_and(|y| y < top) {
            return;
        }
        let Some(p) = self.active_report_page() else {
            return;
        };
        if p.individual {
            let layout = DaysLayout::new(b, self.app.a().days.len(), true);
            layout.header(b, p, top, self.x);
        } else {
            let layout = LoadLayout::new(b, p);
            b.hit(R(14., top, b.w - 28., layout.rh), "");
            // Fractional column widths leave antialiased seams. Paint an
            // opaque underlay so scrolled text cannot bleed through.
            b.fill(R(14., top, b.w - 28., layout.rh), 0., b.surface);
            layout.row(b, p, 0, top, self.x);
            b.fill(R(14., top + layout.rh, b.w - 28., 1.5), 0., b.edge);
        }
    }
    fn tablet(
        &self,
        b: &mut Board,
        p: &reports::Page,
        left: f32,
        top: f32,
        thumb: bool,
    ) -> (f32, f32) {
        if p.trial() {
            let rows = (0..p.rows.len()).collect::<Vec<_>>();
            let start = b.hits.len();
            let size = document::trial_grid(
                b,
                p,
                &rows,
                R(left, top, b.w - left * 2., 0.),
                self.x,
                false,
            );
            let hits = b.hits.split_off(start);
            if !thumb {
                for (rect, cmd) in hits {
                    self.swap_hit(b, rect, &cmd)
                }
            }
            return size;
        }
        let legacy = p.model == 1;
        let cards = p.model == 3;
        let avail = b.w - left * 2.;
        let mut y = top;
        let cols = p.rows[0].len();
        let sections = if legacy { (cols - 2) / 2 } else { cols - 2 };
        let cw = if legacy {
            76.
        } else if cards {
            90.
        } else {
            ((avail - 169.) / sections as f32).clamp(93., 180.)
        };
        let width = if legacy {
            134. + sections as f32 * 152. + (sections - 1) as f32 * 12.
        } else if cards {
            cw * cols as f32
        } else {
            169. + cw * sections as f32
        };
        let right = b.w - left + self.x.min((width - avail).max(0.));
        let color = 0x171717;
        if legacy {
            b.fill(R(left, y, avail, 50.), 0., WHITE);
            for (j, t) in [&p.school, &p.heading, &p.details].iter().enumerate() {
                let len = (width - 28.) / 3.;
                b.rt(
                    R(right - 14. - len * (j + 1) as f32, y + 9., len - 4., 32.),
                    t,
                    12.,
                    color,
                    false,
                )
            }
            y += 50.
        } else {
            let head = if cards { 88. } else { 116. };
            b.fill(R(left, y, avail, head), 0., WHITE);
            let mut v = y + 10.;
            if !cards {
                b.mid(R(left, v, avail, 23.), reports::MINISTRY, 12., color, false);
                v += 23.
            }
            for (t, h, size, bold) in if cards {
                [
                    (&p.school, 20., 12., false),
                    (&p.heading, 23., 14., true),
                    (&p.details, 22., 12., false),
                ]
            } else {
                [
                    (&p.heading, 26., 14., true),
                    (&p.school, 22., 12., false),
                    (&p.details, 22., 12., false),
                ]
            } {
                b.mid(R(left + 12., v, avail - 24., h), t, size, color, bold);
                v += h;
            }
            y += head;
        }
        let head = if legacy { 2 } else { 1 };
        let limit = if thumb {
            p.starts.get(1).copied().unwrap_or(p.rows.len())
        } else {
            p.rows.len()
        };
        for r in 0..limit {
            let start = p.starts.contains(&r);
            let count = p
                .starts
                .iter()
                .copied()
                .find(|&i| i > r)
                .unwrap_or(p.rows.len())
                - r;
            if start && r > head && (cards || legacy) {
                b.fill(R(left, y, avail, 12.), 0., WHITE);
                y += 12.
            }
            let rh = if legacy {
                if r < 2 {
                    32.
                } else {
                    36.
                }
            } else if cards {
                if r == 0 {
                    44.
                } else {
                    48.
                }
            } else if r == 0 {
                34.
            } else {
                43.
            };
            let mut x = right
                - if cards {
                    0.
                } else if legacy {
                    14.
                } else {
                    12.
                };
            if y < b.h && y + rh * count as f32 > 0. {
                if cards {
                    b.fill(R(left, y, avail, rh), 0., WHITE)
                }
                // Gaps between class pairs belong to the sheet, not the app surface.
                if legacy {
                    for i in 1..sections {
                        let gx = right - 120. - i as f32 * 164.;
                        if gx > b.w {
                            continue;
                        }
                        if gx + 12. < 0. {
                            break;
                        }
                        b.fill(R(gx, y, 12., rh), 0., WHITE)
                    }
                }
                for (c, cell) in p.rows[r].iter().enumerate() {
                    if legacy && c >= 4 && c % 2 == 0 {
                        x -= 12.
                    }
                    let cellw = if cards || c >= 2 {
                        cw
                    } else if c == 0 {
                        if legacy {
                            60.
                        } else {
                            62.
                        }
                    } else if legacy {
                        46.
                    } else {
                        83.
                    };
                    x -= cellw;
                    if legacy && (r == 0 && c > 1 && c % 2 == 1 || r == 1 && c < 2)
                        || !cards && r >= head && c == 0 && !start
                    {
                        continue;
                    }
                    let mut rect = R(x, y, cellw, rh);
                    if r == 0 && legacy {
                        if c < 2 {
                            rect.3 = 64.
                        } else {
                            rect.0 -= cw;
                            rect.2 *= 2.
                        }
                    }
                    if !cards && c == 0 && start {
                        rect.3 = rh * count as f32
                    }
                    if !b.visible(rect) {
                        continue;
                    }
                    if cards {
                        rect = rect.pad(2.2);
                        b.fill(rect, 9., cell.bg.unwrap_or(0xf9fafc))
                    } else {
                        b.fill(rect, 0., 0x919191);
                        b.fill(
                            rect.pad(0.5),
                            0.,
                            p.daycolors[r].unwrap_or(if legacy && r == 0 && c != 1 {
                                WHITE
                            } else {
                                0xe8e8e8
                            }),
                        );
                        if !legacy && start {
                            b.fill(R(x, y, cellw, 1.7), 0., 0x252525)
                        }
                    }
                    if !thumb {
                        if let Some(action) = cell.touch_action() {
                            self.swap_hit(b, rect, &action)
                        }
                    }
                    if legacy && c == 0 && start {
                        let mut title = Board::new(b.f, rect.3, rect.2, b.scale);
                        title.px.fill(tiny_skia::Color::TRANSPARENT);
                        title.mid(R(0., 0., rect.3, rect.2), &cell.text, 11., color, false);
                        let px = title.px;
                        b.px.draw_pixmap(
                            0,
                            0,
                            px.as_ref(),
                            &PixmapPaint::default(),
                            Transform::from_row(
                                0.,
                                -1.,
                                1.,
                                0.,
                                rect.0 * b.scale,
                                (rect.1 + rect.3) * b.scale,
                            ),
                            None,
                        );
                    } else if let Some((subject, teacher)) = cell.text.split_once('\n') {
                        b.mid(
                            R(x + 3., y + 3., cellw - 6., rh / 2. - 1.),
                            subject,
                            if cards { 10. } else { 11. },
                            color,
                            true,
                        );
                        b.mid(
                            R(x + 3., y + rh / 2., cellw - 6., rh / 2. - 2.),
                            teacher,
                            9.,
                            color,
                            false,
                        )
                    } else {
                        let txt = if legacy && r == 0 && c == 0 {
                            "الأيام".to_owned()
                        } else if legacy && r >= head && cell.text.chars().count() > 13 {
                            cell.text.replacen(' ', "\n", 1)
                        } else {
                            cell.text.clone()
                        };
                        b.mid(
                            rect.pad(2.),
                            &txt,
                            if legacy { 10.8 } else { 11. },
                            color,
                            !legacy && !cards,
                        )
                    }
                }
            }
            y += rh;
        }
        if !thumb {
            b.fill(R(left, y, avail, 48.), 0., WHITE);
            b.mid(R(left, y, avail, 48.), &p.footer, 12., color, false);
            y += 48.;
        }
        let margin = if legacy {
            14.
        } else if cards {
            0.
        } else {
            12.
        };
        if margin > 0. {
            let offset = self.x.min((width - avail).max(0.));
            for x in [left + offset + avail - width, b.w - left - margin + offset] {
                let r = R(x, top, margin, y - top);
                b.fill(r, 0., WHITE);
                b.hit(r, "");
            }
        }
        if left > 0. {
            for x in [0., b.w - left] {
                let r = R(x, top, left, y - top);
                b.fill(r, 0., b.bg);
                b.hit(r, "")
            }
        }
        (width, y - top)
    }
    // Read-only print preview. Use the same pagination, vector layout and glyphs
    // as the file writer. Only rasterize the visible sheets at a bounded scale.
    pub(crate) fn print_view(&self, b: &mut Board) -> (f32, f32) {
        let opt = &self.app.db.report;
        let (pw, ph) = opt.size();
        let pages = self.displayed_pages();
        let sheets = pages
            .iter()
            .map(|p| document::split(p, opt))
            .collect::<Vec<_>>();
        let count = sheets.iter().map(Vec::len).sum::<usize>();
        let width = (b.w - 24.) * (1. + self.magnify as f32 * 0.5);
        let height = width * ph / pw;
        let sx = b.w - 12. - width + self.x;
        let mut y = 76. - self.y;
        let mut number = 0;
        for (p, group) in pages.iter().zip(&sheets) {
            for (i, sheet) in group.iter().enumerate() {
                number += 1;
                if y + height + 32. >= 62. && y < b.h - 66. {
                    let scale = (b.scale * width / pw).min(3200. / pw.max(ph));
                    let mut doc = Board::new(b.f, pw, ph, scale);
                    document::paint(&mut doc, p, sheet, i, group.len());
                    let zoom = b.scale * width / pw / scale;
                    b.px.draw_pixmap(
                        0,
                        0,
                        doc.px.as_ref(),
                        &PixmapPaint {
                            quality: tiny_skia::FilterQuality::Bilinear,
                            ..Default::default()
                        },
                        Transform::from_row(zoom, 0., 0., zoom, sx * b.scale, y * b.scale),
                        None,
                    );
                    b.mid(
                        R(16., y + height, b.w - 32., 32.),
                        &ar(format!("الصفحة {number} من {count}")),
                        12.,
                        b.muted,
                        false,
                    );
                }
                y += height + 40.;
            }
        }
        b.fill(R(0., 0., b.w, 62.), 0., b.surface);
        b.rt(
            R(110., 8., b.w - 166., 46.),
            "معاينة الطباعة",
            17.,
            b.ink,
            true,
        );
        for (x, icon, cmd) in [
            (b.w - 52., 0xe04d, "back"),
            (10., 0xe1b5, "bigger"),
            (58., 0xe1b6, "smaller"),
        ] {
            let r = R(x, 9., 44., 44.);
            b.icon(r, icon, 20., b.accent);
            b.hit(r, cmd);
        }
        b.fill(R(0., b.h - 70., b.w, 70.), 0., b.surface);
        let cw = (b.w - 36.) / 2.;
        b.btn(R(14., b.h - 61., cw, 46.), "حفظ PDF", "write", false);
        b.btn(
            R(22. + cw, b.h - 61., cw, 46.),
            "فتح للطباعة",
            "write:view",
            true,
        );
        (y, width + 24.)
    }
    pub(crate) fn output(&self, b: &mut Board) {
        b.hits.clear();
        b.alpha(R(0., 0., b.w, b.h), 0., SCRIM, 115);
        b.hit(R(0., 0., b.w, b.h), "close");
        let o = &self.app.db.report;
        let data = matches!(
            self.app.report.as_str(),
            "all" | "library" | "class" | "teacher"
        );
        let split = reports::can_split(self.app.a(), &self.app.report);
        let offset = if split { 90. } else { 0. };
        let size =
            527. + offset - if data { 0. } else { 61. } - if o.format == 0 { 0. } else { 62. };
        let unit = (b.h / size).min(1.);
        let y = b.h - size * unit;
        let w = b.w;
        let rect = |x: f32, v: f32, width: f32, h: f32| R(x, y + v * unit, width, h * unit);
        let area = rect(0., 0., w, size + 28.);
        b.fill(area, 24., b.surface);
        b.hit(area, "");
        b.rt(
            rect(70., 0., w - 88., 62.),
            "الطباعة والتصدير",
            18.,
            b.ink,
            true,
        );
        let close = rect(12., 10., 44., 41.);
        b.sheet_close(close, "close");
        b.fill(rect(0., 62., w, 1.), 0., b.edge);
        b.rt(rect(18., 75., w - 36., 32.), "حجم الورق", 14., b.ink, false);
        tabs(
            b,
            rect(18., 109., w - 36., 56.),
            &reports::PAPER,
            o.paper,
            "paper",
        );
        b.rt(
            rect(18., 173., w - 36., 33.),
            "صيغة الملف",
            14.,
            b.ink,
            false,
        );
        tabs(
            b,
            rect(18., 207., w - 36., 56.),
            &reports::FORMATS,
            o.format,
            "format",
        );
        if split {
            b.rt(
                rect(18., 267., w - 36., 30.),
                "ترتيب الشعب",
                14.,
                b.ink,
                false,
            );
            tabs(
                b,
                rect(18., 299., w - 36., 54.),
                &["متجاورة حسب الصف", "ورقة لكل شعبة"],
                o.by_section as usize,
                "sections",
            );
        }
        let r = rect(18., 277. + offset, w - 36., 46.);
        b.alpha(r, 14., b.main, 21);
        b.mid(
            r.pad(6.),
            &match o.format {
                _ if split && o.by_section => "تُجمع صفوف الشعبة أ معًا، ثم صفوف ب وهكذا.".into(),
                0 => "عاين المستند قبل الطباعة أو احفظه بصيغة PDF.".into(),
                3 => "تُحفظ البيانات في جدول نصي دون تنسيق الورق.".into(),
                _ => format!("احفظ التقرير بصيغة {}.", reports::FORMATS[o.format]),
            },
            12.,
            b.accent,
            false,
        );
        let mut pos = 338. + offset;
        if o.format == 0 {
            b.btn(
                rect(18., pos, w - 36., 46.),
                "معاينة وطباعة",
                "preview",
                true,
            );
            b.icon(rect(w / 2. + 55., pos, 32., 46.), 0xe144, 17., WHITE);
            pos += 62.;
        }
        b.btn(
            rect(18., pos, w - 36., 46.),
            &format!("حفظ {}", reports::FORMATS[o.format]),
            "write",
            true,
        );
        b.icon(rect(w / 2. + 42., pos, 28., 46.), 0xe0b6, 17., WHITE);
        if data {
            b.btn(
                rect(18., pos + 63., w - 36., 44.),
                "بيانات المستند والتوقيع",
                "open:document",
                false,
            );
            b.icon(
                rect(w / 2. + 83., pos + 63., 28., 44.),
                0xe4f4,
                16.,
                b.accent,
            )
        }
    }
}
fn print_button(b: &mut Board, r: R) {
    b.fill(r, 13., b.main);
    b.mid(
        R(r.0, r.1, r.2 - 20., r.3),
        "الطباعة والتصدير",
        if r.2 < 170. { 11.5 } else { 14. },
        WHITE,
        true,
    );
    b.icon(
        R(
            r.0 + r.2 / 2. + if r.2 < 170. { 37. } else { 48. },
            r.1,
            28.,
            r.3,
        ),
        0xe144,
        16.,
        WHITE,
    );
    b.hit(r, "open:output")
}
fn tabs(b: &mut Board, r: R, labels: &[&str], sel: usize, id: &str) {
    b.fill(r, 15., b.bg);
    let w = (r.2 - 8.) / labels.len() as f32;
    for (j, t) in labels.iter().enumerate() {
        let rect = R(r.0 + r.2 - 4. - (j + 1) as f32 * w, r.1 + 4., w, r.3 - 8.);
        if j == sel {
            b.selected(rect);
        }
        b.text(
            rect.pad(3.),
            t,
            12.5,
            if j == sel { WHITE } else { b.muted },
            if j == sel { 2 } else { 0 },
            0,
        );
        b.hit(
            rect,
            if id == "trial" {
                format!("option:model:{}", j + 4)
            } else {
                format!("option:{id}:{}", j + (id == "model") as usize)
            },
        )
    }
}
