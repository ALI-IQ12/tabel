use crate::{pages::*, render::*, reports::ar, *};
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};
pub fn normalize(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .chars()
        .filter_map(|ch| match ch {
            '\u{064b}'..='\u{065f}' | '\u{0670}' | 'ـ' => None,
            'أ' | 'إ' | 'آ' | 'ٱ' => Some('ا'),
            'ى' => Some('ي'),
            'ة' => Some('ه'),
            x => Some(x),
        })
        .collect()
}
pub fn request(a: &School, s: &str) -> Option<(usize, usize)> {
    let query = normalize(s);
    if query == normalize("باعد بين حصتي المادة") {
        return Some((2, 0));
    }
    if query == normalize("أريد أقل تغييرات") {
        return Some((3, 0));
    }
    a.subjects
        .iter()
        .position(|sub| query == normalize(&format!("أبعد {} عن الحصة الأولى", sub.name)))
        .map(|i| (0, i))
}
// Compare the same lesson by section and subject. Consume exact matches before
// pairing remaining occurrences with a minimum-cost assignment, so that moving
// one lesson is one change even when the teacher also changes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Placement<'a> {
    k: usize,
    teacher: &'a str,
    ordinal: usize,
}
fn pairing(old: &[Placement], new: &[Placement]) -> Vec<usize> {
    let n = old.len().max(new.len());
    let mut u = vec![0i32; n + 1];
    let mut v = vec![0i32; n + 1];
    let mut row = vec![0; n + 1];
    let mut prev = vec![0; n + 1];
    for i in 1..=n {
        row[0] = i;
        let mut j = 0;
        let mut seen = vec![false; n + 1];
        let mut dist = vec![i32::MAX; n + 1];
        loop {
            seen[j] = true;
            let r = row[j];
            let mut best = i32::MAX;
            let mut next = 0;
            for q in 1..=n {
                if seen[q] {
                    continue;
                }
                let cost = match (old.get(r - 1), new.get(q - 1)) {
                    (Some(x), Some(y)) => {
                        1000 * i32::from((x.teacher, x.ordinal) != (y.teacher, y.ordinal))
                            + 100 * i32::from(x.k / 16 != y.k / 16)
                            + 10 * i32::from(x.k % 16 != y.k % 16)
                    }
                    _ => 0,
                };
                let d = cost - u[r] - v[q];
                if d < dist[q] {
                    dist[q] = d;
                    prev[q] = j;
                }
                if dist[q] < best {
                    best = dist[q];
                    next = q;
                }
            }
            for q in 0..=n {
                if seen[q] {
                    u[row[q]] += best;
                    v[q] -= best;
                } else {
                    dist[q] -= best;
                }
            }
            j = next;
            if row[j] == 0 {
                break;
            }
        }
        while j != 0 {
            row[j] = row[prev[j]];
            j = prev[j];
        }
    }
    let mut matching = vec![0; n];
    for j in 1..=n {
        matching[row[j] - 1] = j - 1;
    }
    matching
}
#[derive(Debug)]
struct Change {
    title: String,
    before: Option<(usize, String)>,
    after: Option<(usize, String)>,
}
impl Change {
    fn kind(&self) -> &'static str {
        match (&self.before, &self.after) {
            (None, _) => "إضافة",
            (_, None) => "حذف",
            (Some((k, t)), Some((q, u))) if k != q && t != u => "نقل وتغيير المعلّم",
            (Some((k, _)), Some((q, _))) if k == q => "تغيير المعلّم",
            _ => "نقل",
        }
    }
}
#[derive(Default)]
pub(crate) struct Review {
    pub origin: String,
    rows: Vec<Change>,
    counts: [usize; 8],
    incomplete: bool,
    savable: bool,
    pub index: usize,
    pub deadline: Option<Instant>,
}
fn changes(before: &School, after: &School) -> Review {
    let mut groups = BTreeMap::<(&str, &str, &str), [Vec<Placement>; 2]>::new();
    for (side, a) in [before, after].into_iter().enumerate() {
        let mut names = BTreeMap::new();
        let ordinals = a
            .teachers
            .iter()
            .map(|t| {
                let count = names.entry(&t.name).or_insert(0usize);
                *count += 1;
                *count
            })
            .collect::<Vec<_>>();
        for l in &a.lessons {
            let key = (
                a.classes[l.c].stage.as_str(),
                a.classes[l.c].name.as_str(),
                a.subjects[l.s].name.as_str(),
            );
            groups.entry(key).or_default()[side].push(Placement {
                k: l.k,
                teacher: &a.teachers[l.t].name,
                ordinal: ordinals[l.t],
            });
        }
    }
    let mut out = Review::default();
    let mut teachers = BTreeSet::new();
    let mut sections = BTreeSet::new();
    let mut unchanged = before.lessons.len();
    for ((stage, class, subject), [mut old, mut new]) in groups {
        old.sort_unstable();
        new.sort_unstable();
        old.retain(|v| {
            if let Some(i) = new.iter().position(|b| b == v) {
                new.remove(i);
                false
            } else {
                true
            }
        });
        let place = |p: &Placement| {
            let teacher = if p.ordinal > 1 {
                ar(format!("{} ({})", p.teacher, p.ordinal))
            } else {
                p.teacher.to_owned()
            };
            (p.k, teacher)
        };
        for (i, j) in pairing(&old, &new).into_iter().enumerate() {
            let (a, b) = (old.get(i), new.get(j));
            match (a, b) {
                (Some(x), Some(y)) => {
                    out.counts[3] += usize::from(x.k != y.k);
                    out.counts[4] += usize::from((x.teacher, x.ordinal) != (y.teacher, y.ordinal));
                }
                (Some(_), None) => out.counts[6] += 1,
                (None, Some(_)) => out.counts[5] += 1,
                _ => continue,
            }
            unchanged -= usize::from(a.is_some());
            sections.insert((stage, class));
            for t in a.into_iter().chain(b) {
                teachers.insert((t.teacher, t.ordinal));
            }
            let title = if stage.is_empty() {
                format!("{class} · {subject}")
            } else {
                format!("{class} · {stage} · {subject}")
            };
            out.rows.push(Change {
                title,
                before: a.map(place),
                after: b.map(place),
            });
        }
    }
    out.rows
        .sort_by_key(|r| r.before.as_ref().or(r.after.as_ref()).map(|v| v.0));
    out.counts[0] = out.rows.len();
    out.counts[1] = sections.len();
    out.counts[2] = teachers.len();
    out.counts[7] = unchanged;
    out
}

