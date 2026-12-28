//! Keep the three trial layouts independent from the original print templates.
//! The stored numbers 1..3 already have a meaning in backups.
use super::*;
use std::collections::HashMap;
pub fn pages(a: &School, opt: &Options) -> Vec<Page> {
    let pair = opt.model == 4;
    let transpose = opt.model == 6;
    let weeks = if transpose { opt.weeks.clamp(1, 4) } else { 1 };
    let cols = if transpose {
        a.periods
    } else {
        a.classes.len()
    };
    let rows = if transpose {
        a.classes.len()
    } else {
        a.periods
    };
    let group = if pair { 6 } else { 8 };
    let mut out = Vec::new();
    let lookup: HashMap<_, _> = a.lessons.iter().map(|&l| ((l.c, l.k), l)).collect();
    for week in 0..weeks {
        for start in (0..cols.max(1)).step_by(group) {
            let end = cols.min(start + group);
            let mut p = Page {
                kind: "all".into(),
                model: opt.model,
                week,
                school: a.name.clone(),
                heading: [
                    "الجدول الكامل · المادة والمعلّم",
                    "الجدول الكامل · حسب الحصة",
                    "الجدول الكامل · حسب الشعبة",
                ][opt.model - 4]
                    .into(),
                footer: "إدارة المدرسة".into(),
                ..Page::default()
            };
            if !a.year.is_empty() {
                p.school += &format!(" — {}", ar(&a.year));
            }
            if weeks > 1 {
                p.heading += &format!(" · الأسبوع {}", ar(week + 1));
            }
            if cols > group {
                p.heading += &format!(" · {}–{}", ar(start + 1), ar(end));
            }
            if !opt.manager.is_empty() {
                p.footer += &format!(" — {}", opt.manager);
            }
            let mut details = vec![];
            if !opt.number.is_empty() && opt.number != "1" {
                details.push(format!("العدد {}", ar(&opt.number)));
            }
            let date = opt.date_at(week);
            if !date.is_empty() {
                details.push(format!("اعتبارًا من {}", ar(date)));
            }
            p.details = details.join(" · ");
            let mut title = labels([
                "اليوم",
                if transpose {
                    "الشعبة"
                } else {
                    "الحصة"
                },
            ]);
            let mut subtitle = labels(["", ""]);
            for index in start..end {
                title.push(Cell::label(if transpose {
                    NUM[index]
                } else {
                    &a.classes[index].name
                }));
                if pair {
                    title.push(Cell::default());
                    subtitle.extend(labels(["المادة", "المعلّم"]));
                }
            }
            p.rows.push(title);
            if pair {
                p.rows.push(subtitle)
            }
            for &day in &a.days {
                p.starts.push(p.rows.len());
                for row in 0..rows {
                    let mut line = labels([
                        DAYS[day],
                        if transpose {
                            &a.classes[row].name
                        } else {
                            NUM[row]
                        },
                    ]);
                    for index in start..end {
                        let (c, k) = if transpose {
                            (row, index)
                        } else {
                            (index, row)
                        };
                        let lesson = lookup.get(&(c, day * 16 + k)).copied();
                        let mut cell =
                            Cell::slot(a, c, day * 16 + k, lesson, if pair { 0 } else { 2 });
                        if let Some(l) = lesson {
                            let (fg, bg) =
                                crate::pages::lesson_colors(&a.subjects[l.s], 0xffffff, false);
                            cell.bg = Some(bg);
                            cell.fg = Some(fg);
                        } else {
                            cell.text = "—".into();
                        }
                        line.push(cell);
                        if pair {
                            line.push(Cell::slot(a, c, day * 16 + k, lesson, 1))
                        }
                    }
                    p.rows.push(line)
                }
            }
            p.daycolors.resize(p.rows.len(), None);
            out.push(p);
        }
    }
    out
}

// A CSV is one logical grid. Reunite print sections horizontally and put
// repeated weeks underneath one header so importers see a rectangular dataset.
pub fn flat(pages: &[Page]) -> Page {
    let mut out = Page::default();
    let weeks = pages.last().unwrap().week + 1;
    let first = &pages[0];
    let mut title = first.rows[0][..2].to_vec();
    if weeks > 1 {
        title.insert(0, Cell::label("الأسبوع"));
    }
    for p in pages.iter().take_while(|p| p.week == 0) {
        for c in 2..p.rows[0].len() {
            title.push(if p.model == 4 {
                Cell::label(format!(
                    "{} · {}",
                    p.rows[0][c - c % 2].text,
                    p.rows[1][c].text
                ))
            } else {
                p.rows[0][c].clone()
            });
        }
    }
    out.rows.push(title);
    for sections in pages.chunk_by(|a, b| a.week == b.week) {
        let p = &sections[0];
        for r in p.header_rows()..p.rows.len() {
            let mut row = p.rows[r][..2].to_vec();
            if weeks > 1 {
                row.insert(0, Cell::label(p.week + 1));
            }
            for part in sections {
                row.extend_from_slice(&part.rows[r][2..]);
            }
            out.rows.push(row)
        }
    }
    out
}
