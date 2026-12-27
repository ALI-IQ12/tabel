use crate::{pages::*, render::*, *};
// Primary ink, accent, page and surface for each built-in light theme.
pub const PALETTE: [(&str, u32, u32, u32, u32); 25] = [
    ("نيلي", MAIN, MAIN, PAPER, WHITE),
    ("زمردي", 0x07594b, 0xa7efc6, 0xe9f5ef, WHITE),
    ("أزرق ملكي", 0x193c83, 0xb7d7ff, 0xeef3fd, WHITE),
    ("بنفسجي", 0x4e367f, 0xe1ccff, 0xf5f0fc, WHITE),
    ("رملي", 0x594333, 0xf4d9a8, 0xf5eee3, 0xfffdf8),
    ("وردي", 0x743c56, 0xf8cddd, 0xfcf0f4, WHITE),
    ("فحمي", 0x242424, 0xffce70, 0xefefef, WHITE),
    ("فيروزي", 0x145f70, 0xadf0ec, 0xe9f7f7, WHITE),
    ("فيروزي ناعم", 0x058f93, 0x58c7bf, PAPER, WHITE),
    ("بنفسجي مخملي", 0x8754be, 0xbd97e7, PAPER, WHITE),
    ("أزرق سماوي", 0x277bc9, 0x81c1f1, PAPER, WHITE),
    ("مرجاني دافئ", 0xd66d79, 0xf5a88c, PAPER, WHITE),
    ("زمردي طبيعي", 0x138d72, 0x60ceb0, PAPER, WHITE),
    ("أزرق المحيط", 0x2868a3, 0x54b7cf, PAPER, WHITE),
    ("لافندر راقٍ", 0x7565b5, 0xc3b2ed, PAPER, WHITE),
    ("وردي غباري", 0xb65d82, 0xeca7c4, PAPER, WHITE),
    ("نحاسي أنيق", 0xaa704b, 0xeab58d, PAPER, WHITE),
    ("نعناعي هادئ", 0x208f83, 0x95dac7, PAPER, WHITE),
    ("جمشت", 0x7152a5, 0xb1a0dc, PAPER, WHITE),
    ("أزرق أردوازي", 0x45658e, 0x8da9ce, PAPER, WHITE),
    ("زيتوني عصري", 0x78833e, 0xb9c77b, PAPER, WHITE),
    ("سماوي مضيء", 0x248ebd, 0x8ed5ea, PAPER, WHITE),
    ("توتي فخم", 0x923f74, 0xd98ab6, PAPER, WHITE),
    ("مشمشي لطيف", 0xbc735a, 0xf6b69c, PAPER, WHITE),
    ("أخضر الغابة", 0x306f5d, 0x7bb9a1, PAPER, WHITE),
];
pub const SUBJECTS: [(&str, u32); 8] = [
    ("افتراضي", WHITE),
    ("بنفسجي", 0xe4d9fa),
    ("خوخي", 0xf9dfcb),
    ("أخضر", 0xd7edce),
    ("أزرق", 0xdce6fa),
    ("ذهبي", 0xf7ebc5),
    ("وردي", 0xf5dce7),
    ("فيروزي", 0xd2ebeb),
];
pub fn pick(b: &mut Board, y: &mut f32, colors: &[(&str, u32)], active: usize, cmd: &str) {
    let cw = (b.w - 32.) / 4.;
    for (i, &(t, c)) in colors.iter().enumerate() {
        let x = 16. + (i % 4) as f32 * cw;
        let r = R(x, *y, cw, 63.).pad(3.);
        b.fill(r, 13., if i == active { b.accent } else { b.edge });
        b.fill(r.pad(1.8), 11., b.surface);
        let r1 = R(x + cw / 2. - 18., *y + 9., 36., 24.);
        b.fill(r1, 8., c);
        if i == active {
            b.icon(r1, 0xe070, 17., if c > 0x909090 { INK } else { WHITE })
        }
        b.mid(R(x + 4., *y + 34., cw - 8., 21.), t, 11., b.ink, false);
        b.hit(r, format!("{cmd}:{i}"));
        if i % 4 == 3 {
            *y += 63.;
        }
    }
    *y += 9.;
}
pub const FONTS: [(&str, usize); 3] = [("الإسكندرية", 0), ("خط جدولي", 1), ("خط كلاسيكي", 5)];