// The candidate schools share the same input ids. Locks and generation order
// do not constitute different placements.
pub(crate) fn profiles(app: &App) -> Vec<Vec<usize>> {
    let mut unique = BTreeMap::new();
    let mut groups = Vec::<Vec<usize>>::new();
    for mode in [0, 2, 1] {
        if let Some((a, _)) = &app.alternatives[mode] {
            let mut key = a
                .lessons
                .iter()
                .map(|l| (l.c, l.s, l.k, l.t))
                .collect::<Vec<_>>();
            key.sort_unstable();
            let i = *unique.entry(key).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[i].push(mode);
        }
    }
    groups
}

fn change_card(b: &mut Board, y: &mut f32, row: &Change) {
    let side_by_side = b.w >= 550.;
    let h = if side_by_side { 144. } else { 234. };
    let top = *y;
    *y += h + 12.;
    if top + h <= 0. || top >= b.h {
        return;
    }
    b.card(R(14., top, b.w - 28., h));
    let kind = row.kind();
    let tag = if kind.chars().count() > 7 { 103. } else { 60. };
    b.rt(
        R(33. + tag, top + 8., b.w - tag - 62., 30.),
        &row.title,
        14.,
        b.ink,
        true,
    );
    let r = R(25., top + 10., tag, 26.);
    b.fill(r, 10., mix(b.surface, b.accent, 12));
    b.mid(r.pad(2.), kind, 11., b.accent, true);
    let width = if side_by_side {
        (b.w - 58.) * 0.5
    } else {
        b.w - 50.
    };
    for (i, (t, place, tone)) in [("قبل", &row.before, 0xb93650), ("بعد", &row.after, GREEN)]
        .into_iter()
        .enumerate()
    {
        let x = if side_by_side && i == 0 {
            b.w - 25. - width
        } else {
            25.
        };
        let ty = top + 47. + if side_by_side { 0. } else { 90. * i as f32 };
        let color = if b.dark { mix(tone, WHITE, 60) } else { tone };
        b.fill(R(x, ty, width, 83.), 12., mix(b.surface, color, 9));
        b.rt(R(x + 12., ty + 5., width - 24., 22.), t, 12., color, true);
        if let Some((k, teacher)) = place {
            b.rt(
                R(x + 12., ty + 28., width - 24., 24.),
                &format!("{} · الحصة {}", DAYS[k / 16], NUM[k % 16]),
                14.,
                b.ink,
                true,
            );
            b.rt(
                R(x + 12., ty + 52., width - 24., 24.),
                teacher,
                13.,
                b.ink,
                false,
            );
        } else {
            b.rt(
                R(x + 12., ty + 31., width - 24., 33.),
                "لا توجد حصة",
                13.,
                b.muted,
                false,
            );
        }
    }
}

