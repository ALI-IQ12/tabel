//! One logical, right-to-left grid for the native preview and file formats.
use crate::model::*;
mod sections;
mod trial;
pub use sections::build;
pub(crate) use sections::{can_split, ordered};
use serde::{Deserialize, Serialize};
pub const TYPES: [(&str, &str); 7] = [
    ("all", "الجدول الكامل"),
    ("teacher", "جداول المعلمين"),
    ("class", "جداول الصفوف"),
    ("work", "النصاب الأسبوعي"),
    ("needs", "الحصص المطلوبة"),
    ("matrix", "النصاب لكل صف ومادة"),
    ("allocations", "نصاب المعلمين"),
];
pub const DAYS_BG: [u32; 7] = [
    0xe6f1df, 0xe4edf8, 0xfff1d9, 0xf2e6f6, 0xe2f2f2, 0xe5f5f2, 0xf0f0e6,
];
pub const MINISTRY: &str = "جمهورية العراق — وزارة التربية";
pub const FORMATS: [&str; 4] = ["PDF", "Word", "Excel", "CSV"];
pub const EXT: [&str; 4] = ["pdf", "docx", "xlsx", "csv"];
pub const PAPER: [&str; 3] = ["A4 أفقي", "A4 عمودي", "A3 أفقي"];
pub fn ar(n: impl ToString) -> String {
    n.to_string()
        .chars()
        .map(|c| {
            if c.is_ascii_digit() {
                char::from_u32(c as u32 - 48 + 1632).unwrap()
            } else {
                c
            }
        })
        .collect()
}
pub fn grade(n: &str) -> (&str, &str) {
    let (g, s) = n
        .split_once(" / ")
        .or_else(|| n.split_once(" · "))
        .unwrap_or((n, ""));
    (
        g.trim()
            .trim_start_matches("الصف ")
            .trim_end_matches(" الابتدائي")
            .trim(),
        s.trim(),
    )
}
pub fn title(n: &str) -> String {
    let (g, s) = grade(n);
    let mut t = if g.is_empty() {
        String::new()
    } else {
        format!("الصف {g}")
    };
    if !s.is_empty() {
        if !t.is_empty() {
            t += " / "
        }
        t += s;
    }
    t
}
pub(crate) fn subject_kind(name: &str) -> Option<usize> {
    let norm = name.replace(['إ', 'أ', 'آ'], "ا");
    [
        "رياضيات",
        "عربية",
        "علوم",
        "انجليزية",
        "اسلامية",
        "فنية",
        "رياضية",
    ]
    .iter()
    .position(|t| norm.contains(t))
}
/// Shared screen and individual-report palette. Other templates keep their
/// original swatches, including all six whole-school export layouts.
pub(crate) fn lesson_palette(id: usize, name: &str, class: Option<usize>) -> (u32, u32) {
    const PAIRS: [(u32, u32); 10] = [
        (0x304f79, 0xe7eef7),
        (0x195e51, 0xe2f1eb),
        (0x864922, 0xfae9dc),
        (0x5b4878, 0xede8f7),
        (0x863b51, 0xf7e7ea),
        (0x764c61, 0xf3e8ef),
        (0x245f6d, 0xe0eff1),
        (0x76591e, 0xf7efd9),
        (0x475e39, 0xe9efdf),
        (0x3f5066, 0xe7ebf1),
    ];
    if let Some(c) = class {
        return PAIRS[[1, 0, 2, 3, 8, 6, 7, 4, 9, 5][c % PAIRS.len()]];
    }
    let k = match subject_kind(name) {
        Some(k) => k,
        None if name.contains("اجتماع") => 7,
        None if name.contains("حاسوب") => 8,
        None => id % PAIRS.len(),
    };
    PAIRS[k]
}

