//! The PDF and on-device preview use the same page geometry and shaped glyphs.
//! Store each distinct outline once so zooming or printing preserves sharp edges.
use crate::{render::*, reports::*};
use flate2::{write::ZlibEncoder, Compression};
use std::{collections::BTreeMap, fmt::Write as _, io::Write as _};
use tiny_skia::{Path, PathSegment as S};

#[derive(Default)]
pub struct Canvas {
    body: String,
    ids: BTreeMap<(usize, u16, String), usize>,
    glyphs: Vec<Glyph>,
}
struct Glyph {
    outline: String,
    width: f32,
    unicode: String,
}

fn outline(p: &Path) -> String {
    let mut s = String::new();
    let (mut x, mut y) = (0., 0.);
    for step in p.segments() {
        match step {
            S::MoveTo(v) | S::LineTo(v) => {
                let op = if matches!(step, S::MoveTo(_)) {
                    "m"
                } else {
                    "l"
                };
                let _ = write!(s, "{:.3} {:.3} {op} ", v.x, v.y);
                x = v.x;
                y = v.y
            }
            S::QuadTo(q, v) => {
                let _ = write!(
                    s,
                    "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c ",
                    (x + 2. * q.x) / 3.,
                    (y + 2. * q.y) / 3.,
                    (v.x + 2. * q.x) / 3.,
                    (v.y + 2. * q.y) / 3.,
                    v.x,
                    v.y
                );
                x = v.x;
                y = v.y
            }
            S::CubicTo(a, b, v) => {
                let _ = write!(s, "{} {} {} {} {} {} c ", a.x, a.y, b.x, b.y, v.x, v.y);
                x = v.x;
                y = v.y
            }
            S::Close => s += "h ",
        }
    }
    s += "f\n";
    s
}
impl Canvas {
    fn color(&mut self, c: u32) {
        let _ = write!(
            self.body,
            "{:.4} {:.4} {:.4} rg ",
            (c >> 16) as f32 / 255.,
            (c >> 8 & 255) as f32 / 255.,
            (c & 255) as f32 / 255.
        );
    }
    // Reuse each shaped glyph as a PDF text glyph. The same shape can have
    // distinct Unicode mappings, and a ligature can span multiple code points.
    pub fn glyph(
        &mut self,
        path: Option<&Path>,
        f: usize,
        id: u16,
        c: u32,
        size: f32,
        up: f32,
        x: f32,
        y: f32,
        advance: f32,
        cluster: String,
    ) {
        let key = (f, id, cluster);
        let i = *self.ids.entry(key.clone()).or_insert_with(|| {
            let scale = 1000. / up;
            let width = advance * scale;
            let data = path.map(outline).unwrap_or_default();
            let unicode = if key.2.is_empty() { "\u{200b}" } else { &key.2 }
                .encode_utf16()
                .map(|unit| format!("{unit:04X}"))
                .collect::<String>();
            let i = self.glyphs.len();
            self.glyphs.push(Glyph {
                outline: format!("{width:.3} 0 d0\nq {scale:.8} 0 0 -{scale:.8} 0 0 cm {data} Q\n"),
                width,
                unicode,
            });
            i
        });
        self.color(c);
        let _ = writeln!(
            self.body,
            "BT /Run{} {size:.4} Tf 1 0 0 -1 {x:.4} {y:.4} Tm <{:02X}> Tj ET",
            i / 240,
            1 + i % 240
        );
    }
    pub fn shape(&mut self, p: &Path, c: u32) {
        self.color(c);
        self.body += &outline(p)
    }
    pub fn logo(&mut self, R(x, y, w, h): R) {
        let _ = writeln!(self.body, "q {w} 0 0 -{h} {x} {} cm /Logo Do Q", y + h);
    }
}
fn stream(data: &[u8], attrs: &str) -> Vec<u8> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    z.write_all(data).unwrap();
    let bytes = z.finish().unwrap();
    let mut out = format!(
        "<< {attrs} /Length {} /Filter /FlateDecode >>\nstream\n",
        bytes.len()
    )
    .into_bytes();
    out.extend(bytes);
    out.extend(b"\nendstream");
    out
}
pub fn pdf(pages: &[Page], opt: &Options) -> Vec<u8> {
    let mut fonts = Fonts::default();
    let (w, h) = opt.size();
    let mut canvas = Canvas::default();
    let mut parts = vec![];
    for p in pages {
        let sheets = split(p, opt);
        for (i, s) in sheets.iter().enumerate() {
            let mut b = Board::new(&mut fonts, w, h, 1.);
            canvas.body = format!("1 0 0 -1 0 {h} cm\n");
            b.pdf = Some(canvas);
            paint(&mut b, p, s, i, sheets.len());
            canvas = b.pdf.take().unwrap();
            parts.push(stream(canvas.body.as_bytes(), ""));
        }
    }
    let logo = &fonts.logo;
    let rgb = logo
        .data()
        .chunks_exact(4)
        .flat_map(|v| v[..3].iter().map(|&x| x.saturating_add(255 - v[3])))
        .collect::<Vec<_>>();
    let mut objs=vec![b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),vec![],vec![],stream(&rgb,&format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8",logo.width(),logo.height()))];
    let mut res = "<< /XObject << /Logo 4 0 R ".to_string();
    res += ">> /Font << ";
    for (j, chunk) in canvas.glyphs.chunks(240).enumerate() {
        let mut names = String::new();
        let mut procs = String::new();
        let mut widths = String::new();
        let mut cmap="/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /JadwaliUnicode def /CMapType 2 def 1 begincodespacerange <01> <F0> endcodespacerange\n".to_string();
        for (index, g) in chunk.iter().enumerate() {
            let n = index + 1;
            objs.push(stream(g.outline.as_bytes(), ""));
            let _ = write!(names, " /g{n}");
            let _ = write!(procs, " /g{n} {} 0 R", objs.len());
            let _ = write!(widths, " {:.3}", g.width);
        }
        let mappings = chunk
            .iter()
            .enumerate()
            .filter(|(_, v)| !v.unicode.is_empty())
            .collect::<Vec<_>>();
        for section in mappings.chunks(100) {
            let _ = writeln!(cmap, "{} beginbfchar", section.len());
            for (index, g) in section {
                let _ = writeln!(cmap, "<{:02X}> <{}>", index + 1, g.unicode);
            }
            cmap += "endbfchar\n";
        }
        cmap += "endcmap CMapName currentdict /CMap defineresource pop end end";
        objs.push(stream(cmap.as_bytes(), ""));
        let id = objs.len();
        objs.push(format!("<< /Type /Font /Subtype /Type3 /Name /Run{j} /FontBBox [-2000 -2000 4000 3000] /FontMatrix [0.001 0 0 0.001 0 0] /Encoding << /Type /Encoding /Differences [1 {names}] >> /FirstChar 1 /LastChar {} /Widths [{widths}] /CharProcs <<{procs}>> /Resources << >> /ToUnicode {id} 0 R >>",chunk.len()).into_bytes());
        let _ = write!(res, "/Run{j} {} 0 R ", objs.len());
    }
    res += ">> >>";
    objs[2] = res.into_bytes();
    let mut kids = String::new();
    let count = parts.len();
    for obj in parts {
        objs.push(obj);
        let n = objs.len();
        objs.push(format!("<< /Type /Page /Parent 2 0 R /Resources 3 0 R /MediaBox [0 0 {w} {h}] /Contents {n} 0 R >>").into_bytes());
        let _ = write!(kids, "{} 0 R ", n + 1);
    }
    objs[1] = format!("<< /Type /Pages /Count {count} /Kids [ {kids}] >>").into_bytes();
    let mut out = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let size = objs.len() + 1;
    let mut xref = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for (i, o) in objs.into_iter().enumerate() {
        let _ = writeln!(xref, "{:010} 00000 n ", out.len());
        out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n")
    }
    let start = out.len();
    out.extend(
        format!("{xref}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n")
            .as_bytes(),
    );
    out
}
#[derive(Default, Clone)]
pub struct Sheet {
    pub rows: Vec<usize>,
    pub cols: Vec<usize>,
    height: f32,
}
pub fn split(p: &Page, o: &Options) -> Vec<Sheet> {
    let (w, h) = o.size();
    let cols = p.rows[0].len();
    let rows = p.rows.len();
    if p.list() {
        let sc = w.min(h) / 595.276;
        let width = w / sc - 48.;
        if p.kind == "allocations" {
            // A4 portrait has room for six grade columns beside the four
            // identity/total columns. Never slice a teacher vertically.
            let classes = cols - 4;
            let max_cols = ((width * 0.49 / 30.) as usize).max(6);
            let per = classes.max(1).div_ceil(classes.max(1).div_ceil(max_cols));
            let space = h / sc - 167.;
            let capacity = (space / 12.) as usize;
            let last = rows - 1;
            let mut ends = (2..last)
                .filter(|&r| !p.rows[r][0].text.is_empty())
                .chain([last])
                .peekable();
            let mut pages = vec![];
            let mut start = 1;
            while let Some(mut end) = ends.next() {
                while ends.peek().is_some_and(|&n| n - start <= capacity) {
                    end = ends.next().unwrap();
                }
                // Shrink an unusually long block rather than breaking its identity.
                let height = (space / (end - start).max(1) as f32).min(19.) * sc;
                for x in (0..classes.max(1)).step_by(per) {
                    pages.push(Sheet {
                        rows: std::iter::once(0).chain(start..end).chain([last]).collect(),
                        cols: (0..3)
                            .chain(3 + x..3 + (x + per).min(classes))
                            .chain([cols - 1])
                            .collect(),
                        height,
                    });
                }
                start = end;
            }
            return pages;
        }
        let space = h / sc - 44. - 173.;
        let data = width - 176f32.min(width * 0.244) - 90f32.min(width * 0.13);
        let nx = (cols - 2).max(1);
        let ny = (rows - 2).max(1);
        let x = nx.div_ceil(nx.div_ceil((data / 56.) as usize));
        let y = ny.div_ceil(ny.div_ceil((space / 27.) as usize));
        let mut pages = vec![];
        for r in (0..ny).step_by(y) {
            for c in (0..nx).step_by(x) {
                pages.push(Sheet {
                    rows: std::iter::once(0)
                        .chain(1 + r..(1 + r + y).min(rows - 1))
                        .chain([rows - 1])
                        .collect(),
                    cols: std::iter::once(0)
                        .chain(1 + c..(1 + c + x).min(cols - 1))
                        .chain([cols - 1])
                        .collect(),
                    height: (space / y as f32).min(46.) * sc,
                })
            }
        }
        return pages;
    }
    // Card timetables keep a single logical grid for data export. Divide
    // only the paper view. Leave enough room for both lines of each card,
    // and repeat the day and period on every set of class columns.
    let school_cards = p.model == 3 && !p.individual;
    let margin = if w > h { 0. } else { 32. };
    let mut column_groups = Vec::new();
    if school_cards && cols > 2 {
        let classes = cols - 2;
        let fit = (((w - margin) / 70.) as usize).saturating_sub(2).max(1);
        let per = classes.div_ceil(classes.div_ceil(fit));
        for start in (2..cols).step_by(per) {
            column_groups.push(
                (0..2)
                    .chain(start..(start + per).min(cols))
                    .collect::<Vec<_>>(),
            );
        }
    } else {
        column_groups.push((0..cols).collect());
    }
    let head = p.header_rows();
    let mut out = vec![];
    let mut start = head;
    // A six-grade group with five school days and seven periods should
    // stay on its own sheet. Wider or longer groups still paginate as usual.
    let cap = match p.model {
        _ if p.section.is_some() && rows.saturating_sub(head) <= 35 => rows,
        1 => {
            (((if w > h { h * 0.902 } else { h - 128. })
                - 45.
                - 7. * p.starts.len().saturating_sub(1) as f32)
                / 12.) as usize
        }
        2 => {
            if w > h {
                ((h * 0.87 - 22.) / 12.) as usize
            } else {
                ((h - 163.) / 14.) as usize
            }
        }
        3 if school_cards => {
            let remaining = 0.865 - 0.014 * p.starts.len().saturating_sub(1) as f32;
            ((((h - margin) * remaining - 1.) / 14.5) as usize).saturating_sub(head)
        }
        4 => ((h - 160.) / 17.) as usize,
        5 | 6 => ((h - 142.) / 24.) as usize,
        _ => rows,
    }
    .max(6);
    while start < rows || out.is_empty() {
        let mut end = (start + cap).min(rows);
        if end < rows {
            if let Some(&k) = p.starts.iter().rev().find(|&&x| x > start && x <= end) {
                end = k
            }
        }
        for group in &column_groups {
            out.push(Sheet {
                rows: (0..head).chain(start..end).collect(),
                cols: group.clone(),
                height: 0.,
            });
        }
        start = end;
    }
    out
}
pub fn paint(b: &mut Board, p: &Page, s: &Sheet, index: usize, pages: usize) {
    b.fill(R(0., 0., b.w, b.h), 0., WHITE);
    if p.list() {
        lists(b, p, s, index, pages)
    } else if p.trial() {
        let (_, h) = trial_grid(b, p, &s.rows, R(20., 20., b.w - 40., b.h - 40.), 0., true);
        if pages > 1 {
            b.mid(
                R(22., 20. + h - 24., 68., 24.),
                &ar(format!("{} / {}", index + 1, pages)),
                10.,
                MUTED,
                false,
            )
        }
    } else {
        table(b, p, s);
        if p.model == 3 && pages > 1 {
            let m = if b.w > b.h { 0. } else { 16. };
            b.text(
                R(m + 4., m, 76., (b.h - 2. * m) * 0.1),
                &ar(format!("{} / {}", index + 1, pages)),
                10.,
                MUTED,
                4,
                0,
            );
        }
    }
}
fn lists(b: &mut Board, p: &Page, s: &Sheet, index: usize, pages: usize) {
    let sc = b.w.min(b.h) / 595.276;
    let width = b.w - 48. * sc;
    let right = b.w - 24. * sc;
    b.img(R(right - 47. * sc, 29. * sc, 47. * sc, 47. * sc), false);
    b.text(
        R(225. * sc, 25. * sc, width - 260. * sc, 32. * sc),
        &p.heading,
        15.3 * sc,
        0x212554,
        6,
        1,
    );
    b.text(
        R(225. * sc, 57. * sc, width - 260. * sc, 24. * sc),
        &p.school,
        11.5 * sc,
        MAIN,
        6,
        1,
    );
    b.fill(
        R(24. * sc, 29. * sc, 195. * sc, 48. * sc),
        12. * sc,
        if p.kind == "allocations" {
            0xe9f1ef
        } else {
            0xe2f7f2
        },
    );
    b.text(
        R(85. * sc, 29. * sc, 120. * sc, 48. * sc),
        "إجمالي الحصص الأسبوعية",
        11. * sc,
        GREEN,
        6,
        0,
    );
    b.text(
        R(36. * sc, 29. * sc, 43. * sc, 48. * sc),
        &p.rows.last().unwrap()[p.total()].text,
        23. * sc,
        GREEN,
        6,
        0,
    );
    let left = (90. * sc).min(width * 0.13);
    let label = (176. * sc).min(width * 0.244);
    let data = (width - left - label) / (s.cols.len() - 2).max(1) as f32;
    let roster = p.kind == "allocations";
    let mut y = if roster { 84. * sc } else { 94. * sc };
    for &r in &s.rows {
        let strong = r == 0 || r == p.rows.len() - 1;
        let h = if strong && roster {
            if r == 0 {
                26. * sc
            } else {
                18. * sc
            }
        } else if strong {
            38. * sc
        } else {
            s.height
        };
        let mut x = right;
        for &c in &s.cols {
            let w = if p.kind == "allocations" {
                let n = s.cols.len() - 4;
                width
                    * match c {
                        0 => {
                            if n == 0 {
                                0.66
                            } else {
                                0.17
                            }
                        }
                        1 => 0.16,
                        2 => 0.08,
                        _ if c + 1 == p.rows[0].len() => 0.10,
                        _ => 0.49 / n as f32,
                    }
            } else {
                data
            };
            x -= w;
            let (bg, fg) = p.colors(r, c);
            let rect = R(x, y, w, h);
            let allocation = p.kind == "allocations" && !strong;
            b.fill(
                rect,
                0.,
                if strong {
                    WHITE
                } else if allocation {
                    0xdce3eb
                } else {
                    0xdfe5f1
                },
            );
            b.fill(rect.pad(0.32 * sc), 0., bg);
            if allocation && !p.rows[r][0].text.is_empty() {
                b.fill(
                    R(x, y, w, 0.85 * sc),
                    0.,
                    crate::pages::mix(WHITE, p.daycolors[r].unwrap_or(MAIN), 35),
                );
                if c == 0 {
                    b.fill(
                        R(x + w - 2.7 * sc, y, 2.7 * sc, h),
                        0.,
                        p.daycolors[r].unwrap_or(MAIN),
                    );
                }
            }
            let bold = strong
                || c == 0
                || allocation && c >= 2
                || matches!(fg, GREEN | 0xb62938 | 0x885000);
            let text = &p.rows[r][c].text;
            let text = if p.kind == "allocations" && r == 0 && c == p.total() {
                "مجموع حصص\nالمعلم"
            } else if p.kind == "allocations"
                && (c == 0 || c == 1)
                && s.rows.get(1) == Some(&r)
                && text.is_empty()
            {
                // Keep an unusually long block identifiable on its next page.
                (1..r)
                    .rev()
                    .find_map(|prev| {
                        (!p.rows[prev][c].text.is_empty()).then_some(p.rows[prev][c].text.as_str())
                    })
                    .unwrap_or("")
            } else {
                text
            };
            b.text(
                rect.pad(if roster {
                    (h * 0.08).min(1.3 * sc)
                } else {
                    2. * sc
                }),
                text,
                if roster {
                    if strong {
                        10.5 * sc
                    } else {
                        (h * 0.69).min(10.5 * sc)
                    }
                } else if strong {
                    13. * sc
                } else {
                    (h * 0.34).clamp(10.5 * sc, 14. * sc) - if c == 0 { 0.6 * sc } else { 0. }
                },
                fg,
                if bold { 6 } else { 5 },
                0,
            );
        }
        y += h
    }
    b.rt(
        R(92. * sc, y + 3. * sc, right - 92. * sc, 22. * sc),
        if pages > 1 {
            "المجاميع تشمل جميع الصفحات"
        } else {
            "جدولي المدرسي"
        },
        10. * sc,
        MUTED,
        false,
    );
    b.text(
        R(24. * sc, y + 3. * sc, 68. * sc, 22. * sc),
        &format!("{} / {pages}", index + 1),
        10. * sc,
        MUTED,
        4,
        -1,
    )
}
/// Device and paper use the same merged headings, color and cell mapping.
/// Only the interactive view scrolls. Printed sections fit the page width.
pub(crate) fn trial_grid(
    b: &mut Board,
    p: &Page,
    rows: &[usize],
    rect: R,
    scroll: f32,
    print: bool,
) -> (f32, f32) {
    let R(left, top, avail, height) = rect;
    let pair = p.model == 4;
    let heads = p.header_rows();
    let n = p.rows[0].len();
    let first = 66.;
    let second = if p.model == 6 { 124. } else { 91. };
    let data = if pair { 90. } else { 115. };
    let natural = first + second + data * (n - 2) as f32;
    let width = if print { avail } else { natural.max(avail) };
    let ratio = width / natural;
    let right = left + avail + scroll.clamp(0., width - avail);
    let title = if print { 60. } else { 80. };
    let footer = if print { 24. } else { 38. };
    let head = if print { 18. } else { 34. };
    let row = if print {
        ((height - title - footer - head * heads as f32)
            / rows.len().saturating_sub(heads).max(1) as f32)
            .min(if pair { 27. } else { 42. })
    } else if pair {
        38.
    } else {
        54.
    };
    let size = if print {
        let size = (10.5 * ratio).clamp(7.8, 12.);
        if p.section.is_some() {
            size.min(if pair {
                (row - 2.) * 0.85
            } else {
                (row - 1.) * 0.45
            })
        } else {
            size
        }
    } else {
        12.5
    };
    let pad = if print { 1. } else { 3. };
    b.fill(R(left, top, avail, title), 0., WHITE);
    b.mid(
        R(left + 5., top, avail - 10., title * 0.48),
        &p.heading,
        if print { 14. } else { 15. },
        0x302970,
        true,
    );
    b.mid(
        R(left + 4., top + title * 0.43, avail - 8., title * 0.26),
        &p.school,
        11.5,
        0x222741,
        true,
    );
    b.mid(
        R(left + 4., top + title * 0.68, avail - 8., title * 0.27),
        &p.details,
        10.,
        0x51596c,
        false,
    );
    let mut y = top + title;
    for &r in rows {
        let h = if r < heads { head } else { row };
        if !b.visible(R(left, y, avail, h)) {
            y += h;
            continue;
        }
        let mut x = right;
        for (c, v) in p.rows[r].iter().enumerate() {
            let w = ratio
                * match c {
                    0 => first,
                    1 => second,
                    _ => data,
                };
            if pair && (r == 1 && c < 2 || r == 0 && c >= 2 && c % 2 == 1) {
                x -= w;
                continue;
            }
            let cw = if pair && r == 0 && c >= 2 { 2. * w } else { w };
            let ch = if pair && r == 0 && c < 2 { 2. * h } else { h };
            let cell = R(x - cw, y, cw, ch);
            x -= w;
            if !b.visible(cell) {
                continue;
            }
            let (bg, fg) = p.colors(r, c);
            b.fill(cell, 0., if r == 0 { 0x8780d5 } else { 0xd6d9e8 });
            b.fill(cell.pad(if print { 0.26 } else { 0.5 }), 0., bg);
            if let Some((subject, teacher)) = v.text.split_once('\n') {
                b.mid(
                    R(cell.0 + pad, y + pad, cw - 2. * pad, h * 0.5 - pad),
                    subject,
                    size,
                    fg,
                    true,
                );
                b.mid(
                    R(cell.0 + pad, y + h * 0.5, cw - 2. * pad, h * 0.5 - pad),
                    teacher,
                    size * 0.91,
                    fg,
                    false,
                );
            } else {
                b.mid(
                    cell.pad(pad),
                    &v.text,
                    size,
                    fg,
                    r < heads || c < 2 || v.bg.is_some(),
                )
            }
            if !print {
                if let Some(action) = v.touch_action() {
                    let lx = cell.0.max(left);
                    let end = (cell.0 + cw).min(left + avail);
                    if end > lx {
                        b.hit(R(lx, y, end - lx, ch), action)
                    }
                }
            }
        }
        if p.starts.contains(&r) {
            b.fill(R(left, y, avail, if print { 1. } else { 2. }), 0., 0x7970cb)
        }
        y += h;
    }
    if !print && left > 0. {
        for x in [0., b.w - left] {
            b.fill(R(x, top, left, y - top), 0., b.bg)
        }
    }
    b.fill(R(left, y, avail, footer), 0., WHITE);
    b.rt(
        R(left + 6., y, avail - 12., footer),
        &p.footer,
        10.5,
        0x32376e,
        true,
    );
    (width, y - top + footer)
}

fn table(b: &mut Board, p: &Page, s: &Sheet) {
    let legacy = p.model == 1;
    let cards = p.model == 3;
    let m = if b.w > b.h {
        0.
    } else if legacy {
        28.
    } else if cards {
        16.
    } else {
        24.
    };
    let w = b.w - 2. * m;
    let h = b.h - 2. * m;
    let head = if cards {
        h * 0.1
    } else if legacy {
        if m > 0. {
            39.
        } else {
            h * 0.055
        }
    } else if m > 0. {
        66.
    } else {
        h * 0.09
    };
    let bottom = if cards {
        h * 0.035
    } else if legacy {
        if m > 0. {
            33.
        } else {
            h * 0.043
        }
    } else if m > 0. {
        27.
    } else {
        h * 0.04
    };
    let ink = 0x111111;
    if legacy {
        for (i, t) in [&p.school, &p.heading, &p.details].iter().enumerate() {
            b.text(
                R(m + w * (2 - i) as f32 / 3., m, w / 3., head),
                t,
                if i == 1 { 12. } else { 10. },
                ink,
                4,
                0,
            )
        }
    } else {
        let mut lines = vec![(&p.school[..], 11.), (&p.heading[..], 13.)];
        if !cards {
            lines = vec![(MINISTRY, 10.), (&p.heading, 15.), (&p.school, 10.)]
        }
        if !p.details.is_empty() {
            lines.push((&p.details, 9.))
        }
        let lh = (head / lines.len() as f32).min(16.);
        for (i, (t, sz)) in lines.iter().enumerate() {
            let inset = if cards && (s.cols.len() < p.rows[0].len() || s.rows.len() < p.rows.len())
            {
                82.
            } else {
                0.
            };
            b.text(
                R(
                    m + inset,
                    m + (head - lh * lines.len() as f32) / 2. + i as f32 * lh,
                    w - 2. * inset,
                    lh,
                ),
                t,
                *sz,
                ink,
                4,
                0,
            )
        }
    }
    let fy = m + h - bottom;
    if p.model == 2 {
        b.text(
            R(m + w * 0.5, fy, w * 0.5, bottom),
            "إعداد الجدول",
            10.,
            ink,
            4,
            0,
        )
    }
    b.text(
        R(m, fy, if p.model == 2 { w / 2. } else { w }, bottom),
        &p.footer,
        if cards {
            8.
        } else if legacy {
            11.
        } else {
            10.
        },
        ink,
        4,
        0,
    );
    let cols = s.cols.len();
    let split = if legacy { 2 } else { 1 };
    let days = s.rows[split..]
        .iter()
        .filter(|r| p.starts.contains(r))
        .count();
    let gap = if legacy {
        7.
    } else if cards {
        h * 0.014
    } else {
        0.
    };
    let data = h - head - bottom - 1. - gap * days.saturating_sub(1) as f32;
    let rh = if legacy {
        ((data - 44.) / (s.rows.len() - 2).max(1) as f32).min(if m > 0. { 25. } else { h })
    } else if cards {
        data / s.rows.len() as f32
    } else {
        ((data - 21.) / (p.rows.len() - 1).max(1) as f32)
            .clamp(if m > 0. { 14. } else { 12. }, if m > 0. { 21. } else { h })
    };
    let mut y = m + head;
    for (i, &r) in s.rows.iter().enumerate() {
        let first = i == split || p.starts.contains(&r);
        if first && i > split {
            if cards {
                b.fill(R(m, y + gap / 2. - 0.3, w, 0.6), 0., 0xbdbdbd);
            }
            y += gap
        }
        let n = if first {
            1 + s.rows[i + 1..]
                .iter()
                .take_while(|x| !p.starts.contains(x))
                .count()
        } else {
            1
        };
        let mut x = m + w;
        let row_h = if legacy && i < 2 {
            if i == 0 {
                20.
            } else {
                24.
            }
        } else if !cards && i == 0 {
            21.
        } else {
            rh
        };
        for &c in &s.cols {
            let v = &p.rows[r][c];
            let cw = if cards {
                w / cols as f32
            } else if legacy {
                if c == 0 {
                    44.
                } else if c == 1 {
                    26.
                } else {
                    if c >= 4 && c % 2 == 0 {
                        x -= 6.
                    }
                    (w - 70. - 6. * ((cols - 2) / 2 - 1) as f32) / (cols - 2) as f32
                }
            } else if c == 0 {
                54.
            } else if c == 1 {
                66.
            } else {
                (w - 120.) / (cols - 2) as f32
            };
            x -= cw;
            if legacy && ((i == 0 && c > 1 && c % 2 == 1) || (i == 1 && c < 2))
                || !cards && i >= split && c == 0 && !first
            {
                continue;
            }
            let mut rect = R(x, y, cw, row_h);
            if legacy && i == 0 {
                if c < 2 {
                    rect.3 = 44.
                } else {
                    rect.0 -= cw;
                    rect.2 = 2. * cw
                }
            }
            if !cards && i >= split && c == 0 {
                rect.3 = rh * n as f32
            }
            if cards {
                rect = rect.pad(1.);
                b.fill(rect, 3., v.bg.unwrap_or(0xf5f5f5));
            } else {
                b.fill(rect, 0., if legacy { 0x000000 } else { 0x424242 });
                b.fill(
                    rect.pad(if !legacy {
                        0.35
                    } else if c == 0 || i == 0 && c > 1 {
                        0.8
                    } else {
                        0.30
                    }),
                    0.,
                    p.daycolors[r].unwrap_or(if legacy && r == 0 && c != 1 {
                        WHITE
                    } else {
                        0xeeeeee
                    }),
                );
                if p.model == 2 && first {
                    b.fill(R(x, y, cw, 1.2), 0., 0x333333)
                }
            }
            let text = if legacy && i == 0 && c == 0 {
                "الأيام"
            } else if let Some(l) = v.lesson {
                b.hit(rect, format!("cell:{}:{}", l.c, l.k));
                &v.text
            } else {
                &v.text
            };
            let size = if legacy {
                (2. * (w - 70. - 6. * ((cols - 2) / 2 - 1) as f32) / (cols - 2) as f32 / 11.)
                    .clamp(5.2, 10.)
            } else if cards {
                8.
            } else if i == 0 {
                9.
            } else {
                9.
            };
            if legacy && c == 0 && first {
                if let Some(pdf) = b.pdf.as_mut() {
                    let _ = writeln!(pdf.body, "q 0 -1 1 0 {} {} cm", rect.0, rect.1 + rect.3);
                    b.text(R(0., 0., rect.3, rect.2), text, size, ink, 4, 0);
                    b.pdf.as_mut().unwrap().body += "Q\n";
                    continue;
                }
            }

            if let Some((t, u)) = text.split_once('\n') {
                let lh = (rect.3 / 2.).min(if cards && v.lesson.is_none() {
                    9.4
                } else {
                    8.8
                });
                let mid = rect.1 + rect.3 * 0.5;
                let second = if cards && v.lesson.is_none() { 8. } else { 7. };
                b.text(
                    R(rect.0 + 1., mid - lh, rect.2 - 2., lh),
                    t,
                    size,
                    ink,
                    4,
                    0,
                );
                b.text(R(rect.0 + 1., mid, rect.2 - 2., lh), u, second, ink, 4, 0);
            } else {
                b.text(rect.pad(1.), text, size, ink, 4, 0)
            }
        }
        y += row_h
    }
}
