//! Long-press actions sit over the full school report. The underlying scroll
//! position and ordinary tap-to-swap selection stay intact while reviewing.
use crate::{render::*, reports::ar, *};

#[derive(Clone, Copy)]
pub(crate) enum Quick {
    Options(Lesson),
    Preview(Lesson, Option<MoveSuggestion>),
}
impl Quick {
    fn source(self) -> Lesson {
        match self {
            Self::Options(l) | Self::Preview(l, _) => l,
        }
    }
}
impl Native {
    fn full_school_report(&self) -> bool {
        self.app.page == "reports"
            && self.full
            && matches!(self.app.report.as_str(), "all" | "library")
            && self.app.modal.is_empty()
            && self.dropdown.is_empty()
            && self.editor.is_none()
    }

    // Hit-testing here and on Move must agree with tap dispatch, including
    // opaque overlays, pinned headings and cells shared by two printed columns.
    #[cfg(any(target_os = "android", test))]
    pub(crate) fn hold_at(&self, x: f32, y: f32) -> Option<String> {
        let cmd = self
            .hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains(x, y))?
            .1
            .as_str();
        if cmd.starts_with("counter:") {
            return Some(cmd.to_owned());
        }
        if self.quick.is_some() || !self.full_school_report() {
            return None;
        }
        let id = cmd.strip_prefix("cell:")?;
        let (c, k) = id.split_once(':')?;
        self.app.a().at(c.parse().ok()?, k.parse().ok()?)?;
        Some(format!("hold:{id}"))
    }

    // In a valid timetable the displayed subject normally has no ban.
    // When aiming a swap at a forbidden slot, name the incoming subject
    // explicitly and lift only its restriction at the destination.
    fn restricted_subject(&self, l: Lesson) -> Option<usize> {
        let a = self.app.a();
        let banned = |s: usize| a.subjects[s].forbidden(l.c, l.k / 16, l.k % 16);
        if banned(l.s) {
            return Some(l.s);
        }
        let (c, k) = self.app.swap?;
        if c != l.c || k == l.k {
            return None;
        }
        let src = a.at(c, k)?;
        banned(src.s).then_some(src.s)
    }

    pub(crate) fn quick_action(&mut self, cmd: &str) {
        if !self.full_school_report() {
            self.quick = None;
            return;
        }
        if let Some(id) = cmd.strip_prefix("hold:") {
            let Some((c, k)) = id
                .split_once(':')
                .and_then(|(c, k)| Some((c.parse().ok()?, k.parse().ok()?)))
            else {
                return;
            };
            self.quick = self.app.a().at(c, k).map(Quick::Options);
            return;
        }
        let Some(menu) = self.quick.take() else {
            return;
        };
        let l = menu.source();
        let a = self.app.a();
        if a.at(l.c, l.k) != Some(l) {
            self.message("تغيّرت الحصة، اخترها مجددًا.");
            return;
        }
        match (menu, cmd) {
            (Quick::Options(_), "quick-best") if !l.lock => {
                let suggestion = best_move(a, l, self.app.db.weights);
                self.quick = Some(Quick::Preview(l, suggestion));
            }
            (Quick::Preview(..), "quick-options") => self.quick = Some(Quick::Options(l)),
            (Quick::Options(_), "quick-lift") => {
                let Some(s) = self.restricted_subject(l) else {
                    return;
                };
                let mut next = self.app.db.clone();
                if !next.school.subjects[s].lift(l.c, l.k / 16, l.k % 16) {
                    return;
                }
                next.school.approved = false;
                if !next.school.verify() {
                    self.message("تعذّر التحقق من التعديل.");
                    return;
                }
                let pair = self.app.swap;
                let message = format!("رُفع منع {} لهذه الشعبة والفترة فقط", a.subjects[s].name);
                self.app.commit(next, &message);
                self.app.swap = pair;
                self.targets = self.swap_targets();
                self.report_undo = true;
                self.message(&message);
            }
            (Quick::Preview(_, Some(plan)), "quick-apply") => {
                if a.at(l.c, plan.dest) != plan.partner {
                    self.message("تغيّرت الوجهة، اطلب اقتراحًا جديدًا.");
                    return;
                }
                // Use the normal manual change path for a final constraint
                // check, undo history, archiving and persistence.
                self.app.swap = Some((l.c, l.k));
                self.event(&format!("move:{}:{}", l.c, plan.dest), "");
                if self.app.swap.is_some() {
                    self.targets = self.swap_targets();
                } else if plan.partner.is_none() && self.report_undo {
                    self.message("نُقلت الحصة وتحدّث الجدول.");
                }
            }
            _ => {}
        }
    }

    pub(crate) fn quick_sheet(&self, b: &mut Board, menu: Quick) {
        let l = menu.source();
        let a = self.app.a();
        let w = b.w.min(500.);
        let x = (b.w - w) * 0.5;
        let h = match menu {
            Quick::Options(_) => 307.,
            Quick::Preview(..) => 373.,
        };
        let unit = (b.h / h).min(1.);
        let y = b.h - h * unit;
        let r =
            |u: f32, v: f32, width: f32, height: f32| R(x + u, y + v * unit, width, height * unit);
        b.hits.clear();
        b.alpha(R(0., 0., b.w, b.h), 0., 0x10173b, 118);
        b.hit(R(0., 0., b.w, b.h), "quick-close");
        let panel = r(0., 0., w, h + 30.);
        b.fill(panel, 24., b.surface);
        b.hit(panel, "");
        let close = r(10., 10., 44., 44.);
        b.icon(close, 0xe1b1, 18., b.accent);
        b.hit(close, "quick-close");
        let title = match menu {
            Quick::Options(_) => "خيارات الحصة",
            _ => "اقتراح محرك التوزيع",
        };
        b.rt(r(62., 8., w - 82., 44.), title, 18., b.ink, true);
        let (fg, bg) = self.card_colors(b, l, false);
        b.fill(r(16., 59., w - 32., 76.), 15., bg);
        b.rt(
            r(28., 65., w - 56., 31.),
            &format!("{} · {}", a.subjects[l.s].name, a.teachers[l.t].name),
            15.,
            fg,
            true,
        );
        b.rt(
            r(28., 97., w - 56., 29.),
            &format!(
                "{} · {} · الحصة {}",
                a.classes[l.c].name,
                DAYS[l.k / 16],
                NUM[l.k % 16]
            ),
            12.,
            fg,
            false,
        );
        match menu {
            Quick::Options(_) => {
                if let Some(s) = self.restricted_subject(l) {
                    b.btn(
                        r(16., 149., w - 32., 46.),
                        "رفع القيد عن المادة",
                        "quick-lift",
                        false,
                    );
                    b.mid(
                        r(19., 198., w - 38., 28.),
                        &format!("{} · لهذه الشعبة والفترة فقط", a.subjects[s].name),
                        12.,
                        b.muted,
                        false,
                    );
                } else {
                    b.mid(
                        r(16., 152., w - 32., 32.),
                        "لا يوجد منع للمادة في هذه الفترة",
                        13.,
                        b.ink,
                        true,
                    );
                    b.mid(
                        r(16., 186., w - 32., 30.),
                        "لرفع منع التبديل، اختر المصدر ثم اضغط مطوّلًا على الوجهة.",
                        11.5,
                        b.muted,
                        false,
                    );
                }
                if l.lock {
                    b.mid(
                        r(16., 236., w - 32., 49.),
                        "الحصة مثبّتة ولا يمكن نقلها",
                        14.,
                        b.muted,
                        true,
                    );
                } else {
                    b.btn(
                        r(16., 236., w - 32., 49.),
                        "اقتراح أفضل مكان لنقل الحصة",
                        "quick-best",
                        true,
                    );
                }
            }
            Quick::Preview(_, None) => {
                b.mid(
                    r(16., 157., w - 32., 37.),
                    "لم أجد نقلًا أو تبديلًا مباشرًا متاحًا",
                    15.,
                    b.ink,
                    true,
                );
                b.mid(
                    r(16., 205., w - 32., 46.),
                    "لم يتغيّر الجدول أو أيّ قيد.",
                    13.,
                    b.muted,
                    false,
                );
                b.btn(r(16., 303., w - 32., 49.), "رجوع", "quick-options", false);
            }
            Quick::Preview(_, Some(plan)) => {
                let k = plan.dest;
                b.rt(
                    r(19., 146., w - 38., 34.),
                    &format!("{} · الحصة {}", DAYS[k / 16], NUM[k % 16]),
                    16.,
                    b.accent,
                    true,
                );
                let other = plan.partner.map_or(
                    "خانة فارغة في الشعبة نفسها".into(),
                    |p| {
                        format!(
                            "تبديل مع {} · {}",
                            a.subjects[p.s].name, a.teachers[p.t].name
                        )
                    },
                );
                b.rt(r(19., 181., w - 38., 32.), &other, 13., b.ink, true);
                b.fill(r(16., 220., w - 32., 70.), 12., b.bg);
                let reason = if plan.options == 1 {
                    "الخيار الوحيد المتاح ضمن القيود".into()
                } else {
                    ar(format!(
                        "الأفضل بين {} خيارات وفق الفراغات والتوازن والتباعد",
                        plan.options
                    ))
                };
                b.mid(r(24., 225., w - 48., 28.), &reason, 12., b.ink, true);
                b.mid(
                    r(24., 254., w - 48., 28.),
                    &ar(format!(
                        "فراغات المعلّمين قبل التعديل {} · بعده {}",
                        plan.before[0], plan.after[0]
                    )),
                    12.,
                    b.muted,
                    false,
                );
                b.btn(r(16., 303., 91., 49.), "إلغاء", "quick-close", false);
                b.btn(
                    r(116., 303., w - 132., 49.),
                    if plan.partner.is_some() {
                        "تأكيد التبديل"
                    } else {
                        "تأكيد النقل"
                    },
                    "quick-apply",
                    true,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Fonts;
    fn click(ui: &mut Native, key: &str) {
        let r = ui
            .hits
            .iter()
            .rev()
            .find(|(_, id)| id == key)
            .unwrap_or_else(|| panic!("{key}"))
            .0;
        ui.tap(r.0 + r.2 * 0.5, r.1 + r.3 * 0.5);
    }
    #[test]
    fn hold_all_six_models_lifts_only_this_slot_and_undo_survives() {
        let mut fonts = Fonts::default();
        for model in 1..=6 {
            let mut ui = Native::with_test_school();
            ui.dispatch("openfull");
            ui.dispatch(&format!("option:model:{model}"));
            ui.app.db.dark = model % 2 == 0;
            ui.render(&mut fonts, 390., 844., 0.7);
            ui.drag(42., -285.);
            ui.render(&mut fonts, 390., 844., 0.7);
            let (x, y, id) = ui
                .hits
                .iter()
                .find_map(|(r, cmd)| {
                    let (x, y) = (r.0 + r.2 / 2., r.1 + r.3 / 2.);
                    (cmd.starts_with("cell:")
                        && (24.0..365.).contains(&x)
                        && (140.0..710.).contains(&y))
                    .then(|| ui.hold_at(x, y).map(|id| (x, y, id)))
                    .flatten()
                })
                .expect("visible lesson");
            let mut c = id.split(':').skip(1).map(num);
            let (c, k) = (c.next().unwrap(), c.next().unwrap());
            let l = ui.app.a().at(c, k).unwrap();
            let s = &mut ui.app.db.school.subjects[l.s];
            let (d, p) = (k / 16, k % 16);
            s.blocked.push(p);
            s.bans.extend([
                (p, Some(c), Some(d)),
                (p, None, Some(d)),
                (p, Some(c), None),
            ]);
            let before = ui.app.a().clone();
            let scroll = (ui.x, ui.y);
            ui.dispatch(&id);
            ui.render(&mut fonts, 390., 844., 0.7);
            assert!(ui.hold_at(x, y).is_none());
            assert!(ui.app.swap.is_none());
            click(&mut ui, "quick-lift");
            assert!(ui.quick.is_none() && ui.full && ui.report_undo && ui.dirty());
            assert_eq!((ui.x, ui.y), scroll);
            let reopened = Native::new(&ui.snapshot());
            let a = reopened.app.a();
            assert!(!reopened.load_failed);
            assert_eq!(a.lessons, before.lessons);
            assert_eq!(a.teachers, before.teachers);
            for i in 0..a.classes.len() {
                for &day in &a.days {
                    assert_eq!(a.subjects[l.s].forbidden(i, day, p), (i, day) != (c, d));
                }
            }
            ui.dispatch("undo");
            assert_eq!(ui.app.a(), &before);
            ui.dispatch("redo");
            ui.dispatch("nav:subjects");
            ui.dispatch(&format!("set:banclass:{}", c + 1));
            ui.dispatch(&format!("set:banday:{}", d + 1));
            ui.dispatch(&format!("block:{}:{p}", l.s));
            assert!(ui.app.a().subjects[l.s].forbidden(c, d, p));
        }
    }
    #[test]
    fn hold_proposal_matches_exhaustive_scoring_and_requires_confirmation() {
        let mut ui = Native::with_test_school();
        ui.dispatch("openfull");
        let a = ui.app.a().clone();
        let (l, plan) = a
            .lessons
            .iter()
            .find_map(|&l| best_move(&a, l, ui.app.db.weights).map(|p| (l, p)))
            .unwrap();
        let original = ui.snapshot();
        let mut ranked = vec![];
        for &d in &a.days {
            for p in 0..a.period_limit(l.c, d) {
                let k = d * 16 + p;
                if k == l.k {
                    continue;
                }
                let mut add = vec![Lesson { k, ..l }];
                if let Some(old) = a.at(l.c, k) {
                    add.push(Lesson { k: l.k, ..old });
                }
                let rem = [(l.c, l.k), (l.c, k)];
                if check_change(&a, &rem, &add).is_err() {
                    continue;
                }
                let mut after = a.clone();
                after.lessons.retain(|m| !rem.contains(&(m.c, m.k)));
                after.lessons.extend(add);
                ranked.push((preference_score(&after, &a, 2, ui.app.db.weights), k));
            }
        }
        assert_eq!(plan.options, ranked.len());
        assert_eq!(ranked.iter().min_by_key(|v| v.0).unwrap().1, plan.dest);
        let mut fonts = Fonts::default();
        for confirm in [false, true] {
            ui.dispatch(&format!("hold:{}:{}", l.c, l.k));
            ui.render(&mut fonts, 320., 640., 0.75);
            click(&mut ui, "quick-best");
            ui.render(&mut fonts, 320., 640., 0.75);
            assert_eq!(ui.snapshot(), original);
            click(
                &mut ui,
                if confirm {
                    "quick-apply"
                } else {
                    "quick-close"
                },
            );
            if !confirm {
                assert_eq!(ui.snapshot(), original);
            }
        }
        assert_eq!(
            ui.app.a().at(l.c, plan.dest),
            Some(Lesson { k: plan.dest, ..l })
        );
        assert!(conflicts(ui.app.a(), false).is_empty());
        assert!(ui.report_undo && ui.full);
        ui.dispatch("undo");
        assert_eq!(ui.snapshot(), original);
    }
    #[test]
    fn local_ban_swap_target_and_no_legal_moves() {
        let mut ui = Native::with_test_school();
        ui.dispatch("openfull");
        let a = ui.app.a();
        let l = *a.lessons.iter().find(|l| !l.lock).unwrap();
        let other = *a
            .lessons
            .iter()
            .find(|m| m.c == l.c && m.s != l.s && m.k != l.k && !m.lock)
            .unwrap();
        let ban = (other.k % 16, Some(l.c), Some(other.k / 16));
        ui.app.db.school.subjects[l.s].bans.push(ban);
        ui.dispatch(&format!("cell:{}:{}", l.c, l.k));
        ui.dispatch(&format!("hold:{}:{}", l.c, other.k));
        ui.dispatch("quick-lift");
        assert!(ui.app.a().subjects[l.s].bans.is_empty());
        assert_eq!(ui.app.swap, Some((l.c, l.k)));
        ui.dispatch("clear-pair");
        for m in &mut ui.app.db.school.lessons {
            m.lock = true;
        }
        assert!(best_move(ui.app.a(), ui.app.a().at(l.c, l.k).unwrap(), [1; 3]).is_none());
        ui.app
            .db
            .school
            .lessons
            .iter_mut()
            .find(|m| m.c == l.c && m.k == l.k)
            .unwrap()
            .lock = false;
        assert!(best_move(ui.app.a(), l, [1; 3]).is_none());
    }
    #[test]
    fn default_ninety_preserves_explicit_scale() {
        let mut ui = Native::new("");
        assert_eq!(ui.app.db.scale, 90);
        ui.dispatch("value:scale:115");
        let mut reload = Native::new(&ui.snapshot());
        assert_eq!(reload.app.db.scale, 115);
        reload.dispatch("reset-size");
        assert_eq!(reload.app.db.scale, 90);
    }
}
