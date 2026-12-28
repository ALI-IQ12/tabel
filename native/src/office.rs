//! Native OOXML. The reference form has blank gutters in Office but not in CSV.
use crate::reports::*;
use std::io::{Cursor, Write};
use zip::{write::FileOptions, ZipWriter};
fn x(s: &str) -> String {
    s.chars()
        .filter(|&c| c >= ' ' || c == '\n' || c == '\t')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
fn col(mut v: usize) -> String {
    let mut s = String::new();
    v += 1;
    while v > 0 {
        v -= 1;
        s.insert(0, (65 + (v % 26) as u8) as char);
        v /= 26
    }
    s
}
fn archive(files: Vec<(String, String)>) -> Result<Vec<u8>, String> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    for (k, v) in files {
        z.start_file(k, FileOptions::default())
            .map_err(|e| e.to_string())?;
        z.write_all(v.as_bytes()).map_err(|e| e.to_string())?
    }
    let result = z.finish().map_err(|e| e.to_string())?;
    Ok(result.into_inner())
}
#[derive(Default)]
struct Sheet {
    title: String,
    school: String,
    date: String,
    footer: String,
    model: usize,
    rows: Vec<Row>,
    color: Vec<Option<u32>>,
    merge: Vec<[usize; 4]>,
    starts: Vec<usize>,
}
impl Sheet {
    fn new(p: &Page) -> Self {
        let mut s = Self {
            title: if p.kind == "work" {
                "نصاب المعلمين".into()
            } else {
                p.heading.clone()
            },
            school: p.school.clone(),
            date: p.details.clone(),
            footer: if p.model == 2 {
                format!(
                    "إعداد الجدول                                      {}",
                    p.footer
                )
            } else {
                p.footer.clone()
            },
            model: p.model,
            ..Self::default()
        };
        if p.trial() {
            s.rows = p.rows.clone();
            s.starts = p.starts.clone();
            s.color = p.daycolors.clone();
            if s.model == 4 {
                s.merge.extend([[0, 0, 1, 0], [0, 1, 1, 1]]);
                for c in (2..s.rows[0].len()).step_by(2) {
                    s.merge.push([0, c, 0, c + 1]);
                }
            }
            return s;
        }
        if s.model == 1 {
            s.merge.extend([[0, 0, 1, 0], [0, 1, 1, 1]]);
            for i in 0..(p.rows[0].len() - 2) / 2 {
                s.merge.push([0, 2 + 3 * i, 0, 3 + 3 * i])
            }
        }
        let cols = p.rows[0].len()
            + if p.model == 1 {
                (p.rows[0].len() - 2) / 2 - 1
            } else {
                0
            };
        for (r, row) in p.rows.iter().enumerate() {
            if let Some(di) = p.starts.iter().position(|&idx| idx == r) {
                if di > 0 && (p.model == 1 || p.model == 3) {
                    s.rows.push(vec![Cell::default(); cols]);
                    s.color.push(None)
                }
                let count = p.starts.get(di + 1).copied().unwrap_or(p.rows.len()) - r;
                let start = s.rows.len();
                if p.model == 2 {
                    s.starts.push(start)
                }
                if p.model < 3 && count > 1 {
                    s.merge.push([start, 0, start + count - 1, 0])
                }
            }
            let mut cells = Vec::new();
            for (c, v) in row.iter().enumerate() {
                if p.model == 1 && c >= 4 && c % 2 == 0 {
                    cells.push(Cell::default())
                }
                cells.push(v.clone())
            }
            s.rows.push(cells);
            s.color
                .push(if p.model == 3 { None } else { p.daycolors[r] });
        }
        s
    }
    fn line(&self, r: usize) -> bool {
        (self.model == 1 && r > 1 && self.color[r].is_none())
            || (self.model == 3 && r > 0 && self.rows[r].iter().all(|c| c.text.is_empty()))
    }
    fn gap(&self, c: usize) -> bool {
        self.model == 1 && c >= 4 && (c - 4) % 3 == 0
    }
    fn covered(&self, r: usize, c: usize) -> Option<&[usize; 4]> {
        self.merge
            .iter()
            .find(|&&[y, x, v, u]| r >= y && r <= v && c >= x && c <= u)
    }
    fn fill(&self, r: usize, c: usize) -> Option<u32> {
        if self.model >= 3 {
            self.rows[r][c].bg
        } else {
            self.color[r]
        }
    }
    fn grey(&self, r: usize, c: usize) -> bool {
        if self.model == 4 {
            r < 2 || c < 2
        } else if self.model == 1 {
            r == 1 || c == 1
        } else {
            r == 0
        }
    }
}
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const SS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const TYPES_XML: &str = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>"#;
const REL_XML: &str =
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#;
fn root(path: &str) -> (String, String) {
    (
        "_rels/.rels".into(),
        format!(
            r#"{REL_XML}<Relationship Id="rId1" Type="{REL}/officeDocument" Target="{path}"/></Relationships>"#
        ),
    )
}
fn styles(colors: &[u32]) -> String {
    let mut fills = String::new();
    for c in [0xe4e4e4].iter().chain(colors) {
        fills += &format!(
            r#"<fill><patternFill patternType="solid"><fgColor rgb="FF{c:06X}"/><bgColor indexed="64"/></patternFill></fill>"#
        )
    }
    let style = |f: usize, b: usize, rotate: bool| {
        format!(
            r#"<xf numFmtId="0" fontId="0" fillId="{f}" borderId="{b}" xfId="0" applyAlignment="1" applyBorder="1" applyFill="1"><alignment horizontal="center" vertical="center" wrapText="1" readingOrder="2"{}/></xf>"#,
            if rotate { r#" textRotation="90""# } else { "" }
        )
    };
    let mut xf = style(0, 0, false)
        + &style(0, 1, false)
        + &style(2, 1, false)
        + &style(0, 1, true)
        + &style(0, 0, false);
    for b in 1..=3 {
        for f in 3..3 + colors.len() {
            xf += &style(f, b, false);
            if b != 3 {
                xf += &style(f, b, true)
            }
        }
    }
    let white = ["left", "right", "top", "bottom"]
        .map(|s| format!(r#"<{s} style="medium"><color rgb="FFFFFFFF"/></{s}>"#))
        .join("");
    format!(
        r#"<styleSheet xmlns="{SS}"><fonts count="1"><font><sz val="11"/><name val="Alexandria"/><family val="2"/></font></fonts><fills count="{}"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill>{fills}</fills><borders count="4"><border/><border><left style="thin"/><right style="thin"/><top style="thin"/><bottom style="thin"/></border><border><left style="thin"/><right style="thin"/><top style="medium"/><bottom style="thin"/></border><border>{white}</border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="{}">{xf}</cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#,
        colors.len() + 3,
        5 + 5 * colors.len()
    )
}
fn cell(r: usize, c: usize, style: usize, v: &str) -> String {
    format!(
        r#"<c r="{}{r}" s="{style}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
        col(c),
        x(v)
    )
}
fn orientation(o: &Options) -> &'static str {
    if o.paper == 1 {
        "portrait"
    } else {
        "landscape"
    }
}
// Office defaults to dark text. Use a light tint of the header colour,
// keeping the same column accents as the PDF.
fn allocation_fill(page: &Page, r: usize, c: usize) -> u32 {
    let (bg, fg) = page.colors(r, c);
    if fg == 0xffffff {
        crate::pages::mix(bg, 0xffffff, 69)
    } else {
        bg
    }
}
pub fn excel(pages: &[Page], o: &Options) -> Result<Vec<u8>, String> {
    let mut palette = DAYS_BG.to_vec();
    for s in 0..12 {
        palette.push(tint(s, ""))
    }
    for c in pages
        .iter()
        .filter(|p| p.model >= 3)
        .flat_map(|p| p.rows.iter().flatten().filter_map(|v| v.bg))
    {
        if !palette.contains(&c) {
            palette.push(c)
        }
    }
    for p in pages.iter().filter(|p| p.kind == "allocations") {
        for (r, row) in p.rows.iter().enumerate() {
            for c in 0..row.len() {
                let color = allocation_fill(p, r, c);
                if !palette.contains(&color) {
                    palette.push(color);
                }
            }
        }
    }
    let mut files = vec![
        root("xl/workbook.xml"),
        ("xl/styles.xml".into(), styles(&palette)),
    ];
    let mut ct = format!(
        r#"{TYPES_XML}<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#
    );
    let mut book = format!(
        r#"<workbook xmlns="{SS}" xmlns:r="{REL}"><bookViews><workbookView/></bookViews><sheets>"#
    );
    let mut rel = REL_XML.to_string();
    for (index, page) in pages.iter().enumerate() {
        let n = index + 1;
        let s = Sheet::new(page);
        let count = s.rows[0].len();
        let last = col(count - 1);
        let legacy = s.model == 1;
        let studio = s.model == 2;
        ct += &format!(
            r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
        );
        book += &format!(r#"<sheet name="جدول {n}" sheetId="{n}" r:id="rId{n}"/>"#);
        rel += &format!(
            r#"<Relationship Id="rId{n}" Type="{REL}/worksheet" Target="worksheets/sheet{n}.xml"/>"#
        );
        let mut merges = vec![];
        let mut body = format!(
            r#"<row r="1" ht="{}" customHeight="1">"#,
            if studio || s.model >= 4 { 62 } else { 30 }
        );
        if !studio && count >= 8 {
            let split = count / 3;
            for (i, t) in [&s.school, &s.title, &s.date].iter().enumerate() {
                body += &cell(1, i * split, 4, t);
                merges.push(format!(
                    "{}1:{}1",
                    col(i * split),
                    if i == 2 {
                        last.clone()
                    } else {
                        col((i + 1) * split - 1)
                    }
                ))
            }
        } else {
            let title = if studio {
                [MINISTRY, &s.title, &s.school, &s.date]
                    .into_iter()
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                format!("{}\n{}\n{}", s.school, s.title, s.date)
            };
            body += &cell(1, 0, 4, &title);
            merges.push(format!("A1:{last}1"))
        }
        body += r#"</row><row r="2" ht="10" customHeight="1"/>"#;
        for (r, row) in s.rows.iter().enumerate() {
            let ht = if s.line(r) {
                8
            } else if legacy {
                21
            } else if page.kind == "allocations" && r > 0 {
                18
            } else if s.model == 3 {
                34
            } else {
                30
            };
            body += &format!(r#"<row r="{}" ht="{ht}" customHeight="1">"#, r + 3);
            for (c, v) in row.iter().enumerate() {
                let text = if s.covered(r, c).is_some_and(|m| m[0] != r || m[1] != c) {
                    ""
                } else {
                    &v.text
                };
                let style = if page.kind == "allocations" {
                    let color = allocation_fill(page, r, c);
                    5 + 2 * palette.iter().position(|v| *v == color).unwrap_or(0)
                } else if s.line(r) || s.gap(c) {
                    0
                } else if let Some(k) = s
                    .fill(r, c)
                    .and_then(|f| palette.iter().position(|&x| x == f))
                {
                    if s.model == 3 {
                        5 + palette.len() * 4 + k
                    } else {
                        5 + k * 2
                            + usize::from(c == 0 && !studio && s.model < 4)
                            + if s.starts.contains(&r) {
                                palette.len() * 2
                            } else {
                                0
                            }
                    }
                } else {
                    1 + usize::from(s.grey(r, c))
                };
                if page.kind == "allocations" && c >= 2 && text.parse::<usize>().is_ok() {
                    body += &format!(
                        r#"<c r="{}{}" s="{style}"><v>{text}</v></c>"#,
                        col(c),
                        r + 3
                    );
                } else {
                    body += &cell(r + 3, c, style, text)
                }
            }
            body += "</row>"
        }
        for [r, c, v, u] in &s.merge {
            merges.push(format!("{}{}:{}{}", col(*c), r + 3, col(*u), v + 3))
        }
        let end = s.rows.len() + 4;
        body += &format!(
            r#"<row r="{end}" ht="30" customHeight="1">{}</row>"#,
            cell(end, 0, 4, &s.footer)
        );
        merges.push(format!("A{end}:{last}{end}"));
        let widths = if page.kind == "allocations" {
            let last_class = count - 1;
            let classes = if last_class > 3 {
                format!(r#"<col min="4" max="{last_class}" width="13" customWidth="1"/>"#)
            } else {
                String::new()
            };
            format!(
                r#"<col min="1" max="2" width="25" customWidth="1"/><col min="3" max="3" width="12" customWidth="1"/>{classes}<col min="{count}" max="{count}" width="22" customWidth="1"/>"#
            )
        } else if studio {
            format!(
                r#"<col min="1" max="2" width="16" customWidth="1"/><col min="3" max="{count}" width="22" customWidth="1"/>"#
            )
        } else if !legacy {
            format!(r#"<col min="1" max="{count}" width="22" customWidth="1"/>"#)
        } else {
            (0..count)
                .map(|i| {
                    let w = if legacy {
                        if i == 0 {
                            9
                        } else if i == 1 {
                            5
                        } else if s.gap(i) {
                            2
                        } else {
                            12
                        }
                    } else if studio && i < 2 {
                        16
                    } else {
                        22
                    };
                    format!(
                        r#"<col min="{0}" max="{0}" width="{w}" customWidth="1"/>"#,
                        i + 1
                    )
                })
                .collect::<String>()
        };
        let (xs, ys, pos, pane) = if page.kind == "allocations" {
            (3, 3, "D4", "bottomRight")
        } else if s.model == 5 || s.model == 6 {
            (2, 3, "C4", "bottomRight")
        } else if legacy || s.model == 4 {
            (2, 4, "C5", "bottomRight")
        } else {
            (0, 3, "A4", "bottomLeft")
        };
        let m = merges
            .iter()
            .map(|v| format!(r#"<mergeCell ref="{v}"/>"#))
            .collect::<String>();
        files.push((format!("xl/worksheets/sheet{n}.xml"),format!(r#"<worksheet xmlns="{SS}"><sheetPr><pageSetUpPr fitToPage="1"/></sheetPr><dimension ref="A1:{last}{end}"/><sheetViews><sheetView rightToLeft="1" showGridLines="0" workbookViewId="0"><pane xSplit="{xs}" ySplit="{ys}" topLeftCell="{pos}" activePane="{pane}" state="frozen"/></sheetView></sheetViews><sheetFormatPr defaultRowHeight="21"/><cols>{widths}</cols><sheetData>{body}</sheetData><mergeCells count="{}">{m}</mergeCells><pageMargins left="0.25" right="0.25" top="0.3" bottom="0.3" header="0.1" footer="0.1"/><pageSetup paperSize="{}" orientation="{}" fitToWidth="1" fitToHeight="{}"/></worksheet>"#,merges.len(),if o.paper==2{8}else{9},orientation(o),usize::from(legacy||s.model==3))));
    }
    files.push(("[Content_Types].xml".into(), ct + "</Types>"));
    files.push(("xl/workbook.xml".into(), book + "</sheets></workbook>"));
    files.push((
        "xl/_rels/workbook.xml.rels".into(),
        rel + &format!(
            r#"<Relationship Id="styles" Type="{REL}/styles" Target="styles.xml"/></Relationships>"#
        ),
    ));
    archive(files)
}
fn para(v: &str, sz: usize, bold: bool) -> String {
    let t = v
        .split('\n')
        .map(|s| format!(r#"<w:t xml:space="preserve">{}</w:t>"#, x(s)))
        .collect::<Vec<_>>()
        .join("<w:br/>");
    format!(
        r#"<w:p><w:pPr><w:bidi/><w:jc w:val="center"/><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Alexandria" w:hAnsi="Alexandria" w:cs="Alexandria"/><w:rtl/>{}<w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr>{t}</w:r></w:p>"#,
        if bold { "<w:b/><w:bCs/>" } else { "" }
    )
}
pub fn word(pages: &[Page], o: &Options) -> Result<Vec<u8>, String> {
    let (pw, ph): (usize, usize) = match o.paper {
        1 => (11906, 16838),
        2 => (23811, 16838),
        _ => (16838, 11906),
    };
    let total = pw - 1050;
    let table = |widths: &[usize], lines: bool| {
        let mut s = format!(
            r#"<w:tbl><w:tblPr><w:bidiVisual/><w:tblW w:w="{total}" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#
        );
        if lines {
            s += "<w:tblBorders>";
            for edge in ["top", "bottom", "left", "right", "insideH", "insideV"] {
                s += &format!(r#"<w:{edge} w:val="single" w:sz="6" w:color="000000"/>"#)
            }
            s += r#"</w:tblBorders><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:left w:w="20" w:type="dxa"/><w:right w:w="20" w:type="dxa"/></w:tblCellMar>"#
        }
        s += "</w:tblPr><w:tblGrid>";
        for n in widths {
            s += &format!(r#"<w:gridCol w:w="{n}"/>"#)
        }
        s + "</w:tblGrid>"
    };
    let mut body = String::from(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
    );
    for (index, p) in pages.iter().enumerate() {
        let s = Sheet::new(p);
        let count = s.rows[0].len();
        let studio = s.model == 2;
        let cards = s.model == 3;
        let legacy = s.model == 1;
        if index > 0 {
            body += r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#
        }
        if studio {
            body += &para(MINISTRY, 20, false);
            body += &para(&s.title, 28, true);
            body += &para(&s.school, 20, false);
            if !s.date.is_empty() {
                body += &para(&s.date, 18, false)
            }
            body += &para("", 10, false)
        } else {
            body += &table(&[total / 3; 3], false);
            body += "<w:tr>";
            for v in [&s.school, &s.title, &s.date] {
                body += &format!(
                    r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
                    total / 3,
                    para(v, 20, false)
                )
            }
            body += "</w:tr></w:tbl>";
            body += &para("", 6, false)
        }
        let gaps = if legacy { (count - 2) / 3 } else { 0 };
        let widths = (0..count)
            .map(|i| {
                if p.kind == "allocations" && count > 4 {
                    let percent = match i {
                        0 => 17,
                        1 => 16,
                        2 => 8,
                        _ if i + 1 == count => 10,
                        _ => 0,
                    };
                    if percent == 0 {
                        total * 49 / 100 / (count - 4)
                    } else {
                        total * percent / 100
                    }
                } else if studio {
                    match i {
                        0 => 1300,
                        1 => 1500,
                        _ => (total - 2800) / (count - 2),
                    }
                } else if legacy {
                    match i {
                        0 => 900,
                        1 => 500,
                        _ if s.gap(i) => 120,
                        _ => (total - 1400 - gaps * 120) / (count - 2 - gaps),
                    }
                } else {
                    total / count
                }
            })
            .collect::<Vec<_>>();
        body += &table(&widths, true);
        let blanks = (0..s.rows.len()).filter(|&r| s.line(r)).count();
        let card_h = (ph - 2200 - blanks * 100) / (s.rows.len() - blanks);
        for (r, row) in s.rows.iter().enumerate() {
            let header = r == 0 || (legacy || s.model == 4) && r == 1;
            let h = if s.line(r) {
                100
            } else if cards {
                card_h
            } else if p.kind == "allocations" && !header {
                225
            } else if o.paper == 2 {
                350
            } else {
                230
            };
            body += &format!(
                r#"<w:tr><w:trPr><w:cantSplit/>{}<w:trHeight w:val="{h}" w:hRule="{}"/></w:trPr>"#,
                if header { "<w:tblHeader/>" } else { "" },
                if cards { "exact" } else { "atLeast" }
            );
            for (c, cell) in row.iter().enumerate() {
                let m = s.covered(r, c);
                if m.is_some_and(|m| c != m[1]) {
                    continue;
                }
                let span = m.map_or(1, |m| m[3] + 1 - m[1]);
                let carry = m.is_some_and(|m| r != m[0]);
                let gap = s.line(r) || s.gap(c);
                let fill = if p.kind == "allocations" {
                    allocation_fill(p, r, c)
                } else if gap {
                    0xffffff
                } else {
                    s.fill(r, c)
                        .unwrap_or(if s.grey(r, c) { 0xe4e4e4 } else { 0xffffff })
                };
                let txt = if carry { "" } else { &cell.text };
                let size = if p.kind == "allocations" {
                    if header {
                        16
                    } else {
                        15
                    }
                } else if cards {
                    (card_h / (txt.split('\n').count() * 13)).clamp(3, 20)
                } else if legacy {
                    if o.paper == 2 {
                        16
                    } else {
                        12
                    }
                } else {
                    18
                };
                let width: usize = widths[c..c + span].iter().sum();
                body += &format!(r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/>"#);
                if span > 1 {
                    body += &format!(r#"<w:gridSpan w:val="{span}"/>"#)
                }
                if m.is_some_and(|m| m[2] > m[0]) {
                    body += &format!(
                        r#"<w:vMerge w:val="{}"/>"#,
                        if carry { "continue" } else { "restart" }
                    )
                }
                body += &format!(r#"<w:shd w:fill="{fill:06X}"/>"#);
                if gap || cards {
                    body += "<w:tcBorders>";
                    for edge in ["top", "bottom", "left", "right"] {
                        body += &format!(
                            r#"<w:{edge} {}/>"#,
                            if gap {
                                r#"w:val="nil""#
                            } else {
                                r#"w:val="single" w:sz="18" w:color="FFFFFF""#
                            }
                        )
                    }
                    body += "</w:tcBorders>"
                } else if s.starts.contains(&r) {
                    body += r#"<w:tcBorders><w:top w:val="single" w:sz="18" w:color="333333"/></w:tcBorders>"#
                }
                if cards {
                    body += "<w:noWrap/><w:tcFitText/>"
                }
                body += r#"<w:vAlign w:val="center"/>"#;
                if legacy && c == 0 && r > 1 {
                    body += r#"<w:textDirection w:val="btLr"/>"#
                }
                body += "</w:tcPr>";
                if (studio || s.model >= 4) && r > 0 && c > 0 {
                    for (i, line) in txt.split('\n').enumerate() {
                        body += &para(line, if i % 2 == 0 { 18 } else { 14 }, i % 2 == 0)
                    }
                } else {
                    let mut paragraph =
                        para(txt, size, (studio || s.model >= 4) && (c == 0 || r == 0));
                    if p.kind == "allocations"
                        && r > 0
                        && r + 2 < s.rows.len()
                        && s.rows[r + 1][0].text.is_empty()
                    {
                        paragraph = paragraph.replacen("<w:pPr>", "<w:pPr><w:keepNext/>", 1);
                    }
                    body += &paragraph;
                }
                body += "</w:tc>";
            }
            body += "</w:tr>";
        }
        body += "</w:tbl>";
        body += &para("", 8, false);
        body += &para(&s.footer, 22, false)
    }
    body += &format!(
        r#"<w:sectPr><w:pgSz w:w="{pw}" w:h="{ph}" w:orient="{}"/><w:pgMar w:top="400" w:right="500" w:bottom="400" w:left="500" w:header="100" w:footer="100" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
        orientation(o)
    );
    archive(vec![
        root("word/document.xml"),
        (
            "[Content_Types].xml".into(),
            TYPES_XML.to_string()
                + r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        ("word/document.xml".into(), body),
    ])
}