pub fn tint(s: usize, n: &str) -> u32 {
    if let Some(i) = subject_kind(n) {
        return [
            0xe4d9fa, 0xf9dfcb, 0xd7edce, 0xdce6fa, 0xf7ebc5, 0xf5dce7, 0xd2ebeb,
        ][i];
    }
    [
        0xfcf4e9, 0xedf5fe, 0xf4effb, 0xeaf6f1, 0xeaf6f9, 0xfcf1eb, 0xfceff6, 0xf4f8e8, 0xeef1ff,
        0xf1f3f7, 0xfbeffa, 0xedf3f7,
    ][s % 12]
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub number: String,
    pub date: String,
    pub manager: String,
    pub template: bool,
    #[serde(default)]
    pub by_section: bool,
    pub model: usize,
    pub weeks: usize,
    pub paper: usize,
    pub format: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            number: "1".into(),
            date: String::new(),
            manager: String::new(),
            template: true,
            by_section: false,
            model: 1,
            weeks: 1,
            paper: 2,
            format: 0,
        }
    }
}
impl Options {
    pub fn size(&self) -> (f32, f32) {
        match self.paper {
            1 => (595.276, 841.89),
            2 => (1190.55, 841.89),
            _ => (841.89, 595.276),
        }
    }
    pub fn date_at(&self, index: usize) -> String {
        if index == 0 {
            return self.date.clone();
        }
        if index > 520_000 {
            return String::new();
        }
        crate::calendar::Date::parse(&self.date)
            .map(|date| date.shift(7 * index as i32).stamp())
            .unwrap_or_default()
    }
}
#[derive(Clone, Default, Debug)]
pub struct Cell {
    pub text: String,
    pub bg: Option<u32>,
    pub fg: Option<u32>,
    pub lesson: Option<Lesson>,
    // A vacant cell still has a section and slot. Padding and headings do not.
    pub(crate) vacant: Option<(usize, usize)>,
}
impl Cell {
    pub fn label(s: impl ToString) -> Self {
        Self {
            text: s.to_string(),
            ..Self::default()
        }
    }
    fn slot(a: &School, c: usize, k: usize, l: Option<Lesson>, kind: usize) -> Self {
        let mut cell = Self::lesson(a, l, kind);
        if l.is_none() && c < a.classes.len() && k % 16 < a.period_limit(c, k / 16) {
            cell.vacant = Some((c, k));
        }
        cell
    }
    pub(crate) fn touch_action(&self) -> Option<String> {
        if let Some(l) = self.lesson {
            Some(format!("cell:{}:{}", l.c, l.k))
        } else {
            self.vacant.map(|(c, k)| format!("vacant:{c}:{k}"))
        }
    }
    fn lesson(a: &School, l: Option<Lesson>, kind: usize) -> Self {
        let Some(l) = l else {
            return Self::label(if kind < 2 { "" } else { "—" });
        };
        let subject = &a.subjects[l.s].name;
        let detail = if kind == 3 {
            title(&a.classes[l.c].name)
        } else {
            a.teachers[l.t].name.clone()
        };
        Self {
            text: match kind {
                0 => subject.clone(),
                1 => detail,
                _ => format!("{subject}\n{detail}"),
            },
            bg: if kind >= 2 {
                Some(a.subjects[l.s].tint.unwrap_or_else(|| tint(l.s, subject)))
            } else {
                None
            },
            fg: None,
            lesson: Some(l),
            vacant: None,
        }
    }
}
pub type Row = Vec<Cell>;
fn labels<const N: usize>(v: [&str; N]) -> Row {
    v.map(Cell::label).into()
}
#[derive(Clone, Default)]
pub struct Page {
    pub kind: String,
    pub section: Option<String>,
    pub heading: String,
    pub school: String,
    pub details: String,
    pub footer: String,
    pub rows: Vec<Row>,
    pub model: usize,
    pub individual: bool,
    pub week: usize,
    pub starts: Vec<usize>,
    pub daycolors: Vec<Option<u32>>,
}
impl Page {
    pub fn trial(&self) -> bool {
        matches!(self.model, 4..=6)
    }
    pub fn header_rows(&self) -> usize {
        if matches!(self.model, 1 | 4) {
            2
        } else {
            1
        }
    }
    pub fn list(&self) -> bool {
        self.model == 0
    }
    pub fn total(&self) -> usize {
        match self.kind.as_str() {
            "needs" => 3,
            "work" => 1,
            _ => self.rows[0].len() - 1,
        }
    }
    pub fn colors(&self, r: usize, c: usize) -> (u32, u32) {
        if self.trial() {
            if r == 0 {
                return (0x5145c6, 0xffffff);
            }
            if r < self.header_rows() || c < 2 {
                return (0xeeeefe, 0x35327c);
            }
            let cell = &self.rows[r][c];
            return (cell.bg.unwrap_or(0xffffff), cell.fg.unwrap_or(0x263250));
        }
        let value = &self.rows[r][c].text;
        let n = value.parse::<i64>().unwrap_or(0);
        let head = r == 0;
        let last = r + 1 == self.rows.len();
        let navy = 0x212554;
        let teal = 0x08736a;
        if self.list() {
            let accent = c
                == match self.kind.as_str() {
                    "work" => 2,
                    "needs" => 4,
                    _ => self.rows[0].len() - 1,
                };
            let left = matches!((self.kind.as_str(), c), ("work", 3) | ("needs", 5));
            if self.kind == "allocations" && (head || last) {
                if head {
                    return (if accent { 0x456562 } else { 0x445671 }, 0xffffff);
                }
                return (if accent { 0xe0edea } else { 0xe7edf4 }, 0x23364a);
            }
            if head || last {
                return (
                    if accent {
                        teal
                    } else if head {
                        0x5146ce
                    } else {
                        navy
                    },
                    0xffffff,
                );
            }
            if self.kind == "allocations" {
                let hue = self.daycolors[r].unwrap_or(navy);
                let tint = if c == 0 || accent {
                    15
                } else if c == 2 || c >= 3 && n > 0 {
                    12
                } else {
                    6
                };
                return (
                    crate::pages::mix(0xffffff, hue, tint),
                    crate::pages::mix(hue, 0x172437, 70),
                );
            }
            if accent {
                return (0xe2f7f2, teal);
            }
            if (left && n < 0) || (self.kind == "work" && c == 4 && n > 0) {
                return (0xffe4e3, 0xb62938);
            }
            if left && n > 0 {
                return (0xfff2d6, 0x885000);
            }
            return (
                if c == 0 {
                    0xeeedff
                } else if r % 2 == 0 {
                    0xf5f7fc
                } else {
                    0xffffff
                },
                if value == "0" { 0x636d87 } else { navy },
            );
        }
        if head || self.model == 1 && r == 1 {
            return if self.model == 1 {
                (0xffffff, 0x151515)
            } else {
                (0x5146ce, 0xffffff)
            };
        }
        (
            if self.model == 3 {
                self.rows[r][c]
                    .bg
                    .unwrap_or(if c == 0 || (!self.individual && c == 1) {
                        0xf0efff
                    } else {
                        0xffffff
                    })
            } else {
                self.daycolors[r].unwrap_or(0xffffff)
            },
            0x192239,
        )
    }
    pub fn csv_cells(&self) -> Vec<Vec<String>> {
        self.rows
            .iter()
            .map(|r| r.iter().map(|c| c.text.clone()).collect())
            .collect()
    }
}
pub fn csv(pages: &[Page]) -> Vec<u8> {
    if pages.first().is_some_and(|p| p.section.is_some()) {
        let mut out = String::from("\u{feff}");
        for group in pages.chunk_by(|a, b| a.section == b.section) {
            let mut block = group.to_vec();
            for page in &mut block {
                page.section = None
            }
            if out.len() > 3 {
                out += "\r\n"
            }
            out += &format!(
                "\"{}\"\r\n",
                group[0]
                    .section
                    .as_deref()
                    .unwrap_or_default()
                    .replace('"', "\"\"")
            );
            out += String::from_utf8_lossy(&csv(&block)).trim_start_matches('\u{feff}');
        }
        return out.into_bytes();
    }
    if pages.first().is_some_and(Page::trial) {
        return csv(&[trial::flat(pages)]);
    }
    let mut out = String::from("\u{feff}");
    for (i, row) in pages.iter().flat_map(|p| &p.rows).enumerate() {
        if i != 0 {
            out += "\r\n"
        }
        for (c, cell) in row.iter().enumerate() {
            if c > 0 {
                out.push(',')
            }
            out.push('"');
            out += &cell.text.replace('"', "\"\"");
            out.push('"')
        }
    }
    out.into_bytes()
}
pub fn names(a: &School) -> Vec<usize> {
    let mut s = (0..a.subjects.len()).collect::<Vec<_>>();
    s.sort_by_key(|&i| &a.subjects[i].name);
    s
}
pub fn people(a: &School) -> Vec<usize> {
    let mut s = (0..a.teachers.len()).collect::<Vec<_>>();
    s.sort_by_key(|&i| &a.teachers[i].name);
    s
}
// Coordinate neighbouring blocks, with a small change in tone for later
// groups. The screen and the printable documents share these accents.
fn teacher_hue(i: usize) -> u32 {
    const BASE: [u32; 12] = [
        0x4676a3, 0x528672, 0x76729f, 0xab8254, 0x44828a, 0x9c6878, 0x667ca1, 0x788654, 0x9d735e,
        0x5a887e, 0x856b91, 0x567b91,
    ];
    let index = i % BASE.len();
    let cycle = i / BASE.len();
    let seed = BASE[index];
    if cycle == 0 {
        return seed;
    }
    let second = BASE[(index + 1 + cycle % (BASE.len() - 1)) % BASE.len()];
    crate::pages::mix(seed, second, 14 + ((cycle * 11) % 39) as u32)
}
fn lists(a: &School, kind: &str) -> Page {
    let mut p = Page {
        school: a.name.clone(),
        kind: kind.into(),
        ..Page::default()
    };
    let r = &mut p.rows;
    match kind {
        "allocations" => {
            p.heading = "نصاب المعلمين".into();
            let mut head = labels(["اسم المعلم", "المادة", "النصاب"]);
            let mut amounts =
                vec![std::collections::BTreeMap::<usize, Vec<usize>>::new(); a.teachers.len()];
            let n = a.classes.len();
            let class_names: Vec<_> = a
                .classes
                .iter()
                .enumerate()
                .map(|(i, cl)| {
                    let (g, section) = grade(&cl.name);
                    let mut short = a.grade_label(i);
                    if !section.is_empty()
                        && (section != "أ"
                            || a.classes.iter().any(|other| {
                                other.stage == cl.stage
                                    && other.name != cl.name
                                    && grade(&other.name).0 == g
                            }))
                    {
                        short.push_str(" / ");
                        short.push_str(section);
                    }
                    short
                })
                .collect();
            head.extend(class_names.iter().map(Cell::label));
            head.push(Cell::label("مجموع حصص المعلم"));
            r.push(head);
            let mut totals = vec![0usize; n];
            for l in &a.lessons {
                amounts[l.t].entry(l.s).or_insert_with(|| vec![0; n])[l.c] += 1;
                totals[l.c] += 1;
            }
            for t in people(a) {
                let teacher = &a.teachers[t];
                let rows = &mut amounts[t];
                for &s in &teacher.subjects {
                    rows.entry(s).or_insert_with(|| vec![0; n]);
                }
                if rows.is_empty() {
                    rows.insert(usize::MAX, vec![0; n]);
                }
                let sum: usize = rows.values().flatten().sum();
                // Each teacher/subject pair is a single horizontal series.
                for (line, (&s, counts)) in rows.iter().enumerate() {
                    let mut row = vec![Cell::default(); n + 4];
                    if line == 0 {
                        row[0] = Cell::label(&teacher.name);
                        row[2] = Cell::label(teacher.load);
                        row[n + 3] = Cell::label(sum);
                    }
                    row[1] = Cell::label(
                        a.subjects
                            .get(s)
                            .map_or("غير محدّدة", |subject| subject.name.as_str()),
                    );
                    for (c, &v) in counts.iter().enumerate() {
                        if v > 0 {
                            row[3 + c] = Cell::label(v);
                        }
                    }
                    r.push(row);
                }
            }
            let mut total = vec![
                Cell::label("المجموع"),
                Cell::default(),
                Cell::label(a.teachers.iter().map(|t| t.load).sum::<usize>()),
            ];
            total.extend(totals.into_iter().map(Cell::label));
            total.push(Cell::label(a.lessons.len()));
            r.push(total)
        }
        "work" => {
            p.heading = "النصاب الأسبوعي للمعلمين".into();
            r.push(labels([
                "المعلم",
                "النصاب",
                "الموزع",
                "المتبقي",
                "الزيادة",
                "أيام التدريس",
                "الفجوات",
            ]));
            let mut totals = [0; 6];
            // Count entries, but count each occupied period once for gaps.
            let mut loads = vec![(0usize, [0u16; 7]); a.teachers.len()];
            for l in &a.lessons {
                loads[l.t].0 += 1;
                loads[l.t].1[l.k / 16] |= 1 << (l.k % 16);
            }
            for t in people(a) {
                let teacher = &a.teachers[t];
                let (n, busy) = loads[t];
                let days = busy.iter().filter(|&&m| m != 0).count();
                let gaps = busy
                    .iter()
                    .filter(|&&m| m != 0)
                    .map(|m| {
                        (u16::BITS - m.leading_zeros() - m.trailing_zeros() - m.count_ones())
                            as usize
                    })
                    .sum::<usize>();
                let u = teacher.load;
                let mut v = vec![Cell::label(&teacher.name)];
                for (j, n) in [u, n, u.saturating_sub(n), n.saturating_sub(u), days, gaps]
                    .into_iter()
                    .enumerate()
                {
                    totals[j] += n;
                    v.push(Cell::label(n))
                }
                r.push(v)
            }
            let mut total = vec![Cell::label("المجموع")];
            total.extend(totals.map(Cell::label));
            total[5] = Cell::label("–");
            r.push(total)
        }
        "needs" => {
            p.heading = "الحصص المطلوبة".into();
            r.push(labels([
                "الصف",
                "الشعبة",
                "المادة",
                "المطلوب",
                "الموزع",
                "المتبقي",
            ]));
            let mut sums = [0; 3];
            let ids = names(a);
            let mut counts = vec![vec![0usize; a.subjects.len()]; a.classes.len()];
            for l in &a.lessons {
                counts[l.c][l.s] += 1;
            }
            for (c, cl) in a.classes.iter().enumerate() {
                let (g, section) = cl
                    .name
                    .split_once(" / ")
                    .or_else(|| cl.name.split_once(" · "))
                    .unwrap_or((&cl.name, ""));
                for &s in &ids {
                    let target = cl.goals[s];
                    let actual = counts[c][s];
                    if target == 0 && actual == 0 {
                        continue;
                    }
                    let mut line = labels([g, section, &a.subjects[s].name]);
                    line.extend([
                        Cell::label(target),
                        Cell::label(actual),
                        Cell::label(target as i64 - actual as i64),
                    ]);
                    r.push(line);
                    sums[0] += target;
                    sums[1] += actual;
                    sums[2] += target.saturating_sub(actual)
                }
            }
            let mut line = labels(["المجموع", "", ""]);
            line.extend(sums.map(Cell::label));
            r.push(line)
        }
        _ => {
            p.heading = "النصاب لكل صف ومادة".into();
            let grades = a.classes.iter().map(|c| grade(&c.name)).collect::<Vec<_>>();
            let mut hdr = labels(["المادة"]);
            for &(name, section) in &grades {
                hdr.push(Cell::label(if name.is_empty() {
                    section.into()
                } else if grades.iter().filter(|x| x.0 == name).count() > 1 {
                    format!("{name} / {section}")
                } else {
                    name.to_owned()
                }))
            }
            hdr.push(Cell::label("المجموع"));
            r.push(hdr);
            for s in names(a) {
                let mut row = vec![Cell::label(&a.subjects[s].name)];
                let mut n = 0;
                for c in &a.classes {
                    row.push(Cell::label(c.goals[s]));
                    n += c.goals[s]
                }
                row.push(Cell::label(n));
                r.push(row)
            }
            let mut total = labels(["المجموع"]);
            total.extend(
                a.classes
                    .iter()
                    .map(|c| Cell::label(c.goals.iter().sum::<usize>())),
            );
            total.push(Cell::label(a.want()));
            r.push(total);
        }
    }
    p.daycolors = vec![None; r.len()];
    if kind == "allocations" {
        let mut i = 0;
        let mut color = None;
        for (j, row) in r.iter().enumerate().take(r.len() - 1).skip(1) {
            if !row[0].text.is_empty() {
                color = Some(teacher_hue(i));
                i += 1;
            }
            p.daycolors[j] = color;
        }
    }
    if kind == "work" {
        for i in 1..r.len() - 1 {
            p.daycolors[i] = Some(
                DAYS_BG[if r[i][4].text != "0" {
                    4
                } else if r[i][3].text != "0" {
                    2
                } else {
                    1
                }],
            );
        }
    }
    p
}
fn period(a: &School, index: usize) -> Cell {
    let (s, e) = a.time(index);
    let stamp = |n: usize| format!("{:02}:{:02}", n / 60, n % 60);
    Cell::label(ar(format!("{}\n{} – {}", index + 1, stamp(s), stamp(e))))
}
fn build_grid(a: &School, kind: &str, selected: usize, o: &Options) -> Vec<Page> {
    if !matches!(kind, "class" | "teacher" | "all") {
        return vec![lists(a, kind)];
    }
    if kind == "all" && matches!(o.model, 4..=6) {
        return trial::pages(a, o);
    }
    let individual = kind != "all";
    let model = if individual { 3 } else { o.model.clamp(1, 3) };
    let weeks = if model == 3 && !individual {
        o.weeks.clamp(1, 4)
    } else {
        1
    };
    let mut pages = Vec::new();
    // The reference template includes blank padding classes. Index only real
    // classes once, regardless of the number of groups or repeated weeks.
    let mut cells = Vec::new();
    if !individual {
        cells.resize(a.classes.len(), [None; 7 * 16]);
        for l in &a.lessons {
            cells[l.c][l.k] = Some(l);
        }
    }
    let groups = if model == 3 {
        1
    } else {
        a.classes.len().max(1).div_ceil(12)
    };
    for week in 0..weeks {
        for group in 0..groups {
            let lo = group * 12;
            let hi = if model == 3 {
                a.classes.len()
            } else {
                (lo + 12).min(a.classes.len())
            };
            let cols = if model == 1 && o.template {
                12
            } else {
                (hi - lo).max(1)
            };
            let mut page = Page {
                kind: kind.into(),
                model,
                individual,
                ..Page::default()
            };
            page.heading = match kind {
                "teacher" => format!(
                    "الجدول الأسبوعي للمعلم — {}",
                    a.teachers.get(selected).map_or("", |t| &t.name)
                ),
                "class" => a.classes.get(selected).map_or(
                    "الجدول الأسبوعي للصف / الشعبة".into(),
                    |c| format!("الجدول الأسبوعي — {}", title(&c.name)),
                ),
                _ => "الجدول الأسبوعي العام لجميع الصفوف والشعب".into(),
            };
            if weeks > 1 {
                page.heading +=
                    &format!(" · الأسبوع {}", ["الأول", "الثاني", "الثالث", "الرابع"][week])
            }
            page.school = a.name.clone();
            if !a.year.is_empty() {
                page.school += &format!(" — العام الدراسي {}", ar(&a.year))
            }
            let mut details = vec![];
            let date = o.date_at(week);
            if !o.number.is_empty() && o.number != "1" {
                details.push(format!("العدد {}", ar(&o.number)))
            }
            if !date.is_empty() {
                details.push(format!("اعتبارًا من {}", ar(date)))
            }
            page.details = details.join(" — ");
            page.footer = "إدارة المدرسة".into();
            if !o.manager.is_empty() {
                page.footer += &format!(" — {}", o.manager)
            }
            if model == 1 {
                page.heading = format!("جدول الدروس الاسبوعي رقم ({})", ar(&o.number));
                page.school = format!("إدارة مدرسة: {}", a.name.trim_start_matches("مدرسة "));
                page.details = format!("يعمل بموجبه اعتباراً من تاريخ {}", o.date);
                page.footer = format!("مدير المدرسة: {}", o.manager)
            }
            if individual {
                let mut header = labels(["الحصة / الوقت"]);
                header.extend(a.days.iter().map(|&d| Cell::label(DAYS[d])));
                page.rows.push(header);
                for p in 0..a.periods {
                    let mut row = vec![period(a, p)];
                    for &d in &a.days {
                        let k = d * 16 + p;
                        let lessons = a.lessons.iter().filter(|l| {
                            l.k == k
                                && if kind == "teacher" {
                                    l.t == selected
                                } else {
                                    l.c == selected
                                }
                        });
                        let mut cell = Cell::label("—");
                        for &l in lessons {
                            let mut x =
                                Cell::lesson(a, Some(l), if kind == "teacher" { 3 } else { 2 });
                            let subject = &a.subjects[l.s];
                            if subject.tint.is_none() {
                                let (fg, bg) = lesson_palette(
                                    l.s,
                                    &subject.name,
                                    (kind == "teacher").then_some(l.c),
                                );
                                x.bg = Some(bg);
                                x.fg = Some(fg);
                            }
                            if cell.lesson.is_none() {
                                cell = x
                            } else {
                                cell.text.push('\n');
                                cell.text += &x.text
                            }
                        }
                        row.push(cell)
                    }
                    page.rows.push(row)
                }
                page.daycolors = vec![None; page.rows.len()];
            } else {
                let mut header = labels([
                    "اليوم",
                    if model == 1 {
                        "الدرس"
                    } else {
                        "الحصة / الوقت"
                    },
                ]);
                let mut second = labels(["", ""]);
                for i in 0..cols {
                    header.push(Cell::label(
                        a.classes
                            .get(lo + i)
                            .map_or(String::new(), |c| title(&c.name)),
                    ));
                    if model == 1 {
                        header.push(Cell::default());
                        second.extend(labels(["المادة", "المعلم"]))
                    }
                }
                page.rows.push(header);
                if model == 1 {
                    page.rows.push(second)
                }
                page.daycolors.resize(page.rows.len(), None);
                for (index, &d) in a.days.iter().enumerate() {
                    // Legacy reports can represent longer days than the
                    // seven-slot editor. For ordinary school days honour the
                    // same grade-specific limits as the planner.
                    let normal = (lo..hi)
                        .map(|c| {
                            if a.periods > 7 {
                                a.classes[c].limits[d]
                            } else {
                                a.configured_limit(c, d)
                            }
                        })
                        .max()
                        .unwrap_or(0);
                    let used = a
                        .lessons
                        .iter()
                        .filter(|l| l.k / 16 == d && (lo..hi).contains(&l.c))
                        .map(|l| l.k % 16 + 1)
                        .max()
                        .unwrap_or(0);
                    let periods = used.max(a.periods.min(if normal == 0 { 6 } else { normal }));
                    page.starts.push(page.rows.len());
                    for p in 0..periods {
                        let mut row = labels([if model == 2 && p != 0 { "" } else { DAYS[d] }]);
                        row.push(if model == 1 {
                            Cell::label(ar(p + 1))
                        } else {
                            period(a, p)
                        });
                        for c in lo..lo + cols {
                            let l = cells.get(c).and_then(|row| row[d * 16 + p]).copied();
                            if model == 1 {
                                row.push(Cell::slot(a, c, d * 16 + p, l, 0));
                                row.push(Cell::slot(a, c, d * 16 + p, l, 1))
                            } else {
                                row.push(Cell::slot(a, c, d * 16 + p, l, 2))
                            }
                        }
                        page.rows.push(row);
                        page.daycolors.push(Some(DAYS_BG[index]));
                    }
                }
            }
            pages.push(page)
        }
    }
    pages
}
