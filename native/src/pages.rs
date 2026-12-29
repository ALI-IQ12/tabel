use crate::{
    native::{item_title, GLYPHS},
    render::*,
    reports::ar,
    *,
};
pub(crate) fn mix(a: u32, b: u32, percent: u32) -> u32 {
    [16, 8, 0]
        .into_iter()
        .map(|shift| {
            let x = (a >> shift) & 255;
            let y = (b >> shift) & 255;
            ((x * (100 - percent) + y * percent + 50) / 100) << shift
        })
        .sum()
}
pub(crate) fn short_class(label: &str) -> String {
    let (grade, section) = reports::grade(label);
    if section.is_empty() {
        grade.to_owned()
    } else {
        format!("{grade} · {section}")
    }
}
fn setup_row_height(goals: bool) -> f32 {
    if goals {
        51.
    } else {
        65.
    }
}
fn matrix_name(a: &School, id: usize, narrow: bool) -> String {
    let cl = &a.classes[id];
    let (name, section) = reports::grade(&cl.name);
    if section.is_empty()
        || a.classes
            .iter()
            .filter(|other| reports::grade(&other.name).0 == name)
            .take(2)
            .count()
            == 1
    {
        return name.to_owned();
    }
    if narrow {
        if let Some(n) = stages::Stage::of(cl).slot(name) {
            return ar(format!("{} {section}", n + 1));
        }
    }
    format!("{name} {section}")
}
pub(crate) fn lesson_colors(subject: &Subject, surface: u32, dark: bool) -> (u32, u32) {
    if let Some(bg) = subject.tint {
        if dark {
            return (mix(bg, WHITE, 60), mix(surface, bg, 22));
        }
        let [r, g, b] = [16, 8, 0].map(|s| {
            let channel = ((bg >> s) & 255) as f32 / 255.;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        return (
            if r * 0.2126 + g * 0.7152 + b * 0.0722 > 0.179 {
                0x151b23
            } else {
                WHITE
            },
            bg,
        );
    }
    let accent = match reports::subject_kind(&subject.name) {
        Some(i) => [
            0x008677, 0x235fcc, 0x547916, 0x7742c7, 0xaf6905, 0xca3774, 0x0087a5,
        ][i],
        None if subject.name.contains("اجتماع") => 0xcd581b,
        None => 0x5e6683,
    };
    if dark {
        (mix(accent, WHITE, 63), mix(surface, accent, 29))
    } else {
        (mix(accent, 0, 18), mix(surface, accent, 12))
    }
}
pub(crate) fn button(
    b: &mut Board,
    y: &mut f32,
    title: &str,
    action: impl Into<String>,
    active: bool,
) {
    b.btn(R(16., *y, b.w - 32., 46.), title, action, active);
    *y += 55.;
}
pub(crate) const MAX_DAILY: usize = 12;
pub(crate) fn counter(b: &mut Board, r: R, key: &str, value: usize, max: usize) {
    let size = r.3.min(43.);
    b.mid(r, &ar(value), 16., b.ink, true);
    for (x, sym, move_up, enabled) in [
        (r.0, "−", false, value > 0),
        (r.0 + r.2 - size, "+", true, value < max),
    ] {
        let hit = R(x, r.1 + (r.3 - size) / 2., size, size);
        let fg = if enabled { b.accent } else { b.muted };
        b.alpha(hit.pad(2.), 12., fg, if enabled { 28 } else { 10 });
        b.mid(hit, sym, 22., fg, true);
        if enabled {
            b.hit(hit, format!("counter:{key}:{}:{max}", usize::from(move_up)));
        }
    }
}
fn stage_tabs(b: &mut Board, y: &mut f32, db: &Store) {
    let bar = R(14., *y, b.w - 28., 56.);
    b.fill(bar, 18., b.edge);
    b.fill(bar.pad(1.), 17., b.surface);
    let selected = db.stage();
    let step = (bar.2 - 10.) / 4.;
    for (i, &stage) in stages::STAGES.iter().enumerate() {
        let r = R(
            bar.0 + bar.2 - 5. - (i + 1) as f32 * step,
            *y + 5.,
            step,
            46.,
        );
        let on = stage == selected;
        if on {
            b.selected(r);
        } else if i > 0 && stages::STAGES[i - 1] != selected {
            b.fill(R(r.0 + step, *y + 18., 1., 20.), 0., b.edge);
        }
        b.mid(
            r.pad(3.),
            stage.label(),
            14.,
            if on { WHITE } else { b.ink },
            on,
        );
        b.hit(r, format!("stage:{i}"));
    }
    *y += 68.;
}
fn section_links(b: &mut Board, y: &mut f32, ids: &[usize], db: &Store) {
    // Keep long lists legible with one surface per section and one
    // uninterrupted touch target for each row.
    let row_h = (69. * b.zoom).clamp(65., 87.);
    let height = row_h * ids.len() as f32 + 8.;
    b.card(R(14., *y, b.w - 28., height));
    *y += 4.;
    for (k, &id) in ids.iter().enumerate() {
        let rect = R(19., *y, b.w - 38., row_h);
        if k > 0 {
            b.fill(R(29., *y, b.w - 58., 1.), 0., b.edge);
        }
        if b.visible(rect) {
            let (title, subtitle, tone) = match id {
                4 => {
                    let count = db.grade_rows().len();
                    let sub = match count {
                        0 => "لم تُضَف صفوف بعد".into(),
                        1 => "صف دراسي واحد".into(),
                        2 => "صفّان دراسيان".into(),
                        3..=10 => ar(format!("{count} صفوف دراسية")),
                        _ => ar(format!("{count} صفًا دراسيًا")),
                    };
                    (NAV[4].1, sub, 3)
                }
                15 => ("المدرسة وأوقات الدوام", item_title(&db.school, id), 0),
                3 => (NAV[id].1, item_title(&db.school, id), 2),
                5 => ("المواد والقيود", item_title(&db.school, id), 4),
                8 => ("متطلبات الحصص", item_title(&db.school, id), 1),
                18 => ("الحصص اليومية", item_title(&db.school, id), 5),
                _ => (NAV[id].1, item_title(&db.school, id), id % 7),
            };
            b.link_content(
                rect,
                GLYPHS[id],
                tone,
                title,
                &subtitle,
                format!("nav:{}", NAV[id].0),
            );
        }
        *y += row_h;
    }
    *y += 12.;
}
pub(crate) fn history_buttons(b: &mut Board, y: &mut f32, app: &App) {
    if app.history.is_empty() && app.redo.is_empty() {
        return;
    }
    let w = (b.w - 42.) / 2.;
    for (x, title, action, available) in [
        (24. + w, "تراجع", "undo", !app.history.is_empty()),
        (16., "إعادة", "redo", !app.redo.is_empty()),
    ] {
        let r = R(x, *y, w, 44.);
        let fg = if available { b.accent } else { b.muted };
        b.fill(r, 13., b.edge);
        b.fill(r.pad(1.), 12., if available { b.surface } else { b.bg });
        b.mid(R(x + 4., *y, w - 31., 44.), title, 13., fg, available);
        b.history_arrow(x + w / 2. + 24., *y + 23., action == "undo", fg);
        if available {
            b.hit(r, action);
        }
    }
    *y += 54.;
}
pub(crate) fn stats(b: &mut Board, y: f32, columns: &[(usize, &str)]) {
    let w = b.w - 28.;
    let step = w / columns.len() as f32;
    b.card(R(14., y, w, 82.));
    for (i, &(value, label)) in columns.iter().enumerate() {
        let x = b.w - 14. - (i + 1) as f32 * step;
        if i > 0 {
            b.fill(R(x + step, y + 20., 1., 42.), 0., b.edge)
        }
        b.mid(
            R(x + 5., y + 8., step - 10., 36.),
            &ar(value),
            21.,
            if i == 0 { b.accent } else { b.ink },
            true,
        );
        b.mid(
            R(x + 5., y + 42., step - 10., 29.),
            label,
            11.5,
            b.muted,
            false,
        );
    }
}
fn search_options(key: &str) -> &'static [(usize, &'static str)] {
    match key {
        "mode" => &[
            (2, "فراغات أقل للمعلمين"),
            (1, "توازن توقيت المواد"),
            (0, "أقل تغييرات على الجدول"),
            (3, "مقارنة الأولويات الثلاث"),
        ],
        "seconds" => &[
            (30, "٣٠ ثانية"),
            (60, "دقيقة"),
            (180, "٣ دقائق"),
            (600, "١٠ دقائق"),
        ],
        "spacing" | "gaps" | "balance" => &[(1, "عادية"), (2, "مهمة"), (3, "مهمة جدًا")],
        _ => &[],
    }
}
impl Native {
    pub(crate) fn ban_fields(&self, b: &mut Board, top: f32, x: f32) {
        let w = (b.w - 2. * x - 8.) / 2.;
        self.search_field(b, R(x + w + 8., top, w, 62.), "banclass", "الصف");
        self.search_field(b, R(x, top, w, 62.), "banday", "اليوم");
    }
    fn field_options<'a>(&'a self, key: &str) -> Vec<(usize, &'a str)> {
        let a = self.app.a();
        match key {
            "banclass" => std::iter::once((0, "جميع الصفوف"))
                .chain(
                    reports::ordered(a)
                        .into_iter()
                        .map(|i| (i + 1, a.classes[i].name.as_str())),
                )
                .collect(),
            "banday" => std::iter::once((0, "جميع الأيام"))
                .chain(a.days.iter().map(|&d| (d + 1, DAYS[d])))
                .collect(),
            _ => search_options(key).to_vec(),
        }
    }
    pub(crate) fn search_field(&self, b: &mut Board, r: R, key: &str, title: &str) {
        let current = n(&self.form, key);
        let label = self
            .field_options(key)
            .iter()
            .find(|v| v.0 == current)
            .map_or("", |v| v.1);
        let open = self.dropdown == key;
        b.fill(r, 14., if open { b.accent } else { b.edge });
        b.fill(r.pad(1.), 13., b.bg);
        let offset = if title.is_empty() { 0. } else { 21. };
        if !title.is_empty() {
            b.rt(
                R(r.0 + 42., r.1 + 4., r.2 - 56., 22.),
                title,
                11.5,
                b.muted,
                false,
            );
        }
        b.rt(
            R(r.0 + 42., r.1 + offset, r.2 - 56., r.3 - offset - 2.),
            label,
            14.,
            b.ink,
            true,
        );
        b.icon(
            R(r.0 + 9., r.1, 26., r.3),
            if open { 0xe074 } else { 0xe071 },
            17.,
            b.muted,
        );
        b.hit(r, format!("drop:{key}"));
    }
    pub(crate) fn search_menu(&self, b: &mut Board) {
        let key = &self.dropdown;
        let field = format!("drop:{key}");
        let Some((r, _)) = b.hits.iter().find(|(_, k)| k == &field).cloned() else {
            return;
        };
        let options = self.field_options(key);
        let current = n(&self.form, key);
        let page_size = (((b.h - 122.) / 48.).floor() as usize).clamp(2, 9);
        let pages = options.len().div_ceil(page_size).max(1);
        let page = self.dropdown_page.min(pages - 1);
        let rows = options
            .iter()
            .skip(page * page_size)
            .take(page_size)
            .collect::<Vec<_>>();
        let h = (rows.len() + usize::from(pages > 1)) as f32 * 48. + 12.;
        let top = if r.1 + r.3 + 5. + h < b.h - 16. {
            r.1 + r.3 + 5.
        } else {
            (r.1 - 5. - h).max(74.).min((b.h - h - 12.).max(0.))
        };
        let menu = if key.starts_with("ban") {
            R(20., top, b.w - 40., h)
        } else {
            R(r.0, top, r.2, h)
        };
        b.hits.clear();
        let screen = R(0., 0., b.w, b.h);
        b.hit(screen, "dismissdrop");
        b.alpha(screen, 0., SCRIM, 76);
        b.card(menu);
        if pages > 1 {
            let y = top + h - 50.;
            let w = (menu.2 - 24.) / 2.;
            for (x, t, p) in [
                (menu.0 + 8., "السابق", page.checked_sub(1)),
                (
                    menu.0 + w + 16.,
                    "التالي",
                    (page + 1 < pages).then_some(page + 1),
                ),
            ] {
                if let Some(idx) = p {
                    b.btn(R(x, y, w, 42.), t, format!("drop-page:{key}:{idx}"), false);
                }
            }
        }
        for (i, &&(id, label)) in rows.iter().enumerate() {
            let row = R(menu.0 + 6., top + 6. + i as f32 * 48., menu.2 - 12., 48.);
            let selected = id == current;
            let fg = if selected { b.accent } else { b.ink };
            if selected {
                b.fill(row, 12., mix(b.surface, b.accent, 12));
                let dot = R(row.0 + 12., row.1 + 16., 16., 16.);
                b.fill(dot, 8., fg);
                b.icon(dot, 0xe070, 12., if b.dark { BRAND } else { WHITE });
            }
            b.rt(
                R(row.0 + 37., row.1, row.2 - 49., 48.),
                label,
                14.,
                fg,
                selected,
            );
            b.hit(row, format!("set:{key}:{id}"));
        }
    }
}
fn segments(b: &mut Board, r: R, items: &[&str], selected: usize, command: &str) {
    b.fill(r, 14., b.edge);
    b.fill(r.pad(1.), 13., b.bg);
    let step = (r.2 - 8.) / items.len() as f32;
    for (i, label) in items.iter().enumerate() {
        let slot = R(
            r.0 + r.2 - 4. - (i + 1) as f32 * step,
            r.1 + 4.,
            step,
            r.3 - 8.,
        );
        if selected == i {
            b.selected(slot);
        }
        b.mid(
            slot.pad(3.),
            label,
            12.5,
            if selected == i { WHITE } else { b.muted },
            selected == i,
        );
        b.hit(R(slot.0, r.1, step, r.3), format!("{command}:{i}"));
    }
}