fn heading(b: &mut Board, y: f32, icon: u32, t: &str) {
    b.icon(R(b.w - 54., y, 30., 50.), icon, 19., b.accent);
    b.text(R(30., y, b.w - 86., 50.), t, 17., b.ink, 2, 1);
}
fn divider(b: &mut Board, y: f32) {
    b.fill(R(28., y, b.w - 56., 1.), 0., b.edge);
}
fn switch(b: &mut Board, y: f32, t: &str, cmd: &str, on: bool) {
    divider(b, y);
    b.rt(R(105., y, b.w - 134., 56.), t, 14.5, b.ink, false);
    let track = R(32., y + 12., 52., 32.);
    b.fill(track, 16., if on { b.main } else { b.muted });
    if !on {
        b.fill(track.pad(2.), 15., if b.dark { b.bg } else { 0xefedfc })
    }
    b.fill(
        if on {
            R(36., y + 16., 24., 24.)
        } else {
            R(60., y + 20., 16., 16.)
        },
        12.,
        if on { WHITE } else { b.muted },
    );
    b.hit(R(24., y, b.w - 48., 56.), cmd)
}
pub fn settings(b: &mut Board, y: &mut f32, app: &App) {
    let a = &app.db.school;
    let w = b.w;
    *y -= 15.;
    let mut top = *y;
    b.card(R(16., top, w - 32., 244.));
    heading(b, top, 0xe1dc, "الألوان والمظهر");
    let r = R(30., top + 53., w - 60., 52.);
    b.fill(r, 15., b.edge);
    b.fill(r.pad(1.), 14., if b.dark { b.bg } else { 0xf9fafc });
    let cw = (r.2 - 8.) / 3.;
    let mode = if app.db.auto { 2 } else { app.db.dark as usize };
    for (i, label) in ["نهاري", "ليلي أموليد", "حسب الجهاز"].iter().enumerate()
    {
        let r = R(34. + (2 - i) as f32 * cw, top + 57., cw, 44.);
        if i == mode {
            b.fill(r, 12., b.edge);
            b.fill(r.pad(1.), 11., b.surface)
        }
        b.text(
            r.pad(4.),
            label,
            13.,
            if i == mode { b.accent } else { b.muted },
            2,
            0,
        );
        b.hit(r, format!("theme:{i}"))
    }
    let chip = ((w - 84.) / 6.).min(44.);
    for (i, id) in [0, 13, 12, 15, 19, 16].into_iter().enumerate() {
        let x = w - 30. - chip - i as f32 * (w - 60. - chip) / 5.;
        let r = R(x, top + 144. - chip / 2., chip, chip);
        b.fill(r, 16., PALETTE[id].1);
        if id == app.db.hue {
            b.icon(r, 0xe070, 18., WHITE)
        }
        b.hit(r.pad(-2.), format!("color:{id}"))
    }
    divider(b, top + 171.);
    b.fill(
        R(w - 68., top + 189., 38., 38.),
        11.,
        if b.dark { 0x422847 } else { 0xf5eaf7 },
    );
    b.icon(
        R(w - 68., top + 189., 38., 38.),
        0xe1dc,
        19.,
        if b.dark { 0xefb6d2 } else { 0x9539af },
    );
    b.rt(
        R(66., top + 184., w - 145., 27.),
        "استوديو المظهر",
        14.,
        b.ink,
        false,
    );
    b.rt(
        R(66., top + 210., w - 145., 20.),
        "ألوان الواجهة والمواد والمسافات والحواف",
        10.7,
        b.ink,
        false,
    );
    b.icon(R(25., top + 171., 34., 72.), 0xe071, 19., b.muted);
    b.hit(R(25., top + 172., w - 50., 70.), "open:look");
    top += 262.;
    b.card(R(16., top, w - 32., 545.));
    heading(b, top, 0xe197, "الخط والحركة");
    b.rt(
        R(30., top + 54., w - 60., 31.),
        "نوع الخط",
        14.,
        b.ink,
        false,
    );
    let rect = R(30., top + 87., w - 60., 50.);
    b.fill(rect, 14., b.edge);
    b.fill(rect.pad(1.), 13., b.bg);
    let label_text = FONTS
        .iter()
        .find(|(_, id)| *id == app.db.font)
        .map_or("خط جدولي", |f| f.0);
    b.rt(
        R(80., top + 87., w - 128., 50.),
        label_text,
        16.,
        b.ink,
        true,
    );
    b.icon(R(34., top + 87., 33., 50.), 0xe071, 15., b.muted);
    b.hit(rect, "open:pick:font");
    divider(b, top + 151.);
    b.rt(
        R(165., top + 158., w - 195., 48.),
        &reports::ar(format!("حجم الخط · {}٪", app.db.scale)),
        14.,
        b.ink,
        false,
    );
    let reset = R(30., top + 158., 134., 48.);
    b.mid(
        R(38., top + 158., 100., 48.),
        "الحجم الافتراضي",
        12.,
        b.accent,
        false,
    );
    b.icon(R(138., top + 158., 25., 48.), 0xe14b, 14., b.accent);
    b.hit(reset, "reset-size");
    let r = R(54., top + 229., w - 108., 5.);
    let unit = r.2 / 11.;
    b.fill(r, 3., if b.dark { b.edge } else { 0xefedfc });
    let active = (app.db.scale.saturating_sub(85) as f32 / 5.).min(11.);
    let px = r.0 + r.2 - active * unit;
    b.fill(R(px, r.1 - 1., active * unit, 6.), 3., b.main);
    b.fill(R(px - 8., r.1 - 6., 16., 16.), 8., b.ink);
    b.fill(R(px - 7., r.1 - 5., 14., 14.), 7., b.main);
    for i in 0..=11 {
        b.hit(
            R(w - 54. - unit * (i as f32 + 0.5), top + 209., unit, 48.),
            format!("value:scale:{}", 85 + 5 * i),
        );
    }
    b.rt(
        R(26., top + 257., w - 52., 33.),
        "سماكة الخط",
        15.,
        b.ink,
        true,
    );
    let dx = (w - 48.) / 5.;
    for (i, label) in ["خفيف", "عادي", "متوسط", "عريض", "ثقيل"].iter().enumerate()
    {
        let r = R(w - 24. - (i + 1) as f32 * dx + 2., top + 298., dx - 4., 46.);
        let active = i == app.db.font_weight;
        b.fill(r, 12., if active { b.accent } else { b.bg });
        b.weight = i;
        b.mid(
            R(r.0 + 4., r.1, r.2 - 8., r.3),
            label,
            13.,
            if active { 0xffffff } else { b.ink },
            false,
        );
        b.hit(r, &format!("value:weight:{i}"));
    }
    b.weight = app.db.font_weight;
    top += 105.;
    switch(b, top + 265., "كثافة مدمجة للجدول", "compact", app.compact);
    switch(b, top + 322., "حركات الانتقال", "motion", !app.db.still);
    switch(
        b,
        top + 379.,
        "عرض إحصاءات المدرسة",
        "stats",
        !app.db.no_stats,
    );
    *y = top + 460.;
    label(b, y, "التطبيق والمساعدة");
    for i in [13, 15, 12] {
        link(b, y, i, a)
    }
    button(b, y, "دليل الاستخدام", "open:guide", false);
    button(b, y, "بدء مدرسة جديدة", "open:confirm:fresh", false);
    button(
        b,
        y,
        "تحميل المدرسة النموذجية",
        "open:confirm:sample",
        false,
    );
}

pub const SWATCHES: [u32; 42] = [
    0x000000, 0x121321, 0x1b2142, 0x303039, 0x68718c, 0xb5b6c5, 0xffffff, 0x30256a, 0x3629a0,
    0x5146d9, 0x786ae4, 0xbcb9ff, 0xefedff, 0xf5f6fb, 0x123356, 0x2453ac, 0x3676dd, 0x359ed5,
    0x96dcff, 0xdceefa, 0xf2faff, 0x0b4039, 0x096956, 0x108876, 0x21b497, 0x9ae7cf, 0xd6f5e7,
    0xf3fff8, 0x662b0e, 0xa14817, 0xd36629, 0xe59939, 0xf9c673, 0xffe3b6, 0xfff5e7, 0x5e1939,
    0x9f2853, 0xc93965, 0xe76992, 0xf2aac8, 0xffe1ed, 0xfff6fa,
];