const INTERVAL: Duration = Duration::from_millis(1800);

impl Native {
    pub(crate) fn prepare_review(&mut self) {
        let app = &self.app;
        let after = if app.modal == "changes" {
            app.candidate.as_ref()
        } else {
            app.modal
                .strip_prefix("compare:")
                .and_then(|x| x.parse::<usize>().ok())
                .and_then(|i| app.db.versions.get(i))
                .map(|v| &v.school)
        };
        self.review_data = after.map(|a| {
            let mut data = changes(app.a(), a);
            data.origin = app.modal.clone();
            data.incomplete = shortage(a) > 0;
            data.savable = app.modal == "changes" && app.page != "whatif" && !a.lessons.is_empty();
            data
        });
    }
    pub(crate) fn walk_command(&mut self, cmd: &str, now: Instant) {
        let Some(data) = &mut self.review_data else {
            return;
        };
        if data.rows.is_empty() || self.app.modal != "walk" {
            return;
        }
        let last = data.rows.len() - 1;
        let playing = data.deadline.take().is_some();
        match cmd {
            "play" if !playing && last > 0 => {
                if data.index == last {
                    data.index = 0;
                }
                data.deadline = Some(now + INTERVAL);
            }
            "prev" => data.index = data.index.saturating_sub(1),
            "next" => data.index = (data.index + 1).min(last),
            _ => return,
        }
        self.y = 0.;
    }
    #[cfg(any(test, target_os = "android"))]
    pub(crate) fn advance_walk(&mut self, now: Instant) -> bool {
        let Some(data) = self.review_data.as_mut() else {
            return false;
        };
        if self.app.modal != "walk" || !data.deadline.is_some_and(|d| d <= now) {
            return false;
        }
        data.index += 1;
        data.deadline = (data.index + 1 < data.rows.len()).then_some(now + INTERVAL);
        self.y = 0.;
        true
    }
    pub(crate) fn profile_cards(&self, b: &mut Board, y: &mut f32) {
        let app = &self.app;
        note(
            b,
            y,
            if app.page == "whatif" {
                "اختر حلًا لمعاينة التغييرات فقط."
            } else {
                "اختر الحل الأنسب. ستظهر معاينة التغييرات قبل الحفظ."
            },
        );
        for modes in profiles(app) {
            let mode = modes[0];
            let Some((a, _)) = &app.alternatives[mode] else {
                continue;
            };
            let ([gaps, worst, balance, spacing], spread, changed) =
                profile_metrics(a, app.search_source.as_ref().unwrap_or(app.a()));
            let title = modes
                .iter()
                .map(|&i| ["أقل تغييرات", "توازن المواد", "فراغات أقل"][i])
                .collect::<Vec<_>>()
                .join(" · ");
            let duplicate = modes.len() > 1;
            let full = shortage(a) == 0;
            let r = R(15., *y, b.w - 30., if duplicate { 204. } else { 178. });
            b.card(r);
            let tone = if full { GREEN } else { 0xbc5b0c };
            let subtitle = if full {
                "كامل"
            } else {
                "مسوّدة ناقصة"
            };
            let tx = |dy| R(32., r.1 + dy, r.2 - 34., 24.);
            b.rt(tx(10.), &title, 15., b.accent, true);
            let mut offset = 38.;
            if duplicate {
                b.rt(tx(offset), "نفس الجدول لهذه الأولويات", 12., b.muted, false);
                offset += 26.;
            }
            b.rt(
                tx(offset),
                &ar(format!(
                    "{subtitle} · {} حصة · تغيّرت {changed} حصة",
                    a.lessons.len()
                )),
                13.,
                if b.dark { mix(tone, WHITE, 59) } else { tone },
                true,
            );
            for (i, line) in [
                format!("فراغات المعلّمين {gaps} · أكثرها في يوم واحد {worst}"),
                format!("تفاوت حمل الصف {spread} · مؤشر الفصل {spacing}"),
                format!("مؤشر تكرار التوقيت {balance} · الأقل أفضل"),
            ]
            .into_iter()
            .enumerate()
            {
                b.rt(
                    tx(offset + 27. + 25. * i as f32),
                    &ar(line),
                    12.,
                    b.ink,
                    false,
                );
            }
            b.fill(R(32., r.1 + r.3 - 38., r.2 - 34., 1.), 0., b.edge);
            b.mid(
                R(32., r.1 + r.3 - 36., r.2 - 34., 31.),
                "معاينة الحل",
                13.,
                b.accent,
                true,
            );
            b.hit(r, format!("profile:{mode}"));
            *y += r.3 + 12.;
        }
    }
    pub(crate) fn review(&self, b: &mut Board, y: &mut f32) {
        let Some(data) = &self.review_data else {
            return;
        };
        let n = data.rows.len();
        if self.app.modal == "walk" {
            let Some(row) = data.rows.get(data.index) else {
                return;
            };
            let i = data.index + 1;
            label(b, y, &ar(format!("التغيير {i} من {n}")));
            let w = b.w - 36.;
            b.fill(R(18., *y, w, 6.), 3., b.edge);
            let done = w * i as f32 / n as f32;
            b.fill(R(b.w - 18. - done, *y, done, 6.), 3., b.main);
            *y += 24.;
            change_card(b, y, row);
            let width = (b.w - 48.) / 3.;
            for (j, (title, cmd, enabled)) in [
                ("السابق", "walk:prev", i > 1),
                (
                    if data.deadline.is_some() {
                        "إيقاف"
                    } else {
                        "عرض تلقائي"
                    },
                    "walk:play",
                    n > 1,
                ),
                ("التالي", "walk:next", i < n),
            ]
            .into_iter()
            .enumerate()
            {
                let r = R(b.w - 16. - width - (width + 8.) * j as f32, *y, width, 46.);
                if enabled {
                    b.btn(r, title, cmd, j == 1);
                } else {
                    b.fill(r, 13., b.edge);
                    b.mid(r, title, 13., b.muted, false);
                }
            }
            *y += 58.;
            button(b, y, "العودة للمقارنة", "back", false);
            return;
        }
        stats(
            b,
            *y,
            &[
                (n, "التغييرات"),
                (data.counts[1], "الشُّعب"),
                (data.counts[2], "المعلّمون"),
            ],
        );
        *y += 94.;
        let [_, _, _, moves, teachers, add, remove, same] = data.counts;
        note(b,y,&ar(format!("نقل {moves} · تغيير المعلّم {teachers} · إضافة {add} · حذف {remove} · دون تغيير {same}")));
        if n > 0 {
            button(b, y, "شاهد التغييرات", "open:walk", false);
        } else {
            note(b, y, "لا توجد تغييرات في مواضع الحصص أو المعلّمين.");
        }
        if data.savable {
            if self.app.relief.approved {
                label(b, y, "سيُطبّق التوزيع مع التغييرات التالية");
                for text in &self.app.relief.suggestions {
                    note(b, y, &ar(text));
                }
            }
            if data.incomplete {
                note(b, y, "تُحفظ المسوّدة في الأرشيف ويبقى الجدول الحالي نشطًا.");
            }
            button(
                b,
                y,
                if self.app.relief.approved {
                    "أوافق على التخفيف وتطبيق التوزيع"
                } else if data.incomplete {
                    "حفظ المتاح كمسوّدة ناقصة"
                } else {
                    "تطبيق التوزيع"
                },
                "apply",
                true,
            );
        } else {
            label(b, y, "للمعاينة فقط");
        }
        for row in &data.rows {
            change_card(b, y, row);
        }
    }
    pub(crate) fn notices(&self, b: &mut Board, y: &mut f32) {
        let a = self.app.a();
        let unplaced = shortage(a);
        let issues = conflicts(a, false);
        let blocks = preflight(a);
        if a.want() == 0 {
            note(
                b,
                y,
                "الحصص المطلوبة غير مكتملة. أدخل عدد حصص المواد لكل صف من إعداد الجدول.",
            );
            link(b, y, 8, a)
        } else if a.lessons.is_empty() {
            note(
                b,
                y,
                "لم يُنشأ جدول معتمد بعد. افتح التوزيع والحلول لإنشاء جدول ومراجعته.",
            );
            link(b, y, 16, a)
        } else if unplaced > 0 {
            note(
                b,
                y,
                &reports::ar(format!(
                    "{unplaced} حصة لم تُوزع بعد من أصل {} حصة مطلوبة.",
                    a.want()
                )),
            );
            link(b, y, 16, a)
        } else if blocks.is_empty() && issues.is_empty() {
            note(
                b,
                y,
                "لا توجد تنبيهات حرجة في الفحص الحالي. لم يرصد آخر فحص تعارضات مانعة أو حصصًا ناقصة.",
            )
        }
        for (title, items) in [("أخطاء مانعة", blocks), ("تحذيرات", issues)] {
            if !items.is_empty() {
                label(b, y, &format!("{title} · {}", reports::ar(items.len())));
                for s in &items {
                    note(b, y, s)
                }
            }
        }
        link(b, y, 9, a);
        button(b, y, "تحديث", "reload", false)
    }
}
impl Native {
    pub(crate) fn refresh_targets(&mut self) {
        self.targets.clear();
        self.lift_targets.clear();
        let Some((c, k)) = self.app.swap else { return };
        let a = self.app.a();
        let Some(src) = a.at(c, k).filter(|l| !l.lock) else {
            return;
        };
        // A single scratch school suffices. Restore the subject after each
        // trial: lifting even one period can affect its daily coverage rule.
        let mut trial = None;
        let sub = &a.subjects[src.s];
        for &day in &a.days {
            for period in 0..a.period_limit(c, day) {
                let pos = day * 16 + period;
                if pos == k {
                    continue;
                }
                if sub.forbidden(c, day, period) {
                    let tmp = trial.get_or_insert_with(|| a.clone());
                    if tmp.subjects[src.s].lift(c, day, period)
                        && checked_move(tmp, src, pos).is_ok()
                    {
                        self.lift_targets.push(pos);
                    }
                    tmp.subjects[src.s].clone_from(sub);
                } else if checked_move(a, src, pos).is_ok() {
                    self.targets.push(pos);
                }
            }
        }
    }
    pub(crate) fn alternatives(&self) -> Vec<Lesson> {
        let Some((c, k)) = self.app.swap else {
            return Vec::new();
        };
        let a = self.app.a();
        let Some(src) = a.at(c, k) else {
            return Vec::new();
        };
        let mut others = a
            .lessons
            .iter()
            .filter(|l| l.c == c && l.k != k && !l.lock)
            .copied()
            .filter(|l| {
                check_change(
                    a,
                    &[(c, k), (c, l.k)],
                    &[Lesson { k: l.k, ..src }, Lesson { k, ..*l }],
                )
                .is_ok()
            })
            .collect::<Vec<_>>();
        others.sort_by_key(|l| l.k);
        others
    }
    pub(crate) fn swap_error(&self, b: &mut Board, y: &mut f32) {
        note(b, y, &self.problem);
        note(b, y, "لم تتغير الحصص ولا التقرير.");
        let other = self.alternatives();
        if other.is_empty() {
            note(b, y, "لا توجد بدائل مباشرة آمنة. افتح صفحة الإصلاح الذكي.");
            link(b, y, 9, self.app.a())
        } else {
            label(b, y, "بدائل صالحة من الشعبة نفسها");
            for l in other.iter().take(5) {
                let sub = &self.app.a().subjects[l.s].name;
                button(
                    b,
                    y,
                    &format!("{} · {} · الحصة {}", sub, DAYS[l.k / 16], NUM[l.k % 16]),
                    format!("cell:{}:{}", l.c, l.k),
                    false,
                );
            }
        }
        button(b, y, "اختيار حصة أخرى", "retry", true);
        button(b, y, "إلغاء الاختيار", "clear-pair", false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_name_in_another_stage_is_a_different_class() {
        let mut before = School::sample();
        before.lessons.truncate(1);
        let mut after = before.clone();
        after.classes[0].stage = "المتوسطة".into();
        assert_eq!(changes(&before, &after).counts, [2, 2, 1, 0, 0, 1, 1, 0]);
    }
    #[test]
    fn one_moved_lesson_with_changed_teacher_counts_once() {
        let mut before = School::sample();
        before.lessons.truncate(2);
        let mut after = before.clone();
        after.lessons.reverse();
        assert!(changes(&before, &after).rows.is_empty());
        after.lessons[0].t = 8;
        after.lessons[0].k = 16 * 4 + 5;
        let report = changes(&before, &after);
        assert_eq!(report.rows.len(), 1);
        assert_eq!(report.counts, [1, 1, 2, 1, 1, 0, 0, 1]);
        after.lessons.clear();
        assert_eq!(changes(&before, &after).rows.len(), 2);
        assert_eq!(changes(&after, &before).rows.len(), 2);
    }
}
