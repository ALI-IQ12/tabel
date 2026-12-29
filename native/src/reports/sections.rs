//! A display permutation only. Stored school indices remain the source of
//! truth for requirements, restrictions, undo and lesson actions.
use super::*;
use crate::{review::normalize, stages::Stage};
use std::collections::BTreeMap;

fn section_key(label: &str) -> (usize, String) {
    let name = normalize(label);
    // Use the common school sequence أ ب ج د … and sort numbered sections numerically.
    let number = name
        .chars()
        .map(|x| match x {
            '٠'..='٩' => (b'0' + (x as u32 - 0x660) as u8) as char,
            _ => x,
        })
        .collect::<String>();
    (number.parse().unwrap_or(usize::MAX), name)
}
pub(crate) fn ordered(a: &School) -> Vec<usize> {
    let mut groups = a.grade_groups();
    groups.sort_by_key(|(name, ids)| {
        let stage = Stage::of(&a.classes[ids[0]]);
        (stage as usize, stage.slot(name).unwrap_or(usize::MAX))
    });
    let mut out = Vec::with_capacity(a.classes.len());
    for (_, mut ids) in groups {
        ids.sort_by_cached_key(|&i| section_key(grade(&a.classes[i].name).1));
        out.extend(ids);
    }
    out
}
pub(crate) fn can_split(a: &School, kind: &str) -> bool {
    if !matches!(kind, "library" | "all" | "needs" | "matrix" | "allocations") {
        return false;
    }
    let mut keys = a.classes.iter().map(|c| section_key(grade(&c.name).1));
    let Some(first) = keys.next() else {
        return false;
    };
    keys.any(|k| k != first)
}
pub fn build(a: &School, kind: &str, selected: usize, o: &Options) -> Vec<Page> {
    if !matches!(kind, "all" | "matrix" | "needs" | "allocations") {
        return super::build_grid(a, kind, selected, o);
    }
    let ids = ordered(a);
    let split = o.by_section && can_split(a, kind);
    if !split && ids.iter().copied().eq(0..ids.len()) {
        return super::build_grid(a, kind, selected, o);
    }
    let mut parts = BTreeMap::<_, Vec<usize>>::new();
    if split {
        for id in ids {
            parts
                .entry(section_key(grade(&a.classes[id].name).1))
                .or_default()
                .push(id);
        }
    } else {
        parts.insert(section_key(""), ids);
    }
    let mut pages = Vec::new();
    let mut opts = o.clone();
    if split {
        opts.template = false;
    }
    for ids in parts.into_values() {
        let mut reverse = vec![None; a.classes.len()];
        let mut view = School {
            classes: Vec::with_capacity(ids.len()),
            lessons: vec![],
            // Build a read-only projection. No solver or validation runs on it.
            ..a.clone()
        };
        for (pos, &id) in ids.iter().enumerate() {
            reverse[id] = Some(pos);
            view.classes.push(a.classes[id].clone());
        }
        view.lessons = a
            .lessons
            .iter()
            .filter_map(|l| {
                Some(Lesson {
                    c: reverse[l.c]?,
                    ..*l
                })
            })
            .collect();
        for mut page in super::build_grid(&view, kind, selected, &opts) {
            if split {
                let section = grade(&view.classes[0].name).1;
                let label = if section.is_empty() {
                    "بدون شعبة".to_owned()
                } else {
                    format!("الشعبة {section}")
                };
                page.heading += &format!(" · {label}");
                page.section = Some(label);
            }
            for cell in page.rows.iter_mut().flatten() {
                if let Some(l) = &mut cell.lesson {
                    l.c = ids[l.c];
                }
                if let Some((c, _)) = &mut cell.vacant {
                    *c = ids[*c];
                }
            }
            pages.push(page);
        }
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render::Fonts, Native};
    use std::collections::HashSet;
    fn school() -> School {
        let mut a = School::demo();
        for i in 0..6 {
            let mut c = a.classes[i].clone();
            c.name = c.name.replace(" / أ", " / ب");
            a.classes.push(c);
        }
        // Give every class a unique slot. Include empty cells for move targets.
        a.lessons = (0..12)
            .map(|c| Lesson {
                c,
                t: 0,
                s: 0,
                k: c / 6 * 16 + c % 6,
                lock: false,
            })
            .collect();
        a
    }
    fn ui(a: School) -> Native {
        Native::new(
            &serde_json::to_string(&Store {
                school: a,
                ..Default::default()
            })
            .unwrap(),
        )
    }
    #[test]
    fn six_models_keep_original_lesson_and_move_targets_in_both_orders() {
        let a = school();
        assert_eq!(ordered(&a), vec![0, 6, 1, 7, 2, 8, 3, 9, 4, 10, 5, 11]);
        for model in 1..=6 {
            for by_section in [false, true] {
                let opts = Options {
                    model,
                    by_section,
                    ..Default::default()
                };
                let pages = build(&a, "all", 0, &opts);
                let mut lessons = HashSet::new();
                for page in &pages {
                    for cell in page.rows.iter().flatten() {
                        if let Some(l) = cell.lesson {
                            assert!(a.lessons.contains(&l));
                            lessons.insert(l);
                        }
                        if let Some((c, k)) = cell.vacant {
                            assert!(!a.lessons.iter().any(|l| l.c == c && l.k == k));
                        }
                        if let Some(c) = cell.lesson.map(|l| l.c).or(cell.vacant.map(|v| v.0)) {
                            if by_section {
                                assert_eq!(
                                    page.section.as_deref(),
                                    Some(if c < 6 {
                                        "الشعبة أ"
                                    } else {
                                        "الشعبة ب"
                                    })
                                );
                            }
                        }
                    }
                }
                assert_eq!(lessons.len(), 12, "model {model}");
                let csv = String::from_utf8(csv(&pages)).unwrap();
                if by_section {
                    assert!(csv.contains("الشعبة أ") && csv.contains("الشعبة ب"))
                }
            }
        }
    }
    #[test]
    fn two_sections_fit_two_sheets_across_models_and_paper_sizes() {
        let a = school();
        for model in 1..=6 {
            for paper in 0..=2 {
                let opts = Options {
                    model,
                    paper,
                    by_section: true,
                    ..Default::default()
                };
                let pages = build(&a, "all", 0, &opts);
                let count = pages
                    .iter()
                    .map(|page| crate::document::split(page, &opts).len())
                    .sum::<usize>();
                assert_eq!(count, 2, "model {model}, paper {paper}");
            }
        }
    }
    #[test]
    fn print_choice_only_applies_to_output_and_preview() {
        let mut u = ui(school());
        let a = u.app.a().clone();
        u.dispatch("openfull");
        assert_eq!(u.displayed_pages().len(), 1);
        u.dispatch("open:output");
        u.dispatch("option:sections:1");
        u.dispatch("preview");
        assert_eq!(u.displayed_pages().len(), 2);
        u.dispatch("back");
        if !u.app.modal.is_empty() {
            u.dispatch("back")
        }
        assert_eq!(u.displayed_pages().len(), 1);
        assert_eq!(u.report().len(), 2);
        for kind in ["needs", "allocations", "matrix"] {
            assert_eq!(build(&a, kind, 0, &u.app.db.report).len(), 2)
        }
        assert_eq!(u.app.a(), &a);
    }
    #[test]
    fn grade_order_is_visual_only_in_the_two_editors() {
        let mut u = ui(school());
        let mut f = Fonts::default();
        u.dispatch("nav:matrix");
        u.render(&mut f, 390., 844., 1.);
        let col = |id| {
            u.hits
                .iter()
                .find(|(_, c)| *c == format!("edit:g{id}_0"))
                .unwrap()
                .0
                 .0
        };
        assert!(col(0) > col(6) && col(6) > col(1));
        let mut more = u
            .hits
            .iter()
            .find(|(_, c)| c.starts_with("matrix-x:"))
            .unwrap()
            .1
            .clone();
        u.dispatch(&more);
        u.render(&mut f, 390., 844., 1.);
        assert!(u.hits.iter().any(|(_, c)| c == "edit:g11_0"));
        u.dispatch("nav:limits");
        u.render(&mut f, 390., 844., 1.);
        let row = |id| {
            u.hits
                .iter()
                .find(|(_, c)| c.starts_with(&format!("counter:l{id}_0:1:")))
                .unwrap()
        };
        assert!(row(0).0 .1 < row(6).0 .1 && row(6).0 .1 < row(1).0 .1);
        more = row(6).1.clone();
        u.dispatch(&more);
        assert_eq!(crate::field(&u.form, "l6_0"), "7");
        assert_eq!(crate::field(&u.form, "l1_0"), "6");
    }
}
