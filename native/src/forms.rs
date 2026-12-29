use crate::{pages::*, render::*, reports::ar, *};
fn missing_cards(b: &mut Board, y: &mut f32, a: &School) {
    for (c, s, n) in deficits(a) {
        let names = a
            .qualifies(c, s)
            .into_iter()
            .map(|t| a.teachers[t].name.as_str())
            .collect::<Vec<_>>();
        label(
            b,
            y,
            &ar(format!(
                "{} · {} · المتبقي {n}",
                a.classes[c].name, a.subjects[s].name
            )),
        );
        let who = match names.len() {
            0 => String::new(),
            1 => format!("المعلّم {}. ", names[0]),
            _ => format!("المعلّمون المؤهّلون {}. ", names.join("، ")),
        };
        note(b, y, &ar(format!("{who}{}", reasons(a, c, s))));
    }
}
fn input(b: &mut Board, y: &mut f32, f: &Form, k: &str, t: &str) {
    let w = b.w;
    let r = R(18., *y, w - 36., 62.);
    b.fill(r, 12., b.edge);
    b.fill(
        r.pad(1.),
        11.,
        if b.dark {
            b.surface
        } else {
            mix(b.surface, b.bg, 55)
        },
    );
    b.rt(R(35., *y + 5., w - 70., 20.), t, 11., b.muted, false);
    b.rt(
        R(60., *y + 24., w - 95., 31.),
        field(f, k),
        15.,
        b.ink,
        true,
    );
    b.icon(R(25., *y + 10., 32., 41.), 0xe4f4, 17., b.accent);
    b.hit(r, format!("edit:{k}"));
    *y += 71.;
}
// Keep the original index with each search result, including when a
// filtered teacher list is displayed alphabetically.
fn search_results(b: &mut Board, y: &mut f32, a: &School, query: &str) {
    let matches = |name: &str, description: &str| {
        query.is_empty() || review::normalize(&format!("{name} {description}")).contains(query)
    };
    let mut sections = vec![];
    for (i, &(route, name, _)) in NAV.iter().enumerate() {
        let description = match route {
            "teachers" => "المؤهلات والأنصبة",
            "availability" => "ساعات الدوام ومنع الحصص",
            "issues" => "مراجعة القيود",
            "classes" => "إدارة الصفوف",
            "matrix" => "أعداد المواد لكل صف",
            "reports" => "معاينة وحفظ وطباعة",
            "backup" => "حفظ واستعادة البيانات",
            "archive" => "إصدارات الجدول",
            "distribute" => "توزيع الحصص محليًا دون إنترنت",
            "absence" => "إعداد خطة بدلاء لطوارئ اليوم",
            "settings" => "إعدادات التطبيق والخط والوضع الليلي",
            "whatif" => "مختبر السيناريوهات",
            _ => "",
        };
        let detail = if description.is_empty() {
            native::item_title(a, i)
        } else {
            description.into()
        };
        if matches(name, &detail) || (!query.is_empty() && matches(name, &native::item_title(a, i)))
        {
            sections.push((i, detail))
        }
    }
    let start = *y;
    if !sections.is_empty() {
        label(b, y, &ar(format!("الأقسام والأدوات  ·  {}", sections.len())));
        for (i, detail) in sections {
            b.row(
                R(14., *y, b.w - 28., 73.),
                native::GLYPHS[i],
                i % 6,
                NAV[i].1,
                &detail,
                format!("nav:{}", NAV[i].0),
            );
            *y += 82.;
        }
    }
    for (kind, heading, description, destination) in [
        (3, "المعلمون", "جدول المعلم", "teacherweek"),
        (4, "الصفوف", "جدول الصف", "week"),
        (5, "المواد", "قيود المادة", "subjects"),
    ] {
        let names: Vec<_> = match kind {
            3 => a.teachers.iter().map(|r| r.name.as_str()).collect(),
            4 => a.classes.iter().map(|r| r.name.as_str()).collect(),
            _ => a.subjects.iter().map(|r| r.name.as_str()).collect(),
        };
        let mut rows = names
            .into_iter()
            .enumerate()
            .filter(|(_, name)| matches(name, description))
            .collect::<Vec<_>>();
        if rows.is_empty() {
            continue;
        }
        if kind == 3 {
            rows.sort_by_key(|row| row.1);
        }
        label(b, y, &ar(format!("{heading}  ·  {}", rows.len())));
        for (i, name) in rows {
            b.row(
                R(14., *y, b.w - 28., 73.),
                native::GLYPHS[kind],
                kind,
                name,
                description,
                format!("find:{destination}:{i}"),
            );
            *y += 82.;
        }
    }
    if *y == start {
        b.mid(
            R(18., *y + 42., b.w - 36., 34.),
            "لا توجد نتائج. جرّب اسماً آخر.",
            14.,
            b.muted,
            false,
        );
        *y += 100.;
    }
}
fn flag(b: &mut Board, y: &mut f32, f: &Form, k: &str, t: &str) {
    button(b, y, t, format!("flip:{k}"), f.contains_key(k))
}
fn parts(s: &str) -> (&str, &str, usize) {
    let (k, id) = s.split_once(':').unwrap_or((s, ""));
    (
        k,
        id,
        if id == "new" {
            usize::MAX
        } else {
            num(id.split(':').next().unwrap_or(""))
        },
    )
}
fn put(f: &mut Form, k: impl ToString, v: impl ToString) {
    f.insert(k.to_string(), v.to_string());
}
impl Native {
    pub(crate) fn prepare(&mut self) {
        let app = &self.app;
        let a = app.a();
        let f = &mut self.form;
        f.clear();
        let (k, _, i) = parts(if app.modal.is_empty() {
            &app.page
        } else {
            &app.modal
        });
        put(f, "budget", app.budget);
        put(f, "mode", app.priority);
        put(f, "depth", [12, 54, 90][app.budget]);
        put(f, "d", app.day);
        if k == "calendar" {
            put(f, "home_date", self.home_date.stamp())
        }
        match k {
            "school" => {
                for (k, t) in [
                    ("name", &a.name),
                    ("year", &a.year),
                    ("director", &a.director),
                    ("city", &a.city),
                ] {
                    put(f, k, t)
                }
                for (k, x) in [
                    ("length", a.length),
                    ("periods", a.periods),
                    ("pause", a.pause),
                    ("after", a.after),
                ] {
                    put(f, k, x)
                }
                put(f, "start", stamp(a.start));
                for &d in &a.days {
                    put(f, format!("d{d}"), 1)
                }
            }
            "times" => {
                for p in 0..a.periods {
                    let (x, z) = a.time(p);
                    put(f, format!("begin{p}"), stamp(x));
                    put(f, format!("end{p}"), stamp(z))
                }
            }
            "edit-template" => {
                if let Some(title) = app.db.empty_template(i) {
                    put(f, "name", title);
                }
            }
            "gradeform" | "newsection" => {
                let groups = a.grade_groups();
                let group = groups.iter().find(|(_, members)| members.contains(&i));
                if let Some((name, sections)) = group {
                    put(f, "name", name);
                    let stage = a.classes[i].stage.trim();
                    put(
                        f,
                        "stage",
                        if stage.is_empty() {
                            app.db.stage().label()
                        } else {
                            stage
                        },
                    );
                    if k == "gradeform" {
                        for (index, &c) in sections.iter().enumerate() {
                            let division = reports::grade(&a.classes[c].name).1;
                            put(
                                f,
                                format!("division{index}"),
                                if division.is_empty() { "أ" } else { division },
                            );
                        }
                    } else {
                        let free = "أبجدهوزحطيكلمنسعفصقرشتثخذضظغ"
                            .chars()
                            .map(|ch| ch.to_string())
                            .find(|next| {
                                sections.iter().all(|&c| {
                                    let label = reports::grade(&a.classes[c].name).1;
                                    review::normalize(if label.is_empty() { "أ" } else { label })
                                        != review::normalize(next)
                                })
                            });
                        if let Some(label) = free {
                            put(f, "division0", label);
                        }
                    }
                } else {
                    put(f, "stage", app.db.stage().label());
                    put(f, "division0", "أ");
                }
            }
            "class" => {
                let cl = a.classes.get(i);
                if let Some(c) = cl {
                    put(f, "name", &c.name)
                }
                for &d in &a.days {
                    put(
                        f,
                        format!("d{d}"),
                        cl.map_or(a.periods.min(6), |_| a.configured_limit(i, d)),
                    )
                }
            }
            "subject" => {
                put(f, "cap", 2);
                if let Some(s) = a.subjects.get(i) {
                    put(f, "name", &s.name);
                    put(f, "cap", s.cap);
                    put(f, "icon", s.icon);
                    put(
                        f,
                        "tint",
                        theme::SUBJECTS
                            .iter()
                            .position(|v| Some(v.1) == s.tint)
                            .unwrap_or(0),
                    );
                    put(f, "morning", s.morning - 1);
                    put(f, "code", &s.code);
                    for &(p, c, d) in &s.bans {
                        put(
                            f,
                            ban_key(p, c.map_or(0, |v| v + 1), d.map_or(0, |v| v + 1)),
                            1,
                        )
                    }
                    for &p in &s.blocked {
                        put(f, format!("p{p}"), 1)
                    }
                    for (j, c) in a.classes.iter().enumerate() {
                        put(f, format!("limit{j}"), c.caps[i])
                    }
                }
            }
            "teacher" => {
                put(f, "load", 24);
                put(f, "max", 6);
                put(f, "chain", 4);
                if let Some(t) = a.teachers.get(i) {
                    put(f, "name", &t.name);
                    put(f, "load", t.load);
                    put(f, "max", t.max);
                    put(f, "chain", t.chain);
                    put(f, "code", &t.code);
                    if !t.code.is_empty() {
                        put(f, "showcode", 1);
                    }
                    for &s in &t.subjects {
                        put(f, format!("expand{s}"), 1);
                        put(f, format!("s{s}"), 1);
                        if t.all_grades.contains(&s)
                            || (!t.restricted
                                && t.classes.is_empty()
                                && t.allowed.is_empty()
                                && t.all_grades.is_empty())
                        {
                            put(f, format!("all{s}"), 1);
                        } else {
                            for c in 0..a.classes.len() {
                                if t.qualified(c, s) {
                                    put(f, format!("pair{c}_{s}"), 1);
                                }
                            }
                        }
                    }
                }
            }
            "limits" | "matrix" => {
                for (i, c) in a.classes.iter().enumerate() {
                    if k == "limits" {
                        for &d in &a.days {
                            put(f, format!("l{i}_{d}"), a.configured_limit(i, d))
                        }
                    } else {
                        for (j, v) in c.goals.iter().enumerate() {
                            put(f, format!("g{i}_{j}"), v)
                        }
                    }
                }
            }
            "look" => {
                let v = app.db.studio[app.db.dark as usize]
                    .clone()
                    .unwrap_or_else(|| Look::preset(app.db.dark));
                for (i, s) in v.colors.iter().enumerate() {
                    put(f, format!("col{i}"), s)
                }
                put(f, "radius", v.radius);
                put(f, "spacing", v.spacing);
                put(f, "shadow", v.shadow)
            }
            "shortcut" => {
                for &i in &app.db.shortcuts {
                    put(f, format!("pick{i}"), 1)
                }
            }
            "document" => {
                let o = &app.db.report;
                put(f, "number", &o.number);
                put(f, "date", &o.date);
                put(f, "manager", &o.manager)
            }
            "deep" => {
                put(
                    f,
                    "seconds",
                    if app.page == "distribute" {
                        [30, 180, 600][app.budget]
                    } else {
                        180
                    },
                );
                for (j, id) in ["spacing", "gaps", "balance"].iter().enumerate() {
                    put(f, id, app.db.weights[j])
                }
            }
            _ => {}
        }
    }
    pub(crate) fn teacher_sheet(&mut self, b: &mut Board) -> (f32, f32) {
        let width = b.w.min(560.);
        let left = (b.w - width) * 0.5;
        let top = (b.h * 0.1).round();
        self.chrome(b);
        b.hits.clear();
        b.alpha(R(0., 0., b.w, b.h), 0., SCRIM, 112);
        b.hit(R(0., 0., b.w, b.h), "back");
        b.hit(R(left, top, width, b.h - top), "");
        let mut sheet = Board::screen(b.f, width, b.h - top, b.scale);
        sheet.surface = b.surface;
        sheet.ink = b.ink;
        sheet.main = b.main;
        sheet.accent = b.accent;
        sheet.glyph = b.glyph;
        sheet.selection = b.selection;
        sheet.edge = b.edge;
        sheet.muted = b.muted;
        sheet.dark = b.dark;
        sheet.weight = b.weight;
        sheet.zoom = b.zoom;
        sheet.radius = 12.;
        sheet.bg = sheet.surface;
        sheet.viewport_h = 0.;
        let (bottom, _) = self.scroll_page(&mut sheet);
        self.dialog_content(&mut sheet, 2);
        let (hits, px) = (sheet.hits, sheet.px);
        b.px.draw_pixmap(
            (left * b.scale).round() as i32,
            (top * b.scale).round() as i32,
            px.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
        for (r, cmd) in hits {
            b.hit(R(left + r.0, top + r.1, r.2, r.3), cmd);
        }
        (bottom + top, b.w)
    }
    pub(crate) fn dialog(&self, b: &mut Board) -> (f32, f32) {
        self.dialog_content(b, 0)
    }
    pub(crate) fn dialog_content(&self, b: &mut Board, layer: u8) -> (f32, f32) {
        let app = &self.app;
        let a = app.a();
        let f = &self.form;
        let (k, id, i) = parts(&app.modal);
        let w = b.w;
        let inset = (b.viewport_h * 0.10).round();
        let mut top = (if k == "teacher" { inset + 80. } else { 89. }) - self.y;
        let y = &mut top;
        let heading = match k {
            "school" => "المدرسة وأوقات الدوام",
            "times" => "توقيت الحصص",
            "gradeform" if f.contains_key("template") => "إضافة شعبة",
            "newsection" => "إضافة شعبة",
            "gradeform" if i == usize::MAX => "إضافة صف",
            "gradeform" | "edit-template" => "تعديل الصف",
            "confirm" if id.starts_with("remove-grade:") => "حذف الصف",
            "class" => "الصف والشعبة",
            "subject" => "بيانات المادة",
            "teacher" if i == usize::MAX => "إضافة معلم",
            "teacher" => "تعديل بيانات المعلم",
            "menu" => "جدولي",
            "weekmenu" => "الجدول الدراسي",
            "cell" => "تفاصيل الحصة",
            "confirmmove" => "تأكيد التبديل",
            "quality" => "تحليل جودة الجدول",
            "output" => "الطباعة والتصدير",
            "document" => "بيانات المستند والتوقيع",
            "guide" => "دليل الاستخدام",
            "blocked" => "هذا التبديل غير متاح",
            "changes" | "compare" => "معاينة التغييرات",
            "walk" => "شاهد التغييرات خطوة بخطوة",
            "result" if app.comparing => "مقارنة حلول التوزيع",
            "calendar" => "اختيار اليوم",
            "weeks" => "تكرار الجدول",
            "pick" => match id {
                "t" | "abs" => "اختيار المعلّم",
                "c" => "اختيار الصف والشعبة",
                "day" => "اختيار اليوم",
                "scope-c" => "اختيار الصف",
                "scope-s" => "اختيار المادة",
                _ => "اختر من القائمة",
            },
            "shortcut" => "الوصول السريع",
            "look" => "تخصيص الواجهة",
            "preflight" => "الفحص الذكي قبل التوزيع",
            "ready" => "فحص جاهزية المدرسة",
            "paused" => "توزيع الحصص",
            "why" if app.candidate.as_ref().is_some_and(|x| shortage(x) == 0) => {
                "السعة وتفاصيل التوزيع"
            }
            "why" => "لماذا تعذّر التوزيع؟",
            "deep" => "بحث معمّق على الهاتف",
            "running" => "جارٍ البحث…",
            "result" => "نتيجة التوزيع",
            "trial" => "تجربة اقتراح تخفيف محدود",
            "advice" => "اقتراحات التخفيف",
            "plan" => "البدلاء المتاحون",
            "snapshot" => "حفظ نسخة",
            "approve" => "اعتماد الجدول",
            "import" => "استعادة النسخة الاحتياطية",
            "search" => "البحث",
            "notifications" => "الإشعارات",
            _ => "تأكيد الإجراء",
        };
        if layer != 2 {
            match k {
                "menu" => {
                    history_buttons(b, y, app);
                    for j in 0..NAV.len() {
                        link(b, y, j, a)
                    }
                }
                "weekmenu" => {
                    for j in [9, 10, 16, 6, 12] {
                        link(b, y, j, a)
                    }
                    button(b, y, "تراجع", "undo", false);
                    button(b, y, "إعادة", "redo", false)
                }
                "document" => {
                    for (t, v) in [
                        ("manager", "اسم المدير"),
                        ("number", "رقم الجدول"),
                        ("date", "يعمل بموجبه اعتبارًا من تاريخ"),
                    ] {
                        input(b, y, f, t, v)
                    }
                    button(b, y, "حفظ", "document", true)
                }
                "quality" => {
                    for (v, t) in indicators(a).iter().zip([
                        "فراغات المعلمين",
                        "أكثر فراغات لمعلم في يوم",
                        "مؤشر توازن المواد",
                        "مؤشر تباعد التكرار",
                    ]) {
                        note(b, y, &format!("{t}      {}", ar(v)))
                    }
                    note(
                        b,
                        y,
                        "القيمة الأقل أفضل. راجع فحص التعارضات قبل اعتماد الجدول.",
                    );
                    link(b, y, 9, a)
                }
                "calendar" => {
                    for day in 0..7 {
                        let date = self.home_date.at(day);
                        let totals = a.lessons.iter().filter(|l| l.k / 16 == day).count();
                        let description = if a.days.contains(&day) {
                            ar(format!("{totals} حصة"))
                        } else {
                            "عطلة".into()
                        };
                        let rect = R(16., *y, w - 32., 58.);
                        if date == self.home_date {
                            b.alpha(rect, 15., b.main, 22)
                        }
                        b.icon(
                            R(w - 63., *y, 42., 58.),
                            if date == self.home_date {
                                0xe070
                            } else {
                                native::GLYPHS[2]
                            },
                            20.,
                            b.accent,
                        );
                        b.rt(
                            R(92., *y + 4., w - 159., 27.),
                            &date.label(),
                            14.,
                            b.ink,
                            false,
                        );
                        b.rt(
                            R(92., *y + 31., w - 159., 22.),
                            &description,
                            12.,
                            b.muted,
                            false,
                        );
                        if date.stamp() == app.date {
                            b.mid(R(22., *y, 64., 58.), "اليوم", 12., b.accent, true)
                        } else {
                            b.icon(R(22., *y, 42., 58.), 0xe072, 17., b.muted)
                        }
                        b.hit(rect, format!("weekday:{day}"));
                        *y += 59.;
                    }
                    input(b, y, f, "home_date", "اختيار تاريخ آخر · سنة / شهر / يوم");
                    button(b, y, "عرض التاريخ", "pickdate", true);
                    button(b, y, "العودة إلى اليوم", "weekday:today", false)
                }
                "weeks" => {
                    for (j, title) in ["أسبوع واحد", "أسبوعان", "٣ أسابيع", "٤ أسابيع"]
                        .iter()
                        .enumerate()
                    {
                        button(
                            b,
                            y,
                            title,
                            format!("option:weeks:{}", j + 1),
                            app.db.report.weeks == j + 1,
                        )
                    }
                }
                "pick" => {
                    if id.starts_with("scope") {
                        button(
                            b,
                            y,
                            "الكل",
                            format!("value:{id}:0"),
                            if id == "scope-c" {
                                app.scope_c == 0
                            } else {
                                app.scope_s == 0
                            },
                        )
                    }
                    if id == "day" {
                        for &d in &a.days {
                            button(b, y, DAYS[d], format!("value:day:{d}"), d == app.day)
                        }
                    } else {
                        let names = match id {
                            "scope-c" => {
                                for (_, sections) in a.grade_groups() {
                                    button(
                                        b,
                                        y,
                                        &a.grade_label(sections[0]),
                                        format!("value:scope-c:{}", sections[0] + 1),
                                        app.scope_c == sections[0] + 1,
                                    );
                                }
                                Vec::new()
                            }
                            "c" => a.classes.iter().map(|x| &x.name).collect::<Vec<_>>(),
                            "scope-s" => a.subjects.iter().map(|x| &x.name).collect(),
                            _ => a.teachers.iter().map(|x| &x.name).collect(),
                        };
                        let mut order = if id == "c" {
                            reports::ordered(a)
                        } else {
                            (0..names.len()).collect::<Vec<_>>()
                        };
                        if id == "t" && app.page == "reports" {
                            order.sort_by_key(|&j| names[j]);
                        }
                        for j in order {
                            let t = names[j];
                            let index = j + id.starts_with("scope") as usize;
                            let active = match id {
                                "t" => app.t == j,
                                "c" => app.c == j,
                                "abs" => app.absent == j,
                                "scope-s" => app.scope_s == index,
                                _ => false,
                            };
                            button(b, y, t, format!("value:{id}:{index}"), active)
                        }
                    }
                }
                "shortcut" => {
                    for j in 1..NAV.len() {
                        flag(b, y, f, &format!("pick{j}"), NAV[j].1)
                    }
                    button(b, y, "حفظ", "submit", true)
                }
                "search" => {
                    self.query_box(
                        b,
                        R(15., *y, w - 30., 50.),
                        "q",
                        "ابحث عن معلم أو صف أو مادة",
                    );
                    *y += 62.;
                    let q = field(f, "q");
                    let search = review::normalize(q);
                    if let Some((kind, subject)) = review::request(a, q) {
                        button(
                            b,
                            y,
                            "جرّب القرار قبل اعتماده",
                            format!("sim:{kind}:{subject}"),
                            true,
                        )
                    }
                    search_results(b, y, a, &search);
                }
                "look" => {
                    label(b, y, "ألوان الواجهة");
                    theme::pick(
                        b,
                        y,
                        &theme::PALETTE.map(|p| (p.0, p.1)),
                        app.db.hue,
                        "color",
                    );
                    *y += 63.;
                    label(b, y, "تخصيص الألوان");
                    for (j, t) in [
                        "رئيسي",
                        "إبراز",
                        "الخلفية",
                        "البطاقات",
                        "النص",
                        "النص الثانوي",
                        "الحدود",
                        "الأيقونات",
                        "التحديد",
                    ]
                    .iter()
                    .enumerate()
                    {
                        let code = field(f, &format!("col{j}"));
                        let color =
                            u32::from_str_radix(code.trim_start_matches('#'), 16).unwrap_or(0);
                        let expanded = field(f, "palette") == j.to_string();
                        let r = R(16., *y, w - 32., 52.);
                        b.card(r);
                        b.fill(R(w - 64., *y + 8., 36., 36.), 12., b.edge);
                        b.fill(R(w - 63., *y + 9., 34., 34.), 11., color);
                        b.rt(R(65., *y, w - 142., 52.), t, 14., b.ink, true);
                        b.icon(
                            R(25., *y, 32., 52.),
                            if expanded { 0xe074 } else { 0xe071 },
                            18.,
                            b.accent,
                        );
                        b.hit(r, format!("swatch:{j}"));
                        *y += 59.;
                        if expanded {
                            let cols = (((w - 40.) / 44.).floor() as usize).clamp(4, 10);
                            let unit = (w - 40.) / cols as f32;
                            for (idx, &c) in theme::SWATCHES.iter().enumerate() {
                                let hit = R(
                                    w - 20. - unit * ((idx % cols + 1) as f32),
                                    *y + 46. * (idx / cols) as f32,
                                    unit,
                                    46.,
                                );
                                let rect = R(hit.0 + (unit - 38.) * 0.5, hit.1 + 4., 38., 38.);
                                b.fill(rect, 19., if color == c { b.ink } else { b.edge });
                                b.fill(rect.pad(if color == c { 3. } else { 1. }), 18., c);
                                if color == c {
                                    let light = ((c >> 16) * 299
                                        + ((c >> 8) & 255) * 587
                                        + (c & 255) * 114)
                                        > 145000;
                                    b.icon(rect, 0xe070, 20., if light { 0x141527 } else { WHITE });
                                }
                                b.hit(hit, format!("paint:{j}:{idx}"));
                            }
                            *y += 46. * theme::SWATCHES.len().div_ceil(cols) as f32 + 9.;
                        }
                    }
                    for (key, t) in [
                        ("radius", "استدارة الحواف"),
                        ("spacing", "التباعد"),
                        ("shadow", "الظل"),
                    ] {
                        input(b, y, f, key, t)
                    }
                    button(b, y, "حفظ", "submit", true);
                    button(b, y, "استعادة الألوان", "resetlook", false)
                }
                "edit-template" => {
                    label(b, y, &format!("المرحلة · {}", app.db.stage().label()));
                    input(b, y, f, "name", "اسم الصف");
                    button(b, y, "حفظ", "submit", true);
                }
                "gradeform" | "newsection" => {
                    if k == "newsection" || f.contains_key("template") {
                        label(b, y, &format!("الصف · {}", field(f, "name")));
                    } else {
                        label(b, y, &format!("المرحلة · {}", field(f, "stage")));
                        input(b, y, f, "name", "اسم الصف");
                    }
                    let count = if k == "newsection" {
                        1
                    } else {
                        a.grade_groups()
                            .into_iter()
                            .find(|(_, ids)| ids.contains(&i))
                            .map_or(1, |(_, ids)| ids.len())
                    };
                    for idx in 0..count {
                        let title = if count == 1 {
                            "اسم الشعبة".to_string()
                        } else {
                            ar(format!("اسم الشعبة {}", idx + 1))
                        };
                        input(b, y, f, &format!("division{idx}"), &title);
                    }
                    button(b, y, "حفظ", "submit", true);
                }
                "class" | "teacher" | "school" | "subject" | "times" => self.editor(b, y, k, i),
                "snapshot" | "approve" => {
                    input(b, y, f, "name", "اسم النسخة");
                    button(b, y, heading, "submit", true)
                }
                "import" => {
                    if let Some(p) = &app.import_preview {
                        let school = &p.school;
                        b.card(R(14., *y, w - 28., 117.));
                        b.rt(
                            R(26., *y + 11., w - 55., 34.),
                            &school.name,
                            17.,
                            b.ink,
                            true,
                        );
                        b.rt(
                            R(26., *y + 43., w - 55., 27.),
                            &ar(format!("العام الدراسي {}", school.year)),
                            13.,
                            b.muted,
                            false,
                        );
                        b.rt(
                            R(26., *y + 74., w - 55., 29.),
                            &ar(format!(
                                "الجدول النشط · {} حصة · {}",
                                school.lessons.len(),
                                if school.approved {
                                    "معتمد"
                                } else {
                                    "مسوّدة"
                                }
                            )),
                            14.,
                            b.accent,
                            true,
                        );
                        *y += 128.;
                        stats(
                            b,
                            *y,
                            &[
                                (school.classes.len(), "الشُّعب"),
                                (school.teachers.len(), "المعلّمون"),
                                (school.subjects.len(), "المواد"),
                            ],
                        );
                        *y += 94.;
                        if !p.versions.is_empty() {
                            label(b, y, &ar(format!("جداول الأرشيف · {}", p.versions.len())));
                            for v in p.versions.iter().take(3) {
                                note(
                                    b,
                                    y,
                                    &ar(format!(
                                        "{} · {} · {} حصة",
                                        v.title,
                                        v.school.year,
                                        v.school.lessons.len()
                                    )),
                                );
                            }
                            if p.versions.len() > 3 {
                                note(b, y, &ar(format!("و{} جداول أخرى", p.versions.len() - 3)));
                            }
                        }
                        note(
                        b,
                        y,
                        "بعد التأكيد سيحفظ التطبيق نسخة طوارئ من بياناتك الحالية قبل استبدالها.",
                    );
                        button(b, y, "استعادة النسخة", "applyimport", true);
                        button(b, y, "إلغاء", "close", false)
                    }
                }
                "confirm" if id.starts_with("remove-grade:") => {
                    if let Some(row) = app.db.deletion_target(id) {
                        label(b, y, &format!("{} · {}", app.db.stage().label(), row.title));
                        let lessons = a.lessons.iter().filter(|l| row.members.contains(&l.c));
                        let blocked = lessons.clone().any(|l| l.lock);
                        if blocked {
                            note(
                                b,
                                y,
                                "يحتوي الصف على حصص مثبّتة. حرّر تثبيتها قبل حذف الصف وشُعبه.",
                            );
                        } else {
                            if row.members.is_empty() {
                                note(
                                    b,
                                    y,
                                    "هل تريد حذف هذا الصف من قائمة المرحلة؟ لم تُضف له أي شعبة.",
                                );
                            } else {
                                note(b, y, &ar(format!("سيُحذف الصف بكل شُعبه وحصصه من الجدول الحالي. عدد الشُّعب {}، وعدد الحصص الموزّعة {}. ستبقى النسخ المؤرشفة محفوظة.", row.members.len(), lessons.count())));
                            }
                            button(b, y, "تأكيد حذف الصف", id, true);
                        }
                    }
                    button(b, y, "إلغاء", "close", false);
                }
                "confirm" => {
                    if let Some(version) = id
                        .strip_prefix("remove-version:")
                        .and_then(|i| i.parse::<usize>().ok())
                        .and_then(|i| app.db.versions.get(i))
                    {
                        label(b, y, &version.title);
                    }
                    note(b,y,match id.split(':').next().unwrap_or(""){"fresh"=>"سيتم استبدال بيانات المدرسة والنسخ المحفوظة. تأكّد من حفظ نسخة احتياطية.","remove-version"=>"هل تريد حذف هذه النسخة المحفوظة؟ سيبقى الجدول النشط كما هو.","delete"=>"سيتم حذف العنصر وحصصه المرتبطة.","restore"=>"سيتم استبدال الجدول الحالي بالنسخة المحفوظة.","clear"=>"سيتم حذف الحصص غير المثبّتة.","reset-limits"=>"ستُستعاد ٦ حصص لكل صف يوميًا، و٧ للسادس يوم الأحد. ستبقى الحصص المسجّلة في الجدول.","clearavailability"=>"سيُزال المنع في كل الأيام لجميع المعلمين، بما فيه المنع المخصّص لصف أو مادة.",_=>"تأكيد التغيير؟"});
                    button(b, y, "تأكيد", id, true)
                }
                "guide" => {
                    for (j, msg) in [
                        (15, "حدّد أيام الدوام وأوقات الحصص."),
                        (4, "أضف الصفوف والشعب، ثم المواد والمعلمين."),
                        (8, "أدخل عدد الحصص الأسبوعية لكل صف ومادة."),
                        (7, "حدّد الفترات الممنوعة لكل معلّم أو يومًا كاملًا."),
                        (
                            16,
                            "افحص السعة والقيود، ثم اختر أولوية التوزيع وراجع النتيجة قبل الحفظ.",
                        ),
                        (12, "احفظ نسخة للعمل أو اعتمد الجدول بعد معالجة التعارضات."),
                        (6, "اختر تقريرًا وراجع النموذج ثم حدّد الورق وصيغة الملف."),
                    ] {
                        note(b, y, msg);
                        link(b, y, j, a)
                    }
                }
                "blocked" => self.swap_error(b, y),
                "compare" | "changes" | "walk" => self.review(b, y),
                "notifications" => self.notices(b, y),
                "cell" | "confirmmove" => self.lesson(b, y, k, id, i),
                _ => self.search_dialog(b, y, k),
            }
        }
        if layer == 1 {
            return (top, w);
        }
        if k == "teacher" {
            b.fill(R(0., inset, w, 61.), 23., b.surface);
            b.fill(R(0., inset + 28., w, 35.), 0., b.surface);
            b.hit(R(0., inset, w, 62.), "");
            b.rt(
                R(70., inset + 6., w - 88., 50.),
                heading,
                crate::render::SECTION,
                b.ink,
                true,
            );
            let close = R(10., inset + 7., 48., 48.);
            b.sheet_close(close, "back");
            b.fill(R(0., inset + 61., w, 1.), 0., b.edge);
            return (top, w);
        }
        b.fill(R(0., 0., w, 73.), 0., b.surface);
        b.hit(R(0., 0., w, 73.), "");
        b.fill(R(0., 72., w, 1.), 0., b.edge);
        b.rt(R(92., 10., w - 110., 50.), heading, 19., b.ink, true);
        b.btn(
            R(14., 14., 70., 43.),
            if k == "changes" || k == "walk" {
                "رجوع"
            } else if k == "paused" || k == "running" {
                "مراجعة"
            } else if self.busy() {
                "إيقاف"
            } else {
                "إغلاق"
            },
            "back",
            false,
        );
        (top, w)
    }
}
impl Native {
    fn editor(&self, b: &mut Board, y: &mut f32, k: &str, i: usize) {
        let a = self.app.a();
        let f = &self.form;
        if k != "times" {
            input(
                b,
                y,
                f,
                "name",
                match k {
                    "teacher" => "اسم المعلم الكامل",
                    "subject" => "اسم المادة",
                    "school" => "اسم المدرسة",
                    _ => "الصف / الشعبة",
                },
            )
        }
        match k {
            "teacher" => {
                let half = (b.w - 44.) * 0.5;
                for (x, key, title) in [
                    (26. + half, "load", "النصاب الأسبوعي"),
                    (18., "max", "الحد اليومي"),
                ] {
                    let r = R(x, *y, half, 62.);
                    b.fill(r, 12., b.edge);
                    b.fill(
                        r.pad(1.),
                        11.,
                        if b.dark {
                            b.surface
                        } else {
                            mix(b.surface, b.bg, 55)
                        },
                    );
                    b.rt(
                        R(x + 9., *y + 6., half - 18., 22.),
                        title,
                        11.5,
                        b.muted,
                        false,
                    );
                    b.rt(
                        R(x + 14., *y + 25., half - 29., 29.),
                        field(f, key),
                        15.,
                        b.ink,
                        true,
                    );
                    b.hit(r, format!("edit:{key}"));
                }
                *y += 71.;
                input(b, y, f, "chain", "أقصى حصص متتالية");
                label(b, y, "المواد والصفوف المسموحة");
                let groups = a.grade_groups();
                let labels = groups
                    .iter()
                    .map(|(_, ids)| a.grade_label(ids[0]))
                    .collect::<Vec<_>>();
                let long = labels.iter().any(|s| s.chars().count() > 12);
                let cols = if long && (b.w < 370. || b.zoom > 1.12) {
                    1
                } else if long || b.w < 370. || b.zoom > 1.12 {
                    2
                } else {
                    3
                };
                let cw = (b.w - 44.) / cols as f32;
                for (s, subject) in a.subjects.iter().enumerate() {
                    let open = f.contains_key(&format!("expand{s}"));
                    let chosen = f.contains_key(&format!("s{s}"));
                    let r = R(16., *y, b.w - 32., 49.);
                    b.fill(
                        r,
                        10.,
                        if chosen {
                            b.selection.unwrap_or_else(|| mix(b.surface, b.accent, 7))
                        } else {
                            b.surface
                        },
                    );
                    b.icon(
                        R(b.w - 53., *y, 29., 49.),
                        if open { 0xe071 } else { 0xe072 },
                        16.,
                        b.accent,
                    );
                    b.rt(
                        R(24., *y, b.w - 82., 49.),
                        &subject.name,
                        13.5,
                        if chosen { b.accent } else { b.ink },
                        true,
                    );
                    b.hit(r, format!("flip:expand{s}"));
                    *y += 50.;
                    if !open {
                        continue;
                    }
                    let all = f.contains_key(&format!("all{s}"));
                    for n in 0..=groups.len() {
                        let (title, selected, partial, id) =
                            if let Some((_, classes)) = groups.get(n) {
                                let count = classes
                                    .iter()
                                    .filter(|c| f.contains_key(&format!("pair{c}_{s}")))
                                    .count();
                                (
                                    labels[n].as_str(),
                                    all || count == classes.len(),
                                    !all && count > 0 && count < classes.len(),
                                    classes[0].to_string(),
                                )
                            } else {
                                ("جميع الصفوف", all, false, "all".into())
                            };
                        let x = b.w - 22. - (n % cols + 1) as f32 * cw;
                        let row = R(x, *y + (n / cols) as f32 * 44., cw, 44.);
                        let mark = R(x + cw - 23., row.1 + 13., 18., 18.);
                        b.fill(mark, 4., if selected || partial { b.main } else { b.muted });
                        if selected {
                            b.icon(mark, 0xe070, 14., WHITE);
                        } else if partial {
                            b.fill(mark.pad(4.), 2., WHITE);
                        } else {
                            b.fill(mark.pad(1.5), 3., b.surface);
                        }
                        b.rt(R(x + 1., row.1, cw - 30., 44.), title, 12.5, b.ink, false);
                        b.hit(row, format!("grade:{s}:{id}"));
                    }
                    *y += (groups.len() + 1).div_ceil(cols) as f32 * 44. + 6.;
                }
                let row = R(18., *y, b.w - 36., 52.);
                b.rt(row, "الرمز (اختياري)", 13., b.ink, false);
                let open = f.contains_key("showcode");
                b.icon(
                    R(20., *y, 34., 52.),
                    if open { 0xe074 } else { 0xe071 },
                    17.,
                    b.accent,
                );
                b.hit(row, "flip:showcode");
                *y += 56.;
                if open {
                    input(b, y, f, "code", "رمز المعلم");
                }
            }
            "subject" => {
                input(b, y, f, "code", "الاسم المختصر");
                input(b, y, f, "cap", "الحد اليومي للشعبة");
                label(b, y, "أولوية الفترات المبكرة");
                choices(
                    b,
                    y,
                    &["مرنة", "متوسطة", "مرتفعة"],
                    "morning",
                    n(f, "morning"),
                    3,
                );
                label(b, y, "الفترات الممنوعة");
                self.ban_fields(b, *y, 16.);
                *y += 72.;
                self.periods(b, y);
                label(b, y, "لون المادة في الجدول والتقارير");
                theme::pick(b, y, &theme::SUBJECTS, n(f, "tint"), "set:tint");
                label(b, y, "رمز المادة");
                choices(
                    b,
                    y,
                    &[
                        "كتاب",
                        "حساب",
                        "لغات",
                        "علوم",
                        "ديني",
                        "عالم",
                        "فن",
                        "رياضة",
                        "حاسوب",
                        "موسيقى",
                        "هندسة",
                        "طبيعة",
                    ],
                    "icon",
                    n(f, "icon"),
                    4,
                );
                if i < a.subjects.len() {
                    label(b, y, "حد التكرار لكل صف · ٠ للافتراضي");
                    for (j, c) in a.classes.iter().enumerate() {
                        input(b, y, f, &format!("limit{j}"), &c.name)
                    }
                }
            }
            "class" => {
                for &d in &a.days {
                    let key = format!("d{d}");
                    b.card(R(16., *y, b.w - 32., 60.));
                    b.rt(R(183., *y, b.w - 218., 60.), DAYS[d], 14., b.ink, true);
                    counter(b, R(23., *y + 7., 151., 46.), &key, n(f, &key), MAX_DAILY);
                    *y += 69.;
                }
                if i == usize::MAX {
                    label(b, y, "نسخ نصاب صف آخر");
                    button(b, y, "دون نسخ", "set:copy:none", false);
                    for (j, c) in a.classes.iter().enumerate() {
                        button(
                            b,
                            y,
                            &c.name,
                            format!("set:copy:{j}"),
                            field(f, "copy") == j.to_string(),
                        )
                    }
                }
            }
            "school" => {
                for (key, t) in [
                    ("year", "العام الدراسي"),
                    ("director", "مدير المدرسة"),
                    ("city", "المديرية"),
                    ("periods", "عدد الحصص"),
                    ("start", "بداية الدوام"),
                    ("length", "مدة الحصة بالدقائق"),
                    ("pause", "مدة الاستراحة"),
                    ("after", "بعد الحصة"),
                ] {
                    input(b, y, f, key, t)
                }
                label(b, y, "أيام الدوام");
                for j in 0..7 {
                    flag(b, y, f, &format!("d{j}"), DAYS[j])
                }
            }
            "times" => {
                for p in 0..a.periods {
                    label(b, y, NUM[p]);
                    input(b, y, f, &format!("begin{p}"), "البداية");
                    input(b, y, f, &format!("end{p}"), "النهاية")
                }
            }
            _ => {}
        }
        button(
            b,
            y,
            if k == "teacher" {
                "حفظ المعلم"
            } else {
                "حفظ"
            },
            "submit",
            true,
        );
        if i != usize::MAX && matches!(k, "subject" | "class") {
            button(b, y, "حذف", format!("open:confirm:delete:{k}:{i}"), false)
        }
    }
    fn periods(&self, b: &mut Board, y: &mut f32) {
        let w = (b.w - 40.) / 2.;
        for p in 0..self.app.a().periods {
            let key = ban_key(p, n(&self.form, "banclass"), n(&self.form, "banday"));
            let index = parts(&self.app.modal).2;
            let except = matches!(ban_scope(&self.form,p), (_,Some(c),Some(d)) if
                self.app.a().subjects.get(index).is_some_and(|s| s.exceptions.contains(&(p,c,d))));
            let inherited = if except {
                None
            } else {
                inherited_ban(&self.form, |c, d| self.form.contains_key(&ban_key(p, c, d)))
            };
            b.btn(
                R(16. + (1 - p % 2) as f32 * (w + 8.), *y, w, 40.),
                &period_label(p, inherited),
                inherited.map_or_else(
                    || format!("flip:{key}"),
                    |scope| format!("inherited:{scope}"),
                ),
                inherited.is_some() || self.form.contains_key(&key),
            );
            if p % 2 == 1 || p + 1 == self.app.a().periods {
                *y += 48.
            }
        }
    }
    fn lesson(&self, b: &mut Board, y: &mut f32, k: &str, id: &str, c: usize) {
        let a = self.app.a();
        let z = num(id.split(':').nth(1).unwrap_or(""));
        let old = a.at(c, z);
        if k == "confirmmove" {
            label(b, y, &a.classes[c].name);
            if let Some((_, u)) = self.app.swap {
                for (pos, heading, tone) in [
                    (u, "الحصة المختارة", 0x266763),
                    (z, "الوجهة المتاحة", 0x17824f),
                ] {
                    let ink = if b.dark { mix(tone, WHITE, 62) } else { tone };
                    let r = R(16., *y, b.w - 32., 119.);
                    b.card(r);
                    b.fill(
                        r.pad(2.),
                        18.,
                        mix(b.surface, tone, if b.dark { 26 } else { 8 }),
                    );
                    b.fill(R(b.w - 35., *y + 18., 5., 83.), 2., tone);
                    b.rt(R(30., *y + 8., b.w - 80., 30.), heading, 13., ink, true);
                    let mut value = "خانة فارغة".to_string();
                    if let Some(l) = a.at(c, pos) {
                        value = format!("{} · {}", a.subjects[l.s].name, a.teachers[l.t].name);
                    }
                    b.rt(R(30., *y + 39., b.w - 80., 36.), &value, 16., b.ink, true);
                    b.rt(
                        R(30., *y + 76., b.w - 80., 30.),
                        &format!("{} · الحصة {}", DAYS[pos / 16], NUM[pos % 16]),
                        13.,
                        b.muted,
                        false,
                    );
                    *y += 132.;
                }
            }
            button(
                b,
                y,
                if old.is_some() {
                    "تأكيد التبديل"
                } else {
                    "تأكيد النقل"
                },
                format!("move:{id}"),
                true,
            );
            button(b, y, "إلغاء الاختيار", "clear-pair", false);
            return;
        }
        label(
            b,
            y,
            &format!("{} • {} • {}", a.classes[c].name, DAYS[z / 16], NUM[z % 16]),
        );
        if let Some(l) = old {
            note(
                b,
                y,
                &format!("{} • {}", a.subjects[l.s].name, a.teachers[l.t].name),
            )
        }
        if let Some(l) = old {
            button(
                b,
                y,
                if l.lock {
                    "تحرير التثبيت"
                } else {
                    "تثبيت الحصة"
                },
                format!("lock:{id}"),
                false,
            );
            if l.lock {
                return;
            }
            button(b, y, "نقل أو تبديل", format!("swap:{id}"), true);
            button(b, y, "إفراغ الحصة", format!("remove:{id}"), false);
            let mut count = 0;
            for &d in &a.days {
                for p in 0..a.period_limit(c, d) {
                    let j = d * 16 + p;
                    if j == z || count >= 4 {
                        continue;
                    }
                    let mut add = vec![Lesson { k: j, ..l }];
                    if let Some(other) = a.at(c, j) {
                        add.push(Lesson { k: z, ..other })
                    }
                    if check_change(a, &[(c, z), (c, j)], &add).is_ok() {
                        if count == 0 {
                            label(b, y, "اقتراحات التبديل المتاحة")
                        }
                        count += 1;
                        button(
                            b,
                            y,
                            &format!("{} · الحصة {}", DAYS[d], NUM[p]),
                            format!("suggest:{id}:{j}"),
                            false,
                        )
                    }
                }
            }
        }
        label(b, y, "المادة والمعلم");
        for (s, sub) in a.subjects.iter().enumerate() {
            if a.classes[c].goals[s] == 0 {
                continue;
            }
            for t in a.qualifies(c, s) {
                let pair = format!("{s}-{t}");
                button(
                    b,
                    y,
                    &format!("{} · {}", sub.name, a.teachers[t].name),
                    format!("set:pair:{pair}"),
                    field(&self.form, "pair") == pair,
                )
            }
        }
        flag(b, y, &self.form, "lock", "تثبيت بعد الحفظ");
        button(b, y, "حفظ الحصة", format!("place:{id}"), true)
    }
    fn search_dialog(&self, b: &mut Board, y: &mut f32, k: &str) {
        let app = &self.app;
        let f = &self.form;
        let a = if k == "why" {
            app.review_school()
        } else {
            app.pending.as_ref().map_or(app.a(), |p| &p.school)
        };
        if matches!(k, "preflight" | "deep" | "why" | "ready") {
            note(
                b,
                y,
                &ar(format!(
                    "النصاب المطلوب {} حصة · سعة الشُّعب {} خانة قبل فحص إتاحة المعلّمين",
                    a.want(),
                    a.capacity()
                )),
            );
            if k == "why" {
                for (c, cl) in a.classes.iter().enumerate() {
                    let seventh = if a.days.contains(&0) && a.cap(c, 0) >= 7 && cl.sixth_grade() {
                        " · تشمل السابعة يوم الأحد"
                    } else {
                        ""
                    };
                    note(
                        b,
                        y,
                        &ar(format!(
                            "{} · المطلوب {} · السعة {}{}",
                            cl.name,
                            cl.goals.iter().sum::<usize>(),
                            a.section_capacity(c),
                            seventh
                        )),
                    );
                }
            }
        }
        match k {
            "preflight" | "why" | "ready" => {
                let blocks = preflight(a);
                let other = conflicts(a, false);
                note(
                    b,
                    y,
                    &ar(format!(
                        "موانع {}      ملاحظات {}     حصص متبقية {}",
                        blocks.len(),
                        other.len(),
                        shortage(a)
                    )),
                );
                let over_capacity = a
                    .classes
                    .iter()
                    .enumerate()
                    .any(|(c, cl)| cl.goals.iter().sum::<usize>() > a.section_capacity(c));
                if k == "preflight" && blocks.is_empty() {
                    button(b, y, "متابعة إلى التوزيع", "start", true)
                }
                if blocks.is_empty() && other.is_empty() {
                    note(
                        b,
                        y,
                        if k == "why" && shortage(a) == 0 {
                            "اكتمل توزيع جميع الحصص دون تعارض."
                        } else if k == "why" {
                            "لم يظهر تعارض مؤكد في فحص السعة والإعدادات. قد يحتاج المحرّك وقتًا أطول للبحث أو تحرير بعض الحصص المثبّتة."
                        } else {
                            "لم تظهر تعارضات مانعة."
                        },
                    )
                }
                for t in &blocks {
                    note(b, y, &ar(t))
                }
                if over_capacity {
                    note(b,y,"وقت البحث الإضافي لن يزيد سعة الشعبة. راجع النصاب والحدود اليومية. لم يتغيّر جدولك.");
                    button(b, y, "مراجعة الحصص المطلوبة", "nav:matrix", true);
                    button(b, y, "مراجعة الحصص اليومية", "nav:limits", false);
                }
                if !other.is_empty() {
                    label(b, y, "مشكلات في الجدول الحالي");
                    note(
                        b,
                        y,
                        "تخص هذه النتائج النسخة الحالية ولا تعني أن التوزيع الجديد سيكرّرها.",
                    );
                    for t in other {
                        note(b, y, &t)
                    }
                }
                if !over_capacity && (k != "why" || shortage(a) > 0 || !blocks.is_empty()) {
                    button(b, y, "تجربة اقتراح تخفيف محدود", "trial", false)
                }
            }
            "deep" => {
                note(b,y,"يجرّب سلاسل نقل الحصص التي تعيق توزيع الحصص المتبقية. يعمل على الهاتف دون إنترنت.");
                for (key, title) in [("mode", "الأولوية"), ("seconds", "وقت البحث لكل أولوية")]
                {
                    self.search_field(b, R(16., *y, b.w - 32., 63.), key, title);
                    *y += 75.;
                }
                let expanded = f.contains_key("advanced");
                let row = R(14., *y, b.w - 28., 71.);
                b.card(row);
                b.rt(
                    R(60., *y + 7., b.w - 88., 30.),
                    "تفضيلات متقدمة",
                    14.,
                    b.ink,
                    true,
                );
                b.rt(
                    R(60., *y + 35., b.w - 88., 25.),
                    "يتقيّد البحث بالمنع والحصص المثبّتة.",
                    11.5,
                    b.muted,
                    false,
                );
                b.icon(
                    R(20., *y, 36., 71.),
                    if expanded { 0xe074 } else { 0xe071 },
                    18.,
                    b.accent,
                );
                b.hit(row, "flip:advanced");
                *y += 82.;
                if expanded {
                    for (key, title) in [
                        ("spacing", "فصل حصتي المادة"),
                        ("gaps", "تقليل فراغات المعلمين"),
                        ("balance", "توازن الأيام والمواد"),
                    ] {
                        self.search_field(b, R(16., *y, b.w - 32., 63.), key, title);
                        *y += 75.;
                    }
                }
                if n(f, "mode") == 3 {
                    let total = n(f, "seconds") * 3;
                    note(
                        b,
                        y,
                        &ar(format!(
                            "مقارنة ثلاث أولويات بوقت إجمالي يصل إلى {} دقيقة و{} ثانية.",
                            total / 60,
                            total % 60
                        )),
                    );
                }
                note(b,y,"يستمر البحث في الخلفية حتى اكتمال الحصص أو ثبوت تعارض أو انتهاء الوقت. يمكنك إيقافه واستئنافه من الإشعار.");
                button(b, y, "بدء البحث", "deepsearch", true)
            }
            "running" | "paused" => {
                let paused = k == "paused";
                let left = app.time_left().as_secs_f32().ceil() as usize;
                let candidate = if app.comparing {
                    app.alternatives
                        .iter()
                        .filter_map(|item| item.as_ref().map(|v| &v.0))
                        .min_by_key(|s| shortage(s))
                } else {
                    app.candidate.as_ref()
                };
                let wanted = a.want();
                let missing = candidate.map_or(wanted, shortage);
                let stage = if paused {
                    "البحث متوقف مؤقتًا"
                } else if missing == 0 {
                    "تحسين التوقيت ومراجعة القيود"
                } else if app.endgames.iter().any(|e| e.passes > 0) {
                    "إنقاذ الحصص المتبقية"
                } else if app.round >= app.initial_rounds {
                    "استكمال الحصص المتبقية"
                } else {
                    "البحث عن توزيع مناسب"
                };
                let w = b.w - 28.;
                b.card(R(14., *y, w, 197.));
                let mark = R(b.w * 0.5 - 25., *y + 14., 50., 50.);
                b.alpha(mark, 16., b.main, 22);
                if paused {
                    for dx in [16., 28.] {
                        b.fill(R(mark.0 + dx, mark.1 + 14., 6., 22.), 2., b.accent);
                    }
                } else {
                    b.icon(mark, native::GLYPHS[16], 26., b.accent);
                }
                b.mid(R(24., *y + 71., w - 20., 31.), stage, 16., b.ink, true);
                b.mid(
                    R(24., *y + 104., w - 20., 27.),
                    &ar(if missing == 0 {
                        format!("الوقت المتبقي {} د و{} ث", left / 60, left % 60)
                    } else {
                        format!(
                            "نتائج جديدة {} · المتبقي {} د و{} ث",
                            app.manager.unique,
                            left / 60,
                            left % 60
                        )
                    }),
                    12.5,
                    b.muted,
                    false,
                );
                let track = R(32., *y + 143., w - 36., 9.);
                b.fill(track, 4.5, b.edge);
                let percent = wanted.saturating_sub(missing) as f32 / wanted.max(1) as f32;
                let filled = track.2 * percent;
                if filled > 0. {
                    b.fill(
                        R(track.0 + track.2 - filled, track.1, filled, track.3),
                        4.5,
                        b.main,
                    );
                }
                b.mid(
                    R(24., *y + 155., w - 20., 34.),
                    &ar(format!(
                        "أفضل نتيجة {} من {} حصة",
                        wanted.saturating_sub(missing),
                        wanted
                    )),
                    13.,
                    b.accent,
                    true,
                );
                *y += 208.;
                stats(
                    b,
                    *y,
                    &[
                        (missing, "المتبقي"),
                        (wanted.saturating_sub(missing), "الموزّع"),
                        (a.lessons.iter().filter(|l| l.lock).count(), "المثبّت"),
                    ],
                );
                if missing > 0 {
                    b.hit(R(b.w - 14. - w / 3., *y, w / 3., 82.), "missing");
                }
                *y += 100.;
                if !paused {
                    b.rt(
                        R(20., *y, b.w - 40., 30.),
                        &ar(app.live_status()),
                        13.,
                        b.ink,
                        true,
                    );
                    *y += 38.;
                }
                if missing > 0 {
                    button(
                        b,
                        y,
                        if app.missing_open {
                            "إخفاء تفاصيل النقص"
                        } else {
                            "تفاصيل الحصص المتبقية"
                        },
                        "missing",
                        false,
                    );
                    if app.missing_open {
                        missing_cards(b, y, candidate.unwrap_or(app.review_school()));
                    }
                }
                button(
                    b,
                    y,
                    if paused {
                        "استئناف البحث"
                    } else {
                        "إيقاف مؤقت"
                    },
                    if paused { "resume" } else { "pause" },
                    true,
                );
                button(b, y, "إيقاف ومراجعة أفضل نتيجة", "stop", false);
                button(b, y, "إلغاء دون حفظ", "close", false);
                let details = app.attempt_progress();
                if !details.is_empty() {
                    label(b, y, "تفاصيل البحث");
                    note(b, y, &ar(details));
                }
            }
            "trial" => {
                note(
                    b,
                    y,
                    &ar(format!(
                        "المحاولة {} من {}",
                        app.trial_round,
                        app.relief.len()
                    )),
                );
                let track = R(20., *y, b.w - 40., 10.);
                b.fill(track, 5., b.edge);
                let filled = track.2 * app.trial_round as f32 / app.relief.len().max(1) as f32;
                if filled > 0. {
                    b.fill(R(track.0 + track.2 - filled, *y, filled, 10.), 5., b.main);
                }
                *y += 32.;
                button(b, y, "إيقاف البحث", "stop", true);
            }
            "advice" => {
                if app.relief.suggestions.is_empty() {
                    note(b, y, "لم يُعثر على تخفيف مناسب. راجع المتطلبات وسعة الصفوف.")
                }
                for s in &app.relief.suggestions {
                    note(b, y, &ar(s))
                }
                if let Some(trial) = &app.relief.answer {
                    note(b,y,&ar(format!("نتيجة التجربة {} من {} حصة، دون تعارض. المتبقي قبل التجربة {}. لم يتغيّر جدولك.",trial.lessons.len(),trial.want(),app.relief.before)));
                    if app.page == "distribute" {
                        button(b, y, "مراجعة الاقتراح قبل الموافقة", "accept-relief", true);
                    }
                    button(b, y, "إلغاء دون تعديل", "back", false);
                }
            }
            "plan" => {
                for l in &app.plan {
                    note(
                        b,
                        y,
                        &format!(
                            "{} · {} · {}",
                            a.classes[l.c].name,
                            NUM[l.k % 16],
                            a.teachers[l.t].name
                        ),
                    )
                }
                if app.plan.is_empty() {
                    note(b, y, "لا يوجد بديل متاح للحصص المحددة.")
                } else {
                    button(b, y, "تطبيق البدائل", "applyplan", true)
                }
            }
            "result" => {
                if !app.comparing
                    && app.page != "whatif"
                    && app
                        .candidate
                        .as_ref()
                        .is_some_and(|s| !s.lessons.is_empty() && shortage(s) == 0)
                {
                    button(b, y, "مراجعة التوزيع وتطبيقه", "open:changes", true);
                    note(b,y,"اكتملت الحصص. راجع النتيجة ثم اضغط «تطبيق التوزيع» لتحديث الجدول والتقارير.");
                }
                note(
                    b,
                    y,
                    &ar(format!(
                        "{} · {} جولة بحث · {:.1} ثانية",
                        app.ended_by,
                        app.round,
                        app.elapsed.as_secs_f32()
                    )),
                );
                let progress = app.attempt_progress();
                if !progress.is_empty() {
                    note(b, y, &ar(progress))
                }
                if app.comparing {
                    self.profile_cards(b, y);
                }
                if let Some(x) = &app.candidate {
                    note(
                        b,
                        y,
                        &ar(format!(
                            "الموزّع {} من {} · المتبقي {} · الفجوات {}",
                            x.lessons.len(),
                            x.want(),
                            shortage(x),
                            indicators(x)[0]
                        )),
                    );
                    if shortage(x) > 0 {
                        if app.page == "distribute" {
                            if app.auto_trial {
                                note(b, y, "جارٍ اختبار تخفيف القيود على نسخة مؤقتة…");
                            } else if app.relief.answer.is_some() {
                                button(b, y, "عرض اقتراح يكمل الجدول", "open:advice", true);
                            } else {
                                button(b, y, "اقتراح تخفيف القيود", "trial", false);
                            }
                        }
                        missing_cards(b, y, x);
                    }
                    if !app.comparing
                        && (app.page == "whatif" || shortage(x) > 0 || x.lessons.is_empty())
                    {
                        button(
                            b,
                            y,
                            if app.page == "whatif" {
                                "مراجعة التغييرات"
                            } else {
                                "معاينة التغييرات قبل الحفظ"
                            },
                            "open:changes",
                            true,
                        );
                    }
                    if app.page != "whatif" {
                        if x.lessons.is_empty() {
                            note(b, y, "لا توجد حصص موزّعة لحفظها.");
                        } else if shortage(x) > 0 {
                            note(b,y,"ستُحفظ المسوّدة الناقصة في الأرشيف، ويبقى الجدول الحالي نشطًا دون تغيير.");
                        }
                    } else {
                        note(b, y, "هذه معاينة على نسخة مؤقتة. لم تتغيّر بيانات المدرسة.")
                    }
                } else {
                    note(b, y, "لم يتم العثور على توزيع صالح.")
                }
                button(
                    b,
                    y,
                    if app.candidate.as_ref().is_some_and(|x| shortage(x) == 0) {
                        "السعة وتفاصيل التوزيع"
                    } else {
                        "لماذا تعذّر التوزيع؟"
                    },
                    "open:why",
                    false,
                )
            }
            _ => {}
        }
    }
}