pub(crate) fn label(b: &mut Board, y: &mut f32, t: &str) {
    b.rt(R(20., *y, b.w - 40., 32.), t, SECTION, b.ink, true);
    *y += 40.;
}
pub(crate) fn note(b: &mut Board, y: &mut f32, t: &str) {
    let lines = b.wrap_ui(t, b.w - 56., ACTION, false);
    let h = lines.len() as f32 * (23. * b.zoom).max(20.) + 17.;
    b.card(R(14., *y, b.w - 28., h));
    b.rt(
        R(27., *y + 8., b.w - 54., h - 17.),
        &lines.join("\n"),
        13.,
        b.ink,
        false,
    );
    *y += h + 10.;
}
pub(crate) fn link(b: &mut Board, y: &mut f32, i: usize, a: &School) {
    let title = match i {
        15 => "المدرسة وأوقات الدوام",
        18 => "الحصص اليومية",
        8 => "متطلبات الحصص",
        5 => "المواد الدراسية",
        _ => NAV[i].1,
    };
    b.row(
        R(14., *y, b.w - 28., 79.),
        GLYPHS[i],
        match i {
            15 => 0,
            18 | 4 => 3,
            3 => 2,
            5 => 4,
            8 => 1,
            _ => i % 6,
        },
        title,
        &item_title(a, i),
        format!("nav:{}", NAV[i].0),
    );
    *y += 89.;
}
pub(crate) fn group(
    b: &mut Board,
    y: &mut f32,
    items: &[(&str, String)],
    selected: usize,
    columns: usize,
) {
    let cw = (b.w - 32. + 6.) / columns as f32 - 6.;
    for (i, (t, k)) in items.iter().enumerate() {
        let x = b.w - 16. - cw - (i % columns) as f32 * (cw + 6.);
        b.btn(R(x, *y, cw, 41.), t, k, i == selected);
        if i % columns == columns - 1 || i + 1 == items.len() {
            *y += 50.
        }
    }
}
pub(crate) fn choices(
    b: &mut Board,
    y: &mut f32,
    labels: &[&str],
    k: &str,
    current: usize,
    columns: usize,
) {
    group(
        b,
        y,
        &labels
            .iter()
            .enumerate()
            .map(|(i, &t)| (t, format!("set:{k}:{i}")))
            .collect::<Vec<_>>(),
        current,
        columns,
    )
}
impl Native {
    // This entire drawing is cached with the home header. No bitmap decoding
    // or calendar artwork allocation is needed during normal scrolling.
    fn agenda_art(&self, b: &mut Board, base: f32) {
        let u = (b.w / 390.).clamp(0.75, 1.02);
        let ox = 10. + (b.w * 0.34 - 118. * u).max(0.) * 0.5;
        let r = |x: f32, y: f32, w: f32, h: f32| R(ox + x * u, base + (y - 100.) * u, w * u, h * u);
        b.alpha(r(4., 8., 98., 92.), 44. * u, 0x8ed9ca, 20);
        b.alpha(r(17., 21., 86., 70.), 12. * u, SCRIM, 85);
        b.fill(r(16., 17., 84., 69.), 11. * u, 0xaad3cc);
        b.fill(r(16., 15., 84., 67.), 11. * u, 0xf6fcfa);
        b.fill(r(16., 15., 84., 20.), 10. * u, PEACH);
        b.fill(r(16., 25., 84., 9.), 0., PEACH);
        for x in [32., 75.] {
            b.fill(r(x, 10., 7., 14.), 3.5 * u, 0x26535a);
            b.fill(r(x + 1., 9., 5., 13.), 2.5 * u, 0xfffaf0);
        }
        for (j, c) in [
            0xbce2d8, 0xffcc9a, 0xa3c7d3, 0xbce2d8, 0xd2e5ec, 0x61b59f, 0xbce2d8, 0xffcc9a,
            0xffcc9a, 0xbce2d8, 0xd2e5ec, 0x61b59f,
        ]
        .iter()
        .enumerate()
        {
            b.fill(
                r(
                    24. + 18. * (j % 4) as f32,
                    41. + 12. * (j / 4) as f32,
                    14.,
                    9.,
                ),
                2.6 * u,
                *c,
            );
        }
        let clock = r(76., 55., 39., 39.);
        b.fill(clock, 20. * u, 0x143940);
        b.fill(clock.pad(2. * u), 18. * u, 0x68c0ae);
        b.fill(clock.pad(5. * u), 15. * u, 0xfffcf3);
        b.fill(r(94., 64., 3., 12.), 1.5 * u, BRAND);
        b.fill(r(94., 73., 10., 3.), 1.5 * u, BRAND);
        b.fill(r(93., 72., 5., 5.), 3. * u, 0xe09155);
        for (x, y, c) in [(4., 38., PEACH), (111., 16., 0xb3ebe0)] {
            b.fill(r(x, y + 4., 10., 2.), u, c);
            b.fill(r(x + 4., y, 2., 10.), u, c);
        }
    }
    pub(crate) fn chrome(&self, b: &mut Board) {
        let pg = &self.app.page;
        let (w, h) = (b.w, b.h);
        let home = pg == "home";
        let core = matches!(
            pg.as_str(),
            "home" | "setup" | "week" | "settings" | "reports"
        ) && !(pg == "reports" && self.app.report != "library");
        let top = if home { 234. - self.y.min(172.) } else { 62. };
        let bar = b.chrome_color();
        b.hit(R(0., 0., w, top), "");
        if home && top > 62. {
            let a = self.app.a();
            let base = top - 66.;
            b.fill(R(0., 0., w, top), 0., b.bg);
            let deep = if b.main == BRAND {
                if b.dark {
                    0x101012
                } else {
                    0x17171a
                }
            } else {
                mix(bar, WHITE, 7)
            };
            b.fill(R(0., -27., w, base + 27.), 24., deep);
            self.agenda_art(b, base);
            let left = (w * 0.39).min(w * 0.24 + 62.);
            let right = w - 17.;
            let area = right - left;
            b.icon(R(right - 15., base - 97., 15., 27.), 0xe067, 14., PEACH);
            b.rt(
                R(left, base - 97., area - 20., 27.),
                &ar(format!("العام الدراسي {}", a.year)),
                13.,
                PEACH,
                true,
            );
            b.rt(
                R(left, base - 71., area, 34.),
                if a.name.trim().is_empty() {
                    "مرحبًا بك في جدولي"
                } else {
                    &a.name
                },
                20.,
                WHITE,
                true,
            );
            let place = if !a.city.is_empty() {
                a.city.as_str()
            } else if !a.director.is_empty() {
                a.director.as_str()
            } else {
                "المدرسة وأوقات الدوام"
            };
            b.icon(R(right - 15., base - 39., 15., 27.), 0xe114, 14., 0xc4e5de);
            b.rt(
                R(left, base - 39., area - 19., 27.),
                place,
                13.,
                0xd5eae7,
                false,
            );
            b.hit(R(left, base - 103., area, 99.), "nav:school");
            let metrics = R(14., base + 10., w - 28., 56.);
            if self.app.db.no_stats {
                b.btn(metrics, "إعداد الجدول", "nav:setup", true);
            } else {
                b.card(metrics);
                let cw = metrics.2 / 3.;
                for (j, (n, label, nav, icon)) in [
                    (a.grade_groups().len(), "صفوف دراسية", "classes", 0xe233),
                    (a.teachers.len(), "معلّمًا", "teachers", 0xe1a3),
                    (a.lessons.len(), "حصة موزّعة", "week", 0xe2b6),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = w - 14. - (j + 1) as f32 * cw;
                    let center = x + cw * 0.5;
                    b.mid(
                        R(center - 34., metrics.1 + 3., 49., 26.),
                        &ar(n),
                        18.,
                        b.accent,
                        true,
                    );
                    b.icon(
                        R(center + 11., metrics.1 + 4., 21., 24.),
                        icon,
                        16.,
                        b.accent,
                    );
                    b.mid(
                        R(x + 2., metrics.1 + 27., cw - 4., 23.),
                        label,
                        12.,
                        b.muted,
                        true,
                    );
                    if j > 0 {
                        b.fill(R(x + cw, metrics.1 + 10., 1., 36.), 0., b.edge);
                    }
                    b.hit(R(x, metrics.1, cw, metrics.3), format!("nav:{nav}"));
                }
            }
        }
        b.fill(R(0., 0., w, 62.), 0., bar);
        let menu = R(w - 46., 5., 42., 52.);
        b.icon(menu, if core { 0xe118 } else { 0xe04d }, 20., WHITE);
        b.hit(menu, if core { "open:menu" } else { "back" });
        for (i, (icon, k)) in [
            (0xe05d, "open:notifications"),
            (if b.dark { 0xe17b } else { 0xe121 }, "dark"),
            (0xe154, "open:search"),
        ]
        .into_iter()
        .enumerate()
        {
            let r = R(9. + i as f32 * 41., 9., 41., 44.);
            b.icon(r, icon, 19., WHITE);
            b.hit(r, k);
        }
        if !self.app.seen {
            b.fill(R(32., 17., 9., 9.), 5., bar);
            b.fill(R(33., 18., 7., 7.), 4., PEACH);
        }
        if self.full && pg != "reports" {
            b.btn(
                R(w - 177., 10., 127., 42.),
                "العودة إلى المعاينة",
                "full",
                true,
            );
            return;
        }
        let distribute = R(137., 12., (w - 280.).clamp(52., 88.), 38.);
        b.fill(distribute, 12., PEACH);
        let glyph = if distribute.2 >= 72. { 22. } else { 0. };
        b.mid(
            R(distribute.0 + 4., 12., distribute.2 - glyph - 8., 38.),
            "توزيع",
            14.,
            BRAND,
            true,
        );
        if glyph > 0. {
            b.icon(
                R(distribute.0 + distribute.2 - 28., 12., 23., 38.),
                0xe35a,
                17.,
                BRAND,
            );
        }
        b.hit(distribute.pad(-2.), "nav:distribute");
        b.img(R(w - 79., 15., 32., 32.), false);
        let name_x = distribute.0 + distribute.2 + 7.;
        b.rt(
            R(name_x, 7., w - name_x - 85., 48.),
            "جدولي",
            23.,
            WHITE,
            true,
        );
        b.hit(R(name_x, 5., w - name_x - 46., 52.), "nav:home");
        b.fill(R(0., h - 93., w, 93.), 0., b.bg);
        b.hit(R(0., h - 93., w, 93.), "");
        b.alpha(R(14., h - 76., w - 28., 66.), 22., bar, 30);
        b.fill(R(14., h - 81., w - 28., 66.), 22., bar);
        if pg == "availability" {
            self.selection_toolbar(b);
        }
        let active = match pg.as_str() {
            "home" => 0,
            "reports" => 6,
            "settings" | "backup" | "more" => 14,
            "week" | "issues" | "absence" | "archive" => 2,
            _ => 1,
        };
        let width = (w - 40.) / 5.;
        for (j, id) in [0, 1, 2, 6, 14].into_iter().enumerate() {
            let x = w - 20. - width * (j + 1) as f32;
            let on = active == id;
            let r = R(x, h - 76., width, 56.);
            let fg = if on { PEACH } else { WHITE };
            if on {
                b.alpha(r, 16., WHITE, 25);
            }
            b.icon(R(x, h - 73., width, 26.), GLYPHS[id], 20., fg);
            b.mid(
                R(x + 2., h - 48., width - 4., 22.),
                if id == 2 { "الجدول" } else { NAV[id].1 },
                11.5,
                fg,
                true,
            );
            b.hit(r, format!("nav:{}", NAV[id].0));
        }
    }

    fn short_week(&self, b: &Board) -> bool {
        self.app.page == "week" && b.viewport_h < 818.
    }
    pub(crate) fn selector(&self, b: &mut Board, y: f32, kind: &str) {
        let a = self.app.a();
        let (label, name) = if kind == "c" {
            ("الصف / الشعبة", a.classes.get(self.app.c).map(|c| &c.name))
        } else {
            (
                "المعلّم",
                a.teachers
                    .get(if kind == "abs" {
                        self.app.absent
                    } else {
                        self.app.t
                    })
                    .map(|t| &t.name),
            )
        };
        let left = if self.app.page == "week" { 29. } else { 24. };
        let offset = if self.short_week(b) { 69. } else { 0. };
        let r = R(left + offset, y, b.w - left * 2. - offset, 48.);
        b.fill(r, 14., b.edge);
        b.fill(r.pad(1.), 13., b.bg);
        b.rt(
            R(r.0 + 42., y + 1., r.2 - 58., 18.),
            label,
            10.6,
            b.muted,
            false,
        );
        b.rt(
            R(66. + offset, y + 17., b.w - 82. - left - offset, 27.),
            name.map_or("اختر", |s| s),
            13.,
            b.ink,
            true,
        );
        b.icon(R(r.0 + 4., y, 38., 48.), 0xe071, 15., b.muted);
        b.hit(r, format!("open:pick:{kind}"));
    }
    fn week_header(&self, b: &mut Board, y: f32, cw: f32) {
        let edge = b.w - 52.;
        let mask = R(16., y, b.w - 32., 32.);
        b.hit(mask, "");
        b.fill(mask, 0., b.surface);
        for (j, &d) in self.app.a().days.iter().enumerate() {
            let x = edge - (j + 1) as f32 * cw + self.x;
            if x >= edge || x + cw <= 17. {
                continue;
            }
            b.text(R(x + 1., y, cw - 2., 30.), DAYS[d], 11., b.ink, 2, 0);
        }
        b.fill(R(0., y, 16., 32.), 0., b.bg);
        b.fill(R(edge, y, 36., 32.), 0., b.surface);
        b.fill(R(b.w - 16., y, 16., 32.), 0., b.bg);
        b.mid(R(edge, y, 23., 30.), "#", 11., b.ink, true);
        b.fill(R(16., y + 31., b.w - 32., 1.), 0., b.edge);
    }
    pub(crate) fn fixed_week_header(&self, b: &mut Board, top: f32) {
        if let Some((y, height, cw)) = b.anchors.week {
            if y < top && y + height > top + 32. {
                self.week_header(b, top, cw);
            }
        }
    }
    fn grid(&self, b: &mut Board, y: &mut f32, today: bool) -> f32 {
        let a = self.app.a();
        let w = b.w;
        let teacher = self.app.mode == "teacher" && !today;
        let order = if today {
            reports::ordered(a)
        } else {
            Vec::new()
        };
        let cols = if today { order.len() } else { a.days.len() };
        if cols == 0
            || !today
                && (if teacher {
                    a.teachers.is_empty()
                } else {
                    a.classes.is_empty()
                })
        {
            if today {
                *y += 32.;
            }
            b.row(
                R(16., *y, w - 32., 76.),
                GLYPHS[1],
                0,
                "إعداد الجدول",
                "أضف بيانات المدرسة للبدء",
                "nav:setup",
            );
            *y += 88.;
            return w;
        }
        let zoom = if today {
            1.
        } else {
            0.7 + self.app.zoom as f32 * 0.15
        };
        let gutter = if today { 45. } else { 52. };
        let inset = gutter + if today { 22. } else { 17. };
        let room = (w - inset).max(1.);
        let cw = if today {
            (room / cols as f32).max(41.)
        } else {
            room / cols as f32 * zoom.max(1.)
        };
        let width = cw * cols as f32;
        let closed = today && !a.days.contains(&self.home_date.day());
        let rows = if closed {
            0
        } else if today {
            a.classes
                .iter()
                .enumerate()
                .map(|(i, _)| a.period_limit(i, self.home_date.day()))
                .max()
                .unwrap_or(0)
        } else if teacher {
            a.periods
        } else {
            a.class_periods(self.app.c)
        };
        let h = if today {
            (b.viewport_h * 0.058).clamp(45., 56.)
        } else {
            // Use the grid position in document coordinates. The scrolling
            // backing store is taller than the physical display.
            let available = b.viewport_h - (*y + self.y) - 35. - 103.;
            let natural = (available / rows.max(1) as f32).clamp(40., 80.);
            (if self.app.compact {
                natural.min(44.)
            } else {
                natural
            } * zoom)
                .max(37.)
        };
        let height = 35. + h * rows as f32;

        // The controls and grid share a single paper surface.
        b.fill(R(16., *y, w - 32., height + 7.), b.radius, b.edge);
        b.fill(R(17., *y, w - 34., height + 6.), b.radius - 1., b.surface);
        b.fill(R(16., *y - 3., w - 32., b.radius + 5.), 0., b.edge);
        b.fill(R(17., *y - 3., w - 34., b.radius + 5.), 0., b.surface);

        for j in 0..cols {
            let x = w - gutter - (j + 1) as f32 * cw + self.x;
            if x >= w - gutter || x + cw < 17. {
                continue;
            }
            if today {
                let c = order[j];
                let title = matrix_name(a, c, cw < 78.);
                b.text(R(x + 1., *y, cw - 2., 30.), &title, 12.5, b.ink, 2, 0);
                b.hit(R(x, *y, cw, height), format!("find:week:{c}"))
            }
            for p in 0..rows {
                let k = (if today {
                    self.home_date.day()
                } else {
                    a.days[j]
                }) * 16
                    + p;
                let c = if today { order[j] } else { self.app.c };
                let r = R(x, *y + 32. + h * p as f32, cw, h).pad(1.8);
                if teacher
                    && !a
                        .classes
                        .iter()
                        .enumerate()
                        .any(|(index, _)| p < a.period_limit(index, k / 16))
                    && !a.lessons.iter().any(|l| l.t == self.app.t && l.k == k)
                {
                    continue;
                }
                if !teacher && p >= a.period_limit(c, k / 16) {
                    // No placeholder, + button or touch target outside the day.
                    continue;
                }
                let value = if teacher {
                    a.lessons
                        .iter()
                        .copied()
                        .find(|l| l.t == self.app.t && l.k == k)
                } else {
                    a.at(c, k)
                };
                if let Some(l) = value {
                    let (fg, bg) = self.card_colors(b, l, teacher);
                    b.fill(r, 9., bg);
                    let name = &a.subjects[l.s].name;
                    let text = if today && r.2 < 82. {
                        let short = match name.trim() {
                            "اللغة العربية" => "عربي",
                            "اللغة الإنجليزية" | "اللغة الانجليزية" => {
                                "إنجليزي"
                            }
                            "التربية الإسلامية" | "التربية الاسلامية" => {
                                "إسلامية"
                            }
                            "التربية الرياضية" => "رياضة",
                            "التربية الفنية" => "فنية",
                            "الرياضيات" => "رياضيات",
                            "الاجتماعيات" => "اجتماعيات",
                            "العلوم" => "علوم",
                            _ => name.as_str(),
                        };
                        short.replacen(' ', "\n", 1)
                    } else if !today && r.2 < 110. * b.zoom {
                        name.replacen(' ', "\n", 1)
                    } else {
                        name.to_string()
                    };
                    let compact_name;
                    let sub = if today {
                        a.teachers[l.t].name.split_whitespace().next().unwrap_or("")
                    } else if teacher && cw < 108. {
                        compact_name = short_class(&a.classes[l.c].name);
                        &compact_name
                    } else if teacher {
                        &a.classes[l.c].name
                    } else {
                        &a.teachers[l.t].name
                    };
                    let sh = if self.app.compact || (today && text.contains('\n')) {
                        0.
                    } else if today {
                        16.
                    } else {
                        (20. * b.zoom).min(r.3 * 0.29)
                    };
                    let th = (text.lines().count() as f32
                        * (if today { 15. } else { 20. * b.zoom }))
                    .min(r.3 - sh - if today { 0. } else { 5. });
                    b.mid(
                        R(r.0 + 2., r.1 + (r.3 - sh - th) / 2., r.2 - 4., th),
                        &text,
                        if today {
                            12.
                        } else if cw < 80. {
                            12.5
                        } else {
                            15.
                        },
                        fg,
                        true,
                    );
                    if sh > 0. {
                        b.mid(
                            R(r.0 + 2., r.1 + (r.3 + th - sh) / 2., r.2 - 4., sh),
                            sub,
                            if r.3 < 50. { 10. } else { 12. },
                            fg,
                            false,
                        )
                    }
                    if l.lock {
                        b.icon(R(r.0 + 2., r.1 + 1., 10., 10.), 0xe535, 9., fg)
                    }
                    if !today {
                        if self.app.highlight.is_some_and(|s| s != l.s) && self.app.swap.is_none() {
                            b.alpha(r, 10., b.surface, 170);
                        }
                        self.swap_hit(b, r, &format!("cell:{}:{k}", l.c));
                    }
                } else {
                    b.fill(r, 9., b.bg);
                    if !today && !teacher && p < a.period_limit(c, k / 16) {
                        b.mid(r, "+", 16., b.muted, false);
                        self.swap_hit(b, r, &format!("cell:{c}:{k}"))
                    } else if !today && teacher {
                        if let Some((section, _)) = self.app.swap {
                            self.empty_target(b, r, section, k);
                        }
                    }
                }
            }
        }
        for rect in [
            R(w - gutter, *y, gutter - 17., height - 12.),
            R(0., *y, 16., height),
        ] {
            b.fill(rect, 0., if rect.0 == 0. { b.bg } else { b.surface });
            b.hit(rect, "");
        }
        if today {
            b.mid(R(w - gutter, *y, 23., 30.), "#", 11., b.ink, true);
        } else {
            b.anchors.week = Some((*y, height, cw));
            self.week_header(b, *y, cw);
        }
        for i in 0..rows {
            b.mid(
                R(w - gutter, *y + 32. + h * i as f32, 23., h),
                &ar(i + 1),
                12.,
                b.ink,
                false,
            )
        }
        *y += height + 21.;
        if closed {
            note(
                b,
                y,
                "لا يوجد دوام في هذا اليوم. اضغط اسم الصف لفتح جدوله الأسبوعي أو اختر يوم دوام.",
            );
            button(
                b,
                y,
                &format!("عرض {}", DAYS[a.days[0]]),
                format!("weekday:{}", a.days[0]),
                false,
            );
        }
        if !teacher {
            let misplaced = a.outside_count();
            if misplaced > 0 {
                note(b,y,&ar(format!("هناك {misplaced} حصة خارج أوقات الصفوف في الجدول المحفوظ. راجع التوزيع لنقلها إلى أوقات الدوام.")));
                button(b, y, "مراجعة الحصص وإصلاح الجدول", "repair-limits", true);
            }
        }
        if width <= room + 0.1 {
            w
        } else {
            width + inset
        }
    }
    pub(crate) fn page(&self, b: &mut Board) -> (f32, f32) {
        let w = b.w;
        let app = &self.app;
        let a = app.a();
        let pg = app.page.as_str();
        let mut y = 82. - self.y;
        if pg == "reports" {
            return self.preview(b);
        }
        if pg == "home" {
            y = 248. - self.y;
            b.card(R(16., y, w - 32., 124.));
            let title = if self.home_date.stamp() == app.date {
                "جدول اليوم".into()
            } else {
                format!("جدول {}", DAYS[self.home_date.day()])
            };
            b.icon(R(w - 52., y + 10., 26., 38.), 0xe2b8, 19., b.accent);
            b.rt(R(150., y + 10., w - 208., 38.), &title, 17., b.ink, true);
            b.icon(R(23., y + 9., 22., 41.), 0xe04c, 16., b.accent);
            b.mid(
                R(45., y + 9., 91., 41.),
                "الجدول الكامل",
                13.,
                b.accent,
                true,
            );
            b.hit(R(21., y + 4., 124., 48.), "openfull");
            let date_box = R(25., y + 53., w - 50., 44.);
            b.fill(date_box, 12., b.edge);
            b.fill(date_box.pad(1.), 11., b.bg);
            b.mid(
                R(76., y + 53., w - 152., 44.),
                &format!("{} {}", self.home_date.label(), ar(self.home_date.0)),
                13.,
                b.ink,
                true,
            );
            b.icon(R(66., y + 53., 19., 44.), 0xe071, 14., b.accent);
            b.hit(R(67., y + 53., w - 134., 44.), "open:calendar");
            for (x, ic, act) in [
                (w - 68., 0xe073, "shift-day:prev"),
                (26., 0xe072, "shift-day:next"),
            ] {
                let r = R(x, y + 53., 42., 44.);
                b.fill(r.pad(4.), 10., b.surface);
                b.icon(r, ic, 16., b.accent);
                b.hit(r, act);
            }
            y += 103.;
            let wide = self.grid(b, &mut y, true);
            self.home_sections(b, &mut y);
            return (y, wide);
        }
        let chip_width = if pg == "classes" {
            let chip = R(16., y + 4., 93., 30.);
            b.fill(chip, 11., mix(b.surface, b.accent, 12));
            b.mid(chip.pad(3.), app.db.stage().label(), 13., b.accent, true);
            103.
        } else {
            0.
        };
        b.rt(
            R(
                15. + chip_width,
                if pg == "settings" { y - 12. } else { y },
                w - 30. - chip_width,
                38.,
            ),
            nav(pg).1,
            TITLE,
            b.ink,
            true,
        );
        y += 56.;
        match pg {
            "setup" => {
                stage_tabs(b, &mut y, &app.db);
                history_buttons(b, &mut y, app);
                for (t, ids) in [
                    ("البيانات الأساسية", &[15, 4, 3, 5, 8, 18, 7, 16][..]),
                    ("هندسة الجدول", &[9, 11][..]),
                    ("إدارة الجدول", &[10, 12, 13][..]),
                ] {
                    label(b, &mut y, t);
                    section_links(b, &mut y, ids, &app.db);
                    y += 8.;
                }
            }
            "week" => {
                for (i, (icon, action)) in [
                    (0xe0d0, "nav:reports"),
                    (0xe14c, "reload"),
                    (0xe0bb, "open:weekmenu"),
                ]
                .iter()
                .enumerate()
                {
                    let r = R(115. - i as f32 * 48., y - 56., 42., 40.);
                    b.icon(r, *icon, 18., b.accent);
                    b.hit(r, *action)
                }
                let tight = self.short_week(b);
                let controls = if app.swap_mode { 308. } else { 246. };
                b.card(R(16., y, w - 32., controls - if tight { 40. } else { 0. }));
                y += 10.;
                let r = R(29., y, w - 58., 52.);
                b.fill(r, 15., b.edge);
                b.fill(r.pad(1.), 14., b.bg);
                let tw = (r.2 - 10.) / 2.;
                for (i, (label, mode)) in [("جدول الصف", "class"), ("جدول المعلم", "teacher")]
                    .iter()
                    .enumerate()
                {
                    let rect = R(34. + (1 - i) as f32 * tw, y + 5., tw, 42.);
                    let active = app.mode == *mode;
                    if active {
                        if let Some(c) = b.selection {
                            b.fill(rect, 12., c)
                        } else {
                            b.selected(rect)
                        }
                    }
                    b.text(
                        rect,
                        label,
                        14.,
                        if active && b.selection.is_none() {
                            WHITE
                        } else if active {
                            b.accent
                        } else {
                            b.muted
                        },
                        2,
                        0,
                    );
                    b.hit(rect, format!("mode:{mode}"));
                }
                y += 62.;
                self.selector(b, y, if app.mode == "teacher" { "t" } else { "c" });
                y += 60.;
                let count = a
                    .lessons
                    .iter()
                    .filter(|l| {
                        if app.mode == "teacher" {
                            l.t == app.t
                        } else {
                            l.c == app.c
                        }
                    })
                    .count();
                let count_box = if tight {
                    R(29., y - 51., 61., 30.)
                } else {
                    R(w - 90., y, 61., 30.)
                };
                b.alpha(count_box, 8., 0x12a88c, 24);
                b.mid(
                    count_box,
                    &ar(format!("{count} حصة")),
                    12.,
                    if b.dark { 0x64ffda } else { 0x08755f },
                    false,
                );
                if !tight {
                    b.rt(R(29., y, w - 128., 30.), &ar(&a.year), 11., b.muted, false);
                    y += 40.;
                }
                let unit = (w - 58.) / 332.;
                let mut right = w - 29.;
                for (width, icon, label, action) in [
                    (
                        91.,
                        0xe040,
                        if app.compact {
                            "عرض مريح"
                        } else {
                            "عرض مختصر"
                        },
                        "compact",
                    ),
                    (
                        95.,
                        if self.full { 0xe11d } else { 0xe115 },
                        if self.full {
                            "إنهاء القراءة"
                        } else {
                            "ملء الشاشة"
                        },
                        "full",
                    ),
                    (71., 0xe249, "تبديل", "toggle-swap"),
                    (37.5, 0xe1b6, "", "zoom:0"),
                    (37.5, 0xe1b5, "", "zoom:1"),
                ] {
                    let cw = width * unit;
                    right -= cw;
                    let r = R(right, y, cw, 45.);
                    let swap = action == "toggle-swap";
                    let active = swap && app.swap_mode;
                    if swap {
                        let pill = R(right, y + 7., cw, 31.);
                        b.fill(pill, 16., if active { b.main } else { b.edge });
                        if !active {
                            b.fill(pill.pad(1.), 15., b.bg)
                        }
                    }
                    let fg = if active { WHITE } else { b.accent };
                    if label.is_empty() {
                        b.icon(r, icon, 15., fg)
                    } else {
                        b.icon(
                            R(right + cw - 27. * unit, y, 24. * unit, 45.),
                            icon,
                            if swap { 12. } else { 14. },
                            fg,
                        );
                        b.mid(
                            R(right + 3. * unit, y, cw - 31. * unit, 45.),
                            label,
                            10.,
                            if swap && !active { b.ink } else { fg },
                            false,
                        )
                    }
                    b.hit(r, action)
                }
                y += 47.;
                if app.swap_mode {
                    self.swap_hint(b, y);
                    y += 62.;
                }
                let wide = self.grid(b, &mut y, false);
                history_buttons(b, &mut y, app);
                self.subject_key(b, &mut y);
                return (y, wide);
            }
            "teachers" | "classes" | "subjects" => self.people_page(b, &mut y),
            "availability" => return self.availability_page(b, y),
            "matrix" | "limits" => return self.matrix_page(b, y),
            "school" => {
                let panel = R(16., y, w - 32., 121.);
                b.card(panel);
                let icon = R(w - 82., y + 16., 50., 50.);
                b.alpha(icon, 16., b.main, 24);
                b.icon(icon, GLYPHS[15], 26., b.accent);
                b.rt(R(32., y + 14., w - 126., 28.), &a.name, 16., b.ink, true);
                b.rt(R(32., y + 42., w - 126., 24.), &a.city, 12., b.muted, false);
                b.fill(R(30., y + 75., w - 60., 1.), 0., b.edge);
                b.rt(
                    R(32., y + 80., w - 64., 32.),
                    &ar(format!(
                        "{}   ·   {} أيام   ·   {} حصص",
                        a.year,
                        a.days.len(),
                        a.periods
                    )),
                    13.,
                    b.accent,
                    true,
                );
                y += 135.;
                let half = (w - 42.) / 2.;
                b.btn(
                    R(26. + half, y, half, 46.),
                    "بيانات المدرسة",
                    "open:school",
                    true,
                );
                b.btn(R(16., y, half, 46.), "توقيت الحصص", "open:times", false);
                y += 65.;
                let gap_count = (1..a.periods)
                    .filter(|&p| a.time(p).0 > a.time(p - 1).1)
                    .count();
                b.card(R(
                    16.,
                    y,
                    w - 32.,
                    59. + a.periods as f32 * 48. + gap_count as f32 * 34.,
                ));
                let col = (w - 52.) / 4.;
                for (j, title) in ["الحصة", "البداية", "النهاية", "المدة"].iter().enumerate()
                {
                    b.mid(
                        R(w - 26. - (j + 1) as f32 * col, y + 1., col, 44.),
                        title,
                        13.,
                        b.accent,
                        true,
                    );
                }
                y += 45.;
                for p in 0..a.periods {
                    let (x, z) = a.time(p);
                    if p > 0 && x > a.time(p - 1).1 {
                        let r = R(27., y + 2., w - 54., 30.);
                        let teal = if b.dark { 0x66e3cd } else { 0x08736a };
                        b.alpha(r, 9., teal, 24);
                        b.mid(
                            r,
                            &ar(format!("استراحة  ·  {} د", x - a.time(p - 1).1)),
                            12.,
                            teal,
                            true,
                        );
                        y += 34.;
                    }
                    if p % 2 == 0 {
                        b.alpha(R(24., y + 1., w - 48., 46.), 11., b.main, 14);
                    }
                    let titles = [
                        NUM[p].to_string(),
                        stamp(x),
                        stamp(z),
                        format!("{} د", z.saturating_sub(x)),
                    ];
                    for (j, v) in titles.iter().enumerate() {
                        b.mid(
                            R(w - 26. - (j + 1) as f32 * col, y, col, 48.),
                            &ar(v),
                            13.,
                            if j == 0 { b.accent } else { b.ink },
                            j == 0,
                        );
                    }
                    y += 48.;
                }
                y += 24.;
            }
            "settings" => theme::settings(b, &mut y, app),
            "archive" => {
                button(b, &mut y, "حفظ نسخة", "open:snapshot", true);
                button(b, &mut y, "اعتماد الجدول", "open:approve", false);
                for (i, v) in app.db.versions.iter().enumerate() {
                    let mut meta = vec![
                        format!("العام {}", v.school.year),
                        format!("{} حصة", v.school.lessons.len()),
                    ];
                    if let Some(calendar::Date(year, month, day)) = v
                        .date
                        .split(['T', ' '])
                        .next()
                        .and_then(calendar::Date::parse)
                    {
                        meta.push(format!(
                            "{day} {} {year}",
                            calendar::MONTHS[month as usize - 1]
                        ));
                    }
                    let (ink, bg) = b.tone(0);
                    let icon = R(w - 59., y + 5., 40., 40.);
                    b.fill(icon, 14., bg);
                    b.icon(icon, GLYPHS[12], 22., ink);
                    b.rt(R(19., y, w - 88., 27.), &v.title, 15., b.ink, true);
                    b.rt(
                        R(19., y + 27., w - 88., 23.),
                        &ar(meta.join("  ·  ")),
                        11.5,
                        b.muted,
                        false,
                    );
                    y += 59.;
                    group(
                        b,
                        &mut y,
                        &[
                            ("استعادة", format!("open:confirm:restore:{i}")),
                            ("مقارنة", format!("open:compare:{i}")),
                            ("نسخة عمل", format!("open:confirm:duplicate:{i}")),
                            ("حذف", format!("open:confirm:remove-version:{i}")),
                        ],
                        8,
                        4,
                    )
                }
            }
            "backup" => {
                let reload = R(16., y - 58., 43., 44.);
                b.icon(reload, 0xe14c, 19., b.accent);
                b.hit(reload, "reload");
                let (fg, bg) = b.tone(0);
                b.card(R(14., y, w - 28., 309.));
                let badge = R(w / 2. - 30., y + 32., 60., 60.);
                b.fill(badge, 21., bg);
                b.icon(badge, GLYPHS[13], 30., fg);
                b.mid(
                    R(26., y + 104., w - 52., 34.),
                    "نسخة من بيانات المدرسة",
                    16.,
                    b.ink,
                    true,
                );
                b.mid(R(32.,y+142.,w-64.,62.),"احفظ ملف JSON يشمل بيانات المدرسة والجداول\nوالأرشيف في مكان آمن لتتمكن من استعادته لاحقًا.",12.5,b.muted,false);
                b.btn(
                    R(44., y + 224., w - 88., 48.),
                    "إنشاء نسخة احتياطية",
                    "export",
                    true,
                );
                y += 327.;
                b.card(R(14., y, w - 28., 215.));
                b.mid(R(30., y + 13., w - 60., 36.), "الاستعادة", 15., b.ink, true);
                for (i, (icon, title, note, action)) in [
                    (
                        GLYPHS[13],
                        "استعادة نسخة احتياطية",
                        "تُحفظ نسخة طوارئ قبل استبدال البيانات.",
                        "pickbackup",
                    ),
                    (
                        GLYPHS[12],
                        "النسخ والاعتماد",
                        "أرشيف نسخ الجداول والمقارنة بينها",
                        "nav:archive",
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let top = y + 50. + i as f32 * 76.;
                    if i > 0 {
                        b.fill(R(34., top, w - 68., 1.), 0., b.edge);
                    }
                    b.icon(R(w - 63., top, 34., 76.), icon, 20., b.accent);
                    b.rt(R(54., top + 8., w - 124., 31.), title, 14., b.ink, true);
                    b.rt(R(54., top + 37., w - 124., 28.), note, 11.3, b.muted, false);
                    b.icon(R(19., top, 34., 76.), 0xe072, 16., b.muted);
                    b.hit(R(16., top, w - 32., 76.), action);
                }
                y += 233.;
                button(b, &mut y, "استعادة نسخة الطوارئ", "recover", false);
                button(b, &mut y, "استيراد نسخة من الحافظة", "read", false);
                note(b, &mut y, "انسخ نص JSON كاملًا أو ملف النسخة. إذا لم يسمح مدير الملفات بالنسخ فاختر «استعادة نسخة احتياطية».");
            }
            "issues" => {
                let check = conflicts(a, false);
                let blocks = preflight(a);
                let count = check.len() + blocks.len();
                note(
                    b,
                    &mut y,
                    &ar(format!(
                        "الحصص الموزعة {}    المتبقية {}    المثبّتة {}    الملاحظات {count}",
                        a.lessons.len(),
                        shortage(a),
                        a.lessons.iter().filter(|l| l.lock).count()
                    )),
                );
                if count == 0 {
                    label(b, &mut y, "لم تظهر تعارضات مانعة")
                } else {
                    for m in check.iter().chain(&blocks) {
                        note(b, &mut y, m)
                    }
                }
                button(b, &mut y, "إعادة الفحص", "reload", false);
                button(b, &mut y, "النسخ والاعتماد", "nav:archive", false);
                button(b, &mut y, "الإصلاح الجماعي الذكي", "open:deep", true);
            }
            "distribute" | "whatif" | "absence" => self.operations(b, &mut y),
            _ => {
                for i in 0..NAV.len() {
                    if i != 17 {
                        link(b, &mut y, i, a)
                    }
                }
            }
        }
        (y, w)
    }
}
impl Native {
    fn home_sections(&self, b: &mut Board, top: &mut f32) {
        let mut y = *top + 5.;
        let w = b.w;
        let a = self.app.a();
        let expanded = self.form.contains_key("homequality");
        let h = if expanded { 568. } else { 80. };
        b.card(R(16., y, w - 32., h));
        let (fg, bg) = b.tone(0);
        let icon = R(w - 74., y + 18., 44., 44.);
        b.fill(icon, 13., bg);
        b.icon(icon, 0xe610, 22., fg);
        b.rt(
            R(56., y + 11., w - 142., 29.),
            "تحليل جودة الجدول",
            15.,
            b.ink,
            true,
        );
        b.rt(
            R(56., y + 39., w - 142., 25.),
            "فراغات المعلمين وتوازن توزيع المواد",
            11.,
            b.muted,
            false,
        );
        b.icon(
            R(22., y, 35., 80.),
            if expanded { 0xe074 } else { 0xe071 },
            17.,
            b.muted,
        );
        b.hit(R(16., y, w - 32., 80.), "flip:homequality");
        if expanded {
            let mut line = y + 80.;
            for (v, label) in indicators(a).iter().zip([
                "فراغات المعلمين",
                "أكثر فراغات لمعلم في يوم",
                "مؤشر توازن المواد",
                "مؤشر تباعد التكرار",
            ]) {
                b.rt(R(98., line, w - 130., 34.), label, 13., b.ink, false);
                b.mid(R(26., line, 66., 34.), &ar(v), 14., b.accent, true);
                line += 34.;
            }
            b.rt(
                R(32., line, w - 64., 47.),
                "القيمة الأقل أفضل في هذه المقاييس. افحص التعارضات قبل اعتماد الجدول.",
                11.,
                b.muted,
                false,
            );
            line += 51.;
            b.btn(
                R(30., line, w - 60., 44.),
                "فتح التوزيع والتحسين",
                "nav:distribute",
                false,
            );
            line += 58.;
            b.rt(R(185., line, w - 215., 43.), "نبض الجدول", 15., b.ink, true);
            b.mid(
                R(25., line, 152., 43.),
                "فتح فحص التعارضات",
                12.,
                b.accent,
                true,
            );
            b.hit(R(25., line, 152., 43.), "nav:issues");
            line += 50.;
            for (j, (label, n)) in [
                ("حصص موزّعة", format!("{} من {}", a.lessons.len(), a.want())),
                (
                    "حصص مثبتة بقفل",
                    format!("{} حصة", a.lessons.iter().filter(|l| l.lock).count()),
                ),
            ]
            .iter()
            .enumerate()
            {
                let (fg, _) = b.tone(j);
                b.rt(R(132., line, w - 166., 40.), label, 13., b.ink, false);
                b.mid(R(28., line, 102., 40.), &ar(n), 13., fg, true);
                line += 40.;
            }
            b.rt(
                R(32., line, w - 64., 42.),
                "افتح الفحص لمعرفة المشكلات الفعلية، لا تعتمد على نسبة الاكتمال.",
                11.,
                b.muted,
                false,
            );
            b.btn(
                R(30., line + 52., w - 60., 45.),
                "إدارة بيانات المدرسة",
                "nav:school",
                false,
            );
        }
        y += h + 14.;
        let shortcuts = &self.app.db.shortcuts;
        b.card(R(16., y, w - 32., 73. + 59. * shortcuts.len() as f32));
        b.rt(
            R(135., y + 6., w - 168., 48.),
            "وصول سريع",
            SECTION,
            b.ink,
            true,
        );
        for (k, (icon, cmd)) in [(0xe116, "open:shortcut"), (0xe154, "open:search")]
            .iter()
            .enumerate()
        {
            let r = R(26. + k as f32 * 48., y + 6., 46., 46.);
            b.icon(r, *icon, 20., b.accent);
            b.hit(r, *cmd);
        }
        y += 59.;
        for (i, &idx) in shortcuts.iter().enumerate() {
            if i > 0 {
                b.fill(R(32., y, w - 64., 1.), 0., b.edge);
            }
            let (fg, bg) = b.tone(i % 4);
            let r = R(w - 73., y + 9., 41., 41.);
            b.fill(r, 13., bg);
            b.icon(r, GLYPHS[idx], 20., fg);
            b.rt(R(58., y, w - 146., 59.), NAV[idx].1, ITEM, b.ink, true);
            b.icon(R(26., y, 30., 59.), 0xe072, 16., b.muted);
            b.hit(R(22., y, w - 44., 59.), format!("nav:{}", NAV[idx].0));
            y += 59.;
        }
        y += 32.;
        b.card(R(16., y, w - 32., 245.));
        b.icon(R(w - 61., y + 11., 31., 36.), GLYPHS[6], 21., b.accent);
        b.rt(
            R(120., y + 11., w - 189., 36.),
            "توزيع الحصص",
            SECTION,
            b.ink,
            true,
        );
        b.mid(
            R(24., y + 11., 92., 36.),
            &ar(format!("{} حصة", a.lessons.len())),
            12.,
            b.accent,
            true,
        );
        b.rt(
            R(34., y + 49., w - 68., 26.),
            "عدد الحصص في أيام الأسبوع",
            11.,
            b.muted,
            false,
        );
        let mut counts = [0usize; 7];
        for l in &a.lessons {
            counts[l.k / 16] += 1;
        }
        let max = counts.iter().copied().max().unwrap_or(1).max(1) as f32;
        let unit = (w - 64.) / a.days.len().max(1) as f32;
        for (j, &d) in a.days.iter().enumerate() {
            let x = w - 32. - unit * (1 + j) as f32;
            let h = if counts[d] > 0 {
                12. + 74. * counts[d] as f32 / max
            } else {
                3.
            };
            let on = self.home_date.day() == d;
            b.mid(
                R(x, y + 165. - h, unit, 27.),
                &ar(counts[d]),
                12.,
                b.ink,
                true,
            );
            b.fill(
                R(x + 4., y + 193. - h, unit - 8., h),
                8.,
                if on {
                    b.accent
                } else {
                    mix(b.surface, b.accent, 24)
                },
            );
            b.mid(
                R(x, y + 199., unit, 30.),
                DAYS[d],
                11.,
                if on { b.accent } else { b.muted },
                on,
            );
            b.hit(R(x, y + 80., unit, 149.), format!("weekday:{d}"));
        }
        *top = y + 258.;
    }
    pub(crate) fn query_box(&self, b: &mut Board, r: R, key: &str, hint: &str) {
        let text = field(&self.form, key);
        let focused = self.inline_search();
        b.fill(r, 14., if focused { b.accent } else { b.edge });
        b.fill(r.pad(if focused { 1.6 } else { 1. }), 13., b.surface);
        b.icon(R(r.0 + r.2 - 40., r.1, 33., r.3), 0xe154, 17., b.muted);
        let area = R(r.0 + 43., r.1, r.2 - 89., r.3);
        b.rt(
            area,
            if text.is_empty() { hint } else { text },
            14.,
            if text.is_empty() { b.muted } else { b.ink },
            !text.is_empty(),
        );
        if focused && text.is_empty() {
            b.fill(R(r.0 + r.2 - 43., r.1 + 12., 1.5, r.3 - 24.), 1., b.accent)
        }
        b.hit(r, format!("edit:{key}"));
        if !text.is_empty() {
            let x = R(r.0 + 2., r.1, 41., r.3);
            b.icon(x, 0xe1b1, 16., b.muted);
            b.hit(x, format!("reset-query:{key}"))
        }
    }
    fn people_page(&self, b: &mut Board, y: &mut f32) {
        let a = self.app.a();
        let w = b.w;
        let k = self.app.page.as_str();
        if k == "classes" {
            let groups = self.app.db.grade_rows();
            if groups.is_empty() {
                b.card(R(14., *y, w - 28., 246.));
                let ico = R(w / 2. - 31., *y + 25., 62., 62.);
                b.fill(ico, 20., mix(b.surface, b.accent, 11));
                b.icon(ico, GLYPHS[4], 31., b.accent);
                b.mid(
                    R(26., *y + 95., w - 52., 32.),
                    "لا توجد صفوف بعد",
                    18.,
                    b.ink,
                    true,
                );
                b.mid(
                    R(26., *y + 128., w - 52., 30.),
                    "أضف صفًا، ثم حدّد أسماء الشُّعَب.",
                    14.,
                    b.muted,
                    false,
                );
                b.btn(
                    R(w / 2. - 80., *y + 174., 160., 46.),
                    "+ إضافة صف",
                    "open:gradeform:new",
                    true,
                );
                *y += 256.;
                return;
            }
            let sections = groups.iter().map(|g| g.members.len()).sum::<usize>();
            let summary = match (groups.len(), sections) {
                (1, 0) => "صف دراسي واحد".to_owned(),
                (2, 0) => "صفّان دراسيان".to_owned(),
                (n, 0) => format!("{n} صفوف دراسية"),
                (1, n) => format!("صف واحد · {n} شعبة"),
                (2, n) => format!("صفّان · {n} شعبة"),
                (n, m) => format!("{n} صفوف · {m} شعبة"),
            };
            b.rt(R(165., *y, w - 182., 46.), &ar(summary), 14., b.ink, true);
            b.btn(
                R(14., *y, 138., 46.),
                "+ إضافة صف",
                "open:gradeform:new",
                true,
            );
            *y += 58.;
            let query = field(&self.form, "filter");
            self.query_box(b, R(14., *y, w - 28., 45.), "filter", "ابحث عن صف أو شعبة");
            *y += 58.;
            let query = review::normalize(query);
            let before = *y;
            for (index, row) in groups.into_iter().enumerate() {
                let grade = row.title;
                let ids = &row.members;
                if !query.is_empty()
                    && !review::normalize(grade).contains(&query)
                    && !ids
                        .iter()
                        .any(|&i| review::normalize(&a.classes[i].name).contains(&query))
                {
                    continue;
                }
                let top = *y;
                let card = R(14., top, w - 28., 130.);
                b.card(card);
                let (fg, bg) = b.tone([0, 2, 4, 3, 7, 5][index % 6]);
                let ico = R(w - 71., top + 13., 44., 44.);
                b.fill(ico, 13., bg);
                b.icon(ico, GLYPHS[4], 21., fg);
                b.rt(R(45., top + 10., w - 127., 27.), grade, 16., b.ink, true);
                let open = ids.first().is_some_and(|id| {
                    self.form.contains_key(&format!("group{id}")) || !query.is_empty()
                });
                let (add, edit, info) = if let Some(&id) = ids.first() {
                    let total = ids
                        .iter()
                        .map(|&i| a.classes[i].goals.iter().sum::<usize>())
                        .sum::<usize>();
                    let info = ar(format!("{} شعبة · {} حصة", ids.len(), total));
                    b.icon(
                        R(22., top + 11., 26., 44.),
                        if open { 0xe074 } else { 0xe071 },
                        16.,
                        b.muted,
                    );
                    b.hit(R(14., top, w - 28., 67.), format!("flip:group{id}"));
                    (
                        format!("open:newsection:{id}"),
                        format!("open:gradeform:{id}"),
                        info,
                    )
                } else {
                    let index = row.template.expect("empty grade has a template");
                    (
                        format!("template:{index}"),
                        format!("open:edit-template:{index}"),
                        "لم تُضَف شعب بعد".into(),
                    )
                };
                b.rt(R(45., top + 37., w - 127., 22.), &info, 13., b.muted, false);
                let unit = (w - 64.) / 3.;
                for (j, (title, action, color)) in [
                    ("إضافة شعبة", add, b.accent),
                    ("تعديل الصف", edit, b.ink),
                    (
                        "حذف الصف",
                        format!("open:confirm:remove-grade:{}", row.key()),
                        if b.dark { 0xff9b9b } else { 0xb32943 },
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let r = R(
                        w - 26. - unit - (unit + 6.) * j as f32,
                        top + 73.,
                        unit,
                        45.,
                    );
                    b.fill(
                        r,
                        12.,
                        mix(
                            b.surface,
                            color,
                            if b.dark {
                                16
                            } else if j == 1 {
                                5
                            } else {
                                9
                            },
                        ),
                    );
                    if j == 0 {
                        b.fill(r, 12., b.main);
                    }
                    b.mid(
                        r.pad(3.),
                        title,
                        13.,
                        if j == 0 { WHITE } else { color },
                        true,
                    );
                    b.hit(r, action);
                }
                *y += 142.;
                if open {
                    let ordered = reports::ordered(a);
                    for i in ordered.into_iter().filter(|i| ids.contains(i)) {
                        let cl = &a.classes[i];
                        let (grade, section) = reports::grade(&cl.name);
                        let card = R(20., *y, w - 60., 69.);
                        let bg = if b.dark { 0x142d2b } else { 0xe3f4ef };
                        let text = if b.dark { 0x9ee6d5 } else { 0x115e52 };
                        let line = if b.dark { 0x347c70 } else { 0x87c7b7 };
                        let stem = w - 28.;
                        b.fill(R(stem, *y - 14., 2., 50.), 1., line);
                        b.fill(R(w - 40., *y + 33., 14., 2.), 1., line);
                        b.fill(card, 16., bg);
                        let badge = R(w - 96., *y + 11., 45., 46.);
                        b.fill(badge, 14., if b.dark { 0x215049 } else { 0xbfe6da });
                        b.mid(
                            badge.pad(3.),
                            if section.is_empty() { "–" } else { section },
                            19.,
                            text,
                            true,
                        );
                        let title = if section.is_empty() {
                            cl.name.clone()
                        } else {
                            format!("الشعبة {section} · {grade}")
                        };
                        b.rt(R(65., *y + 8., w - 173., 27.), &title, 14., text, true);
                        b.rt(
                            R(65., *y + 34., w - 173., 23.),
                            &ar(format!("{} حصة في الأسبوع", cl.goals.iter().sum::<usize>())),
                            11.5,
                            text,
                            false,
                        );
                        b.icon(R(27., *y + 12., 36., 45.), 0xe4f4, 16., text);
                        b.hit(card, format!("open:class:{i}"));
                        *y += 78.;
                    }
                    *y += 6.;
                }
            }
            if *y == before {
                note(b, y, "لم يُعثر على صف أو شعبة بهذا الاسم.");
            }
            return;
        }
        let (title, kind, items) = match k {
            "subjects" => ("مادة", "subject", a.subjects.len()),
            "teachers" => ("معلّم", "teacher", a.teachers.len()),
            _ => ("شعبة", "class", a.classes.len()),
        };
        b.card(R(14., *y, w - 28., 136.));
        *y += 14.;
        b.rt(
            R(176., *y, w - 207., 47.),
            &ar(format!("{items} {title}")),
            16.,
            b.ink,
            true,
        );
        b.btn(
            R(28., *y, 145., 47.),
            &format!("+ إضافة {title}"),
            format!("open:{kind}:new"),
            true,
        );
        *y += 60.;
        let query = review::normalize(field(&self.form, "filter"));
        self.query_box(
            b,
            R(28., *y, w - 56., 48.),
            "filter",
            if kind == "teacher" {
                "ابحث باسم المعلم أو المادة"
            } else {
                "ابحث باسم المادة"
            },
        );
        *y += 76.;
        let before = *y;
        for i in 0..items {
            let (name, sub) = match k {
                "teachers" => {
                    let t = &a.teachers[i];
                    (
                        &t.name,
                        t.subjects
                            .iter()
                            .map(|&s| a.subjects[s].name.clone())
                            .collect::<Vec<_>>()
                            .join("، "),
                    )
                }
                "classes" => {
                    let c = &a.classes[i];
                    (
                        &c.name,
                        ar(format!("{} حصة في الأسبوع", c.goals.iter().sum::<usize>())),
                    )
                }
                _ => (
                    &a.subjects[i].name,
                    ar(format!(
                        "{} حصة في الأسبوع",
                        a.classes.iter().map(|c| c.goals[i]).sum::<usize>()
                    )),
                ),
            };
            if !query.is_empty()
                && !review::normalize(name).contains(&query)
                && !review::normalize(&sub).contains(&query)
            {
                continue;
            }
            let top = *y;
            if kind == "class" {
                b.row(
                    R(14., top, w - 28., 80.),
                    GLYPHS[4],
                    3,
                    name,
                    &sub,
                    format!("open:class:{i}"),
                );
                *y += 92.;
                continue;
            }
            let expanded = self.app.expanded_subject == Some(i);
            let h = if kind == "teacher" {
                178.
            } else if expanded {
                290. + a.periods.div_ceil(2) as f32 * 47.
            } else {
                158.
            };
            b.card(R(14., top, w - 28., h));
            let r = R(w - 69., top + 18., 43., 43.);
            let (fg, bg) = b.tone(i % 7);
            b.fill(r, 12., bg);
            if kind == "teacher" {
                b.mid(
                    r,
                    &name
                        .split_whitespace()
                        .filter_map(|s| s.chars().next())
                        .take(2)
                        .collect::<String>(),
                    14.,
                    fg,
                    true,
                )
            } else {
                b.icon(r, GLYPHS[5], 22., fg)
            }
            b.rt(R(68., top + 16., w - 146., 25.), name, 15., b.ink, true);
            b.rt(R(68., top + 42., w - 146., 20.), &sub, 12., b.muted, false);
            b.icon(R(25., top + 15., 44., 42.), 0xe4f4, 19., b.accent);
            b.hit(R(14., top, w - 28., 73.), format!("open:{kind}:{i}"));
            if kind == "teacher" {
                let total = a.teachers[i].load;
                let done = a.lessons.iter().filter(|l| l.t == i).count();
                b.rt(
                    R(100., top + 72., w - 130., 26.),
                    "النصاب الأسبوعي",
                    12.,
                    b.muted,
                    false,
                );
                b.mid(
                    R(24., top + 72., 70., 26.),
                    &ar(format!("{done} / {total}")),
                    12.,
                    b.ink,
                    false,
                );
                let ratio = (done as f32 / total.max(1) as f32).min(1.);
                b.fill(R(29., top + 106., w - 58., 5.), 3., b.edge);
                b.fill(
                    R(
                        w - 29. - (w - 58.) * ratio,
                        top + 106.,
                        (w - 58.) * ratio,
                        5.,
                    ),
                    3.,
                    fg,
                );
                let delete_rect = R(18., top + 123., 48., 48.);
                b.mid(
                    delete_rect,
                    "حذف",
                    13.,
                    if b.dark { 0xff9b9b } else { 0xb32943 },
                    false,
                );
                b.hit(delete_rect, format!("open:confirm:delete:teacher:{i}"));
                for (j, (t, c)) in [("جدول المعلم", "teachweek"), ("الإتاحة", "teachoff")]
                    .iter()
                    .enumerate()
                {
                    let r = R(
                        67. + (1 - j) as f32 * (w - 87.) / 2.,
                        top + 123.,
                        (w - 87.) / 2.,
                        48.,
                    );
                    b.mid(r, t, 13., b.accent, false);
                    b.hit(r, format!("{c}:{i}"))
                }
            } else {
                let s = &a.subjects[i];
                b.btn(
                    R(27., top + 75., 148., 39.),
                    if expanded {
                        "إخفاء القيود"
                    } else {
                        "عرض القيود"
                    },
                    format!("unfold:{i}"),
                    false,
                );
                b.rt(
                    R(184., top + 75., w - 211., 39.),
                    &ar(format!(
                        "{} معلمين",
                        a.teachers
                            .iter()
                            .filter(|t| t.subjects.contains(&i))
                            .count()
                    )),
                    13.,
                    b.ink,
                    false,
                );
                b.rt(
                    R(28., top + 115., w - 56., 31.),
                    &if s.blocked.is_empty() && s.bans.is_empty() {
                        "لا توجد فترات ممنوعة".into()
                    } else {
                        ar(format!(
                            "عدد قيود المنع · {}",
                            s.blocked.len() + s.bans.len()
                        ))
                    },
                    12.,
                    b.muted,
                    false,
                );
                if expanded {
                    self.ban_fields(b, top + 146., 27.);
                    b.rt(
                        R(24., top + 218., w - 50., 28.),
                        "الفترات الممنوعة",
                        14.,
                        b.ink,
                        true,
                    );
                    for p in 0..a.periods {
                        let width = (w - 64.) / 2.;
                        let r = R(
                            28. + (1 - p % 2) as f32 * (width + 8.),
                            top + 253. + (p / 2) as f32 * 47.,
                            width,
                            39.,
                        );
                        let except = matches!(ban_scope(&self.form,p), (_,Some(c),Some(d)) if s.exceptions.contains(&(p,c,d)));
                        let inherited = if except {
                            None
                        } else {
                            inherited_ban(&self.form, |c, d| {
                                s.selected((p, c.checked_sub(1), d.checked_sub(1)))
                            })
                        };
                        b.btn(
                            r,
                            &period_label(p, inherited),
                            inherited.map_or_else(
                                || format!("block:{i}:{p}"),
                                |scope| format!("inherited:{scope}"),
                            ),
                            inherited.is_some() || s.selected(ban_scope(&self.form, p)),
                        )
                    }
                    b.rt(
                        R(27., top + h - 37., w - 54., 30.),
                        &ar(format!(
                            "الحد اليومي {} · تُجمع القيود العامة والخاصة",
                            s.cap
                        )),
                        12.,
                        b.muted,
                        false,
                    );
                }
            }
            *y += h + 16.;
        }
        if *y == before && !query.is_empty() {
            note(b, y, "لا توجد نتائج. جرّب اسمًا آخر.");
        }
    }
    fn selection_toolbar(&self, b: &mut Board) {
        let chosen = filter_ids(&self.form, "chosen", 112);
        if chosen.is_empty() {
            return;
        }
        let blocked = chosen
            .iter()
            .filter(|&&k| self.app.availability(k).0)
            .count();
        let y = b.h - 190.;
        let dock = R(0., y, b.w, 98.);
        b.fill(dock, 0., b.surface);
        b.hit(dock, "");
        b.fill(R(0., y, b.w, 1.), 0., b.edge);
        b.rt(
            R(122., y + 1., b.w - 138., 36.),
            &ar(format!("{} فترة محددة", chosen.len())),
            13.,
            b.ink,
            true,
        );
        let reset = R(14., y, 108., 39.);
        b.mid(reset, "مسح التحديد", 12., b.accent, true);
        b.hit(reset, "unselect");
        let w = (b.w - 36.) / 2.;
        for (x, text, cmd, enabled) in [
            (
                22. + w,
                "منع المحدد",
                "availability-set:block",
                blocked < chosen.len(),
            ),
            (
                14.,
                "إزالة منع المحدد",
                "availability-set:allow",
                blocked > 0,
            ),
        ] {
            let rect = R(x, y + 40., w, 46.);
            if enabled {
                b.btn(rect, text, cmd, x > 14.)
            } else {
                b.fill(rect, 12., b.bg);
                b.mid(rect, text, 13., b.muted, false);
            }
        }
    }
    fn availability_page(&self, b: &mut Board, mut y: f32) -> (f32, f32) {
        let a = self.app.a();
        let w = b.w;
        let Some(t) = a.teachers.get(self.app.t) else {
            link(b, &mut y, 3, a);
            return (y, w);
        };
        b.card(R(14., y, w - 28., 142.));
        self.selector(b, y + 14., "t");
        let half = (w - 58.) / 2.;
        let scope = self
            .app
            .scope_c
            .checked_sub(1)
            .filter(|&id| id < a.classes.len())
            .map(|id| a.grade_label(id));
        for (x, title, cmd) in [
            (
                29. + half,
                scope.as_deref().unwrap_or("جميع الصفوف"),
                "scope-c",
            ),
            (
                24.,
                self.app
                    .scope_s
                    .checked_sub(1)
                    .and_then(|s| a.subjects.get(s))
                    .map_or("جميع المواد", |s| s.name.as_str()),
                "scope-s",
            ),
        ] {
            let r = R(x, y + 77., half, 49.);
            b.fill(r, 12., b.edge);
            b.fill(r.pad(1.), 11., b.bg);
            b.rt(R(x + 30., r.1, half - 40., r.3), title, 13., b.ink, true);
            b.icon(R(x + 2., r.1, 26., r.3), 0xe071, 13., b.muted);
            b.hit(r, format!("open:pick:{cmd}"));
        }
        y += 156.;
        let mut count = 0;
        let mut inherited = false;
        for &d in &a.days {
            for p in 0..a.periods {
                let (off, locked) = self.app.availability(d * 16 + p);
                count += usize::from(off);
                inherited |= locked;
            }
        }
        let hint = if inherited { 42. } else { 0. };
        let grid = (a.periods + 1) as f32 * 47.;
        b.card(R(14., y, w - 28., grid + 147. + hint));
        b.rt(
            R(155., y + 10., w - 184., 35.),
            "إتاحة الأسبوع",
            16.,
            b.ink,
            true,
        );
        let blocked = if b.dark {
            (0xffb7ba, mix(b.surface, 0xc52842, 28))
        } else {
            (0xad1f3b, 0xffe9ed)
        };
        let r = R(25., y + 12., 122., 32.);
        b.fill(r, 9., blocked.1);
        b.mid(
            r,
            &ar(format!("{count} فترة ممنوعة")),
            11.5,
            blocked.0,
            true,
        );
        y += 52.;
        if inherited {
            b.rt(R(28.,y,w-56.,40.),"الخانات ذات القفل ممنوعة بقاعدة أوسع. افتح جميع\nالصفوف أو جميع المواد لتعديل تلك القاعدة.",11.5,b.muted,false);
            y += hint;
        }
        b.rt(
            R(28., y, w - 56., 44.),
            "اضغط الخانات لتحديدها، أو اضغط اسم اليوم أو رقم\nالحصة لتحديد صف أو عمود كامل.",
            12.,
            b.muted,
            false,
        );
        y += 47.;
        let cw = ((w - 98.) / a.days.len() as f32).max(42.);
        let wide = 98. + cw * a.days.len() as f32;
        for i in 0..=a.periods {
            for (j, &d) in a.days.iter().enumerate() {
                let x = w - 75. - (j + 1) as f32 * cw + self.x;
                let r = R(x, y, cw, 47.).pad(2.5);
                if i == 0 {
                    b.mid(r, DAYS[d], 11.5, b.ink, true);
                    b.hit(r, format!("select-day:{d}"));
                } else {
                    let slot = d * 16 + i - 1;
                    let (off, lock) = self.app.availability(slot);
                    let selected = self.form.contains_key(&format!("chosen{slot}"));
                    let (fg, bg) = if selected {
                        (WHITE, b.main)
                    } else if off {
                        blocked
                    } else {
                        b.tone(1)
                    };
                    b.fill(r, 11., bg);
                    b.icon(
                        r,
                        if lock {
                            0xe535
                        } else if selected {
                            0xe070
                        } else if off {
                            0xe1b1
                        } else {
                            0xe070
                        },
                        17.,
                        fg,
                    );
                    if !lock {
                        b.hit(r, format!("select-slot:{slot}"));
                    }
                }
            }
            b.fill(R(0., y, 15., 47.), 0., b.bg);
            let side = R(w - 75., y, 59., 47.);
            b.fill(side, 0., b.surface);
            b.hit(R(w - 75., y, 75., 47.), "");
            b.mid(
                side,
                if i == 0 { "الحصة" } else { NUM[i - 1] },
                11.5,
                b.ink,
                true,
            );
            if i > 0 {
                b.hit(side, format!("select-period:{}", i - 1));
            }
            y += 47.;
        }
        let legend = (w - 48.) / 3.;
        for (i, (label, fg)) in [
            ("متاح", b.tone(1).0),
            ("ممنوع", blocked.0),
            ("محدد", b.accent),
        ]
        .into_iter()
        .enumerate()
        {
            b.mid(
                R(w - 24. - (i + 1) as f32 * legend, y, legend, 41.),
                label,
                12.,
                fg,
                true,
            );
        }
        y += 63.;
        b.row(
            R(14., y, w - 28., 78.),
            GLYPHS[3],
            2,
            "تعديل اختصاصات المعلم",
            &t.name,
            format!("open:teacher:{}", self.app.t),
        );
        y += 91.;
        if a.teachers
            .iter()
            .any(|t| !t.off.is_empty() || !t.scoped.is_empty())
        {
            button(
                b,
                &mut y,
                "إزالة جميع قيود الإتاحة",
                "open:confirm:clearavailability",
                false,
            );
        }
        note(b,&mut y,"اختيار جميع الصفوف وجميع المواد يجعل المنع عامًا للمعلّم. المنع العام يظل ساريًا عند تخصيص صف أو مادة.");
        if self.form.keys().any(|k| k.starts_with("chosen")) {
            y += 98.;
        }
        (y, wide)
    }
    // Keep the day/section labels above the same columns while the list scrolls.
    pub(crate) fn fixed_matrix_header(&self, b: &mut Board, top: f32) {
        let Some(y) = b.anchors.matrix else { return };
        if y >= top || b.h < 245. {
            return;
        }
        let a = self.app.a();
        let goals = self.app.page == "matrix";
        let rows = if goals {
            a.subjects.len()
        } else {
            a.classes.len()
        };
        let row_h = setup_row_height(goals);
        if y + 50. + rows as f32 * row_h <= top + 50. {
            return;
        }
        let panel = R(0., top, b.w, 50.);
        b.fill(panel, 0., b.bg);
        b.hit(panel, "");
        self.matrix_header(b, top, &reports::ordered(a));
    }
    fn matrix_header(&self, b: &mut Board, y: f32, ids: &[usize]) -> (f32, f32, usize, f32, f32) {
        let a = self.app.a();
        let goals = self.app.page == "matrix";
        let cols = if goals { ids.len() } else { a.days.len() };
        let w = b.w;
        let first = if goals {
            (w * 0.27).clamp(92., 137.)
        } else {
            (w * 0.266).clamp(86., 128.)
        };
        let edge = w - 15. - first;
        let space = edge - 15.;
        let min = if goals { 42. } else { 112. };
        let count = ((space / min).floor() as usize).clamp(1, cols);
        let cw = space / count as f32;
        let x0 = self.x.min((cols - count) as f32 * cw);

        let ink = if b.dark { 0x25272c } else { b.main };
        b.fill(R(15., y + 1., w - 30., 49.), 16., ink);
        b.fill(R(15., y + 21., w - 30., 29.), 0., ink);
        for col in 0..cols {
            let x = edge - (col + 1) as f32 * cw + x0;
            if x >= edge || x + cw <= 15. {
                continue;
            }
            let label = if goals {
                matrix_name(a, ids[col], true)
            } else {
                DAYS[a.days[col]].to_owned()
            };
            b.mid(
                R(x + 2., y + 4., cw - 4., 42.),
                &label,
                if goals { 12. } else { 14. },
                WHITE,
                true,
            );
        }
        b.fill(R(edge, y + 1., first - 16., 49.), 0., ink);
        b.mid(
            R(edge, y + 4., first, 42.),
            if goals { "المادة" } else { "الصف" },
            14.,
            PEACH,
            true,
        );
        b.fill(R(0., y, 15., 50.), 0., b.bg);
        (first, edge, count, cw, x0)
    }

    fn matrix_page(&self, b: &mut Board, mut y: f32) -> (f32, f32) {
        let a = self.app.a();
        let goals = self.app.page == "matrix";
        let ids = reports::ordered(a);
        let (rows, cols) = if goals {
            (a.subjects.len(), ids.len())
        } else {
            (ids.len(), a.days.len())
        };
        let w = b.w;
        if rows == 0 || cols == 0 {
            let need_class = ids.is_empty();
            note(
                b,
                &mut y,
                if need_class {
                    "أضف شعبة لعرض الجدول."
                } else if goals {
                    "أضف المواد لتحديد عدد الحصص."
                } else {
                    "حدّد أيام الدوام أولًا."
                },
            );
            button(
                b,
                &mut y,
                if need_class {
                    "الصفوف والشعب"
                } else if goals {
                    "المواد الدراسية"
                } else {
                    "المدرسة وأوقات الدوام"
                },
                if need_class {
                    "nav:classes"
                } else if goals {
                    "nav:subjects"
                } else {
                    "nav:school"
                },
                true,
            );
            return (y, w);
        }
        let tot = if goals {
            ids.iter()
                .map(|c| {
                    (0..rows)
                        .map(|s| n(&self.form, &format!("g{c}_{s}")))
                        .sum::<usize>()
                })
                .sum::<usize>()
        } else {
            ids.iter()
                .map(|c| {
                    a.days
                        .iter()
                        .map(|d| n(&self.form, &format!("l{c}_{d}")))
                        .sum::<usize>()
                })
                .sum()
        };
        let info = if goals {
            "النصاب لكل صف ومادة"
        } else {
            "أيام الدوام"
        };
        b.rt(R(116., y, w - 133., 35.), info, 15., b.ink, true);
        let total = R(15., y, 95., 34.);
        b.fill(total, 12., mix(b.surface, b.accent, 10));
        b.mid(total, &ar(format!("{tot} حصة")), 12., b.accent, true);
        y += 46.;
        let row_h = setup_row_height(goals);
        let height = rows as f32 * row_h + 54.;
        b.anchors.matrix = Some(y);
        b.card(R(14., y, w - 28., height));
        let (first, edge, count, cw, x0) = self.matrix_header(b, y, &ids);
        for i in 0..rows {
            let top = y + 50. + row_h * i as f32;
            if !b.visible(R(0., top, w, row_h)) {
                continue;
            }
            let line = if i % 2 == 0 {
                b.surface
            } else {
                mix(b.surface, b.bg, 67)
            };
            b.fill(R(15., top, w - 30., row_h), 0., line);
            for j in 0..cols {
                let x = edge - (j + 1) as f32 * cw + x0;
                if x >= edge || x + cw <= 15. {
                    continue;
                }
                let r = R(x, top, cw, row_h);
                if goals {
                    let key = format!("g{}_{i}", ids[j]);
                    let amount = n(&self.form, &key);
                    let cell = r.pad(3.);
                    b.fill(
                        cell,
                        10.,
                        if amount == 0 {
                            b.edge
                        } else {
                            mix(b.surface, b.accent, 13)
                        },
                    );
                    b.fill(
                        cell.pad(1.),
                        9.,
                        if amount == 0 {
                            line
                        } else {
                            mix(b.surface, b.accent, 5)
                        },
                    );
                    b.mid(
                        cell,
                        &ar(amount),
                        15.,
                        if amount == 0 { b.muted } else { b.ink },
                        true,
                    );
                    b.hit(r, format!("edit:{key}"));
                } else {
                    let key = format!("l{}_{}", ids[i], a.days[j]);
                    let amount = n(&self.form, &key);
                    let tray = R(x + 4., top + 9., cw - 8., 46.);
                    b.fill(
                        tray,
                        14.,
                        if amount > 6 {
                            mix(b.surface, PEACH, 45)
                        } else {
                            b.edge
                        },
                    );
                    b.fill(
                        tray.pad(1.),
                        13.,
                        if amount > 6 {
                            mix(b.surface, PEACH, 18)
                        } else {
                            b.surface
                        },
                    );
                    let size = (cw * 0.35).min(44.);
                    b.mid(tray, &ar(amount), 16., b.ink, true);
                    for (xx, label, add, on) in [
                        (x + 4., "−", 0, amount > 0),
                        (x + cw - 4. - size, "+", 1, amount < MAX_DAILY),
                    ] {
                        let hit = R(xx, top + 6., size, 52.);
                        let chip = R(xx + 3., top + 14., size - 6., 36.);
                        let color = if add == 1 { b.accent } else { b.muted };
                        b.fill(chip, 10., mix(b.surface, color, if on { 11 } else { 3 }));
                        b.mid(chip, label, 20., if on { color } else { b.edge }, true);
                        if on {
                            b.hit(hit, format!("counter:{key}:{add}:{MAX_DAILY}"))
                        }
                    }
                }
            }
            let r = R(edge, top, first, row_h);
            b.fill(r, 0., line);
            b.hit(r, "");
            if goals {
                let (fg, _) = self.card_colors(
                    b,
                    Lesson {
                        c: 0,
                        t: 0,
                        s: i,
                        k: 0,
                        lock: false,
                    },
                    false,
                );
                b.fill(R(w - 23., top + 15., 3., row_h - 30.), 2., fg);
                b.rt(
                    R(edge + 3., top + 1., first - 15., row_h - 2.),
                    &a.subjects[i].name,
                    12.,
                    b.ink,
                    true,
                );
            } else {
                let c = ids[i];
                let sum: usize = a
                    .days
                    .iter()
                    .map(|d| n(&self.form, &format!("l{c}_{d}")))
                    .sum();
                b.mid(
                    R(edge + 2., top + 8., first - 4., 25.),
                    &matrix_name(a, c, false),
                    13.,
                    b.ink,
                    true,
                );
                b.mid(
                    R(edge, top + 33., first, 22.),
                    &ar(format!("{sum} حصة")),
                    11.5,
                    b.muted,
                    false,
                );
            }
            b.fill(R(16., top, w - 32., 0.7), 0., b.edge);
        }
        // Keep panned controls inside the card, including their touch areas.
        for (r, cmd) in &mut b.hits {
            if cmd.starts_with("edit:g") || cmd.starts_with("counter:l") {
                let right = (r.0 + r.2).min(edge);
                r.0 = r.0.max(15.);
                r.2 = (right - r.0).max(0.);
            }
        }
        for x in [0., w - 15.] {
            b.fill(R(x, y, 15., height), 0., b.bg)
        }
        b.fill(R(edge, y + 50., 1., height - 53.), 0., b.edge);
        y += height + 10.;
        if count < cols {
            let lo = (x0 / cw).round() as usize;
            for (x, icon, next, active) in [
                (w - 61., 0xe073, lo.saturating_sub(count), lo > 0),
                (
                    15.,
                    0xe072,
                    (lo + count).min(cols - count),
                    lo + count < cols,
                ),
            ] {
                let hit = R(x, y, 46., 44.);
                b.fill(hit.pad(1.), 13., b.surface);
                b.icon(hit, icon, 16., if active { b.accent } else { b.edge });
                if active {
                    b.hit(hit, format!("matrix-x:{}", next as f32 * cw))
                }
            }
            b.mid(
                R(63., y, w - 126., 44.),
                &ar(format!("{} – {} من {cols}", lo + 1, lo + count)),
                13.,
                b.ink,
                true,
            );
            y += 52.;
        }
        button(
            b,
            &mut y,
            if goals {
                "حفظ المتطلبات"
            } else {
                "حفظ الحصص اليومية"
            },
            &self.app.page,
            true,
        );
        if !goals {
            button(
                b,
                &mut y,
                "استعادة الحصص اليومية",
                "open:confirm:reset-limits",
                false,
            )
        }
        (y, w + (cols - count) as f32 * cw)
    }
    fn operations(&self, b: &mut Board, y: &mut f32) {
        let a = self.app.a();
        let f = &self.form;
        match self.app.page.as_str() {
            "distribute" => {
                let wide = b.w - 28.;
                let left = 28.;
                let inner = b.w - 56.;
                b.card(R(14., *y, wide, 480.));
                *y += 12.;
                b.icon(R(b.w - 53., *y, 26., 32.), GLYPHS[16], 20., b.accent);
                b.rt(
                    R(left, *y, inner - 32., 32.),
                    "طريقة التوزيع",
                    16.,
                    b.ink,
                    true,
                );
                *y += 42.;
                segments(
                    b,
                    R(left, *y, inner, 50.),
                    &["توزيع جديد", "تحسين الحالي", "إصلاح الجدول"],
                    self.app.method,
                    "method",
                );
                *y += 60.;
                let description=match self.app.method{
                    0=>"يبدأ من الحصص المثبّتة فقط، ويحفظ الجدول\nالسابق في الأرشيف عند اعتماد النتيجة.",
                    1=>"يبدأ من الجدول الحالي ويحسّن التوقيت\nوفق الأولوية التي تختارها.",
                    _=>"يبحث عن مكان للحصص الناقصة مع تفضيل\nأقل عدد من التغييرات في الجدول الحالي.",
                };
                b.alpha(R(left, *y, inner, 58.), 12., b.main, 22);
                b.rt(
                    R(left + 10., *y + 6., inner - 20., 46.),
                    description,
                    12.,
                    b.ink,
                    false,
                );
                *y += 66.;
                b.rt(R(left, *y, inner, 27.), "أولوية البحث", 13., b.muted, true);
                *y += 31.;
                self.search_field(b, R(left, *y, inner, 51.), "mode", "");
                *y += 64.;
                b.rt(
                    R(left, *y, inner, 26.),
                    if n(f, "mode") == 3 {
                        "وقت البحث لكل أولوية"
                    } else {
                        "وقت البحث"
                    },
                    13.,
                    b.muted,
                    true,
                );
                *y += 30.;
                segments(
                    b,
                    R(left, *y, inner, 47.),
                    &["٣٠ ثانية", "٣ دقائق", "١٠ دقائق"],
                    n(f, "budget"),
                    "set:budget",
                );
                *y += 61.;
                b.btn(R(left, *y, inner, 46.), "تجربة التوزيع", "checkdist", true);
                *y += 55.;
                b.rt(R(left,*y,inner,46.),"يعمل التوزيع دون إنترنت ويستمر في الخلفية.\nراجع النتيجة قبل اعتمادها. يُؤرشف الجدول السابق.",11.5,b.muted,false);
                *y += 79.;
                label(b, y, "توزيع الأسبوع كاملًا");
                stats(
                    b,
                    *y,
                    &[
                        (a.want(), "حصة مطلوبة"),
                        (a.lessons.len(), "في الجدول الحالي"),
                        (a.lessons.iter().filter(|l| l.lock).count(), "حصة مثبّتة"),
                    ],
                );
                *y += 97.;
                button(b, y, "إصلاح الجدول ثم تحسينه", "repairweek", true);
                button(b, y, "بحث معمّق على الهاتف", "open:deep", false);
                button(b, y, "توليد ومقارنة ٣ جداول بديلة", "comparesearch", false);
                b.row(
                    R(14., *y, wide, 76.),
                    GLYPHS[9],
                    3,
                    "فحص جاهزية المدرسة",
                    "مراجعة المعلّمين والمتطلبات والسعة المتاحة",
                    "ready",
                );
                *y += 84.;
                b.row(
                    R(14., *y, wide, 76.),
                    GLYPHS[11],
                    1,
                    "شرح القيود",
                    "السعة لكل شعبة وأسباب تعذّر التوزيع",
                    "open:why",
                );
                *y += 90.;
                button(b, y, "إفراغ الحصص غير المثبّتة", "open:confirm:clear", false)
            }
            "absence" => {
                if a.teachers.is_empty() {
                    link(b, y, 3, a);
                    return;
                }
                self.selector(b, *y, "abs");
                *y += 63.;
                button(b, y, DAYS[self.app.day], "open:pick:day", false);
                let some = field(f, "absence") == "some";
                group(
                    b,
                    y,
                    &[
                        ("اليوم كاملًا", "set:absence:all".into()),
                        ("حصص محددة", "set:absence:some".into()),
                    ],
                    some as usize,
                    2,
                );
                for l in a
                    .lessons
                    .iter()
                    .filter(|l| l.t == self.app.absent && l.k / 16 == self.app.day)
                {
                    let id = format!("a{}", l.k % 16);
                    let t = format!(
                        "{} · {} · {}",
                        NUM[l.k % 16],
                        a.classes[l.c].name,
                        a.subjects[l.s].name
                    );
                    if some {
                        button(b, y, &t, format!("flip:{id}"), f.contains_key(&id))
                    } else {
                        note(b, y, &t)
                    }
                }
                button(b, y, "اقتراح البدلاء", "plan", true)
            }
            _ => {
                choices(
                    b,
                    y,
                    &[
                        "منع مادة من فترة",
                        "تفريغ يوم لمعلم",
                        "تحسين الفصل بين حصتي المادة",
                        "أقل تغييرات على الجدول",
                    ],
                    "kind",
                    n(f, "kind"),
                    2,
                );
                if n(f, "kind") == 0 {
                    for (i, s) in a.subjects.iter().enumerate() {
                        button(b, y, &s.name, format!("set:s:{i}"), n(f, "s") == i)
                    }
                    choices(b, y, &NUM[..a.periods], "p", n(f, "p"), 3)
                } else if n(f, "kind") == 1 {
                    for (i, t) in a.teachers.iter().enumerate() {
                        button(b, y, &t.name, format!("set:t:{i}"), n(f, "t") == i)
                    }
                    for &d in &a.days {
                        button(b, y, DAYS[d], format!("set:d:{d}"), n(f, "d") == d)
                    }
                }
                button(b, y, "تجربة على نسخة مؤقتة", "scenario", true);
                link(b, y, 10, a);
                link(b, y, 16, a)
            }
        }
    }
}
