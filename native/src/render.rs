//! Android and test renders share one CPU drawing path. Coordinates are in dp.
use rustybuzz::{
    ttf_parser::{GlyphId, OutlineBuilder, Tag},
    Direction, Face, UnicodeBuffer,
};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};
use tiny_skia::*;
// Document palette remains independent of the screen theme.
pub const BRAND: u32 = 0x000000;
pub const PEACH: u32 = 0xffb078;
pub const SCRIM: u32 = 0x101013;
pub const INK: u32 = 0x1b2142;
pub const MUTED: u32 = 0x68718c;
pub const MAIN: u32 = 0x5146d9;
pub const PAPER: u32 = 0xf5f6fb;
pub const WHITE: u32 = 0xffffff;
pub const LINE: u32 = 0xe9eaf3;
pub const GREEN: u32 = 0x08736a;
pub const TONES: [(u32, u32); 8] = [
    (0x5146d9, 0xefedff),
    (0x007e71, 0xe6f4f3),
    (0x155cd3, 0xeaf1fc),
    (0xc54b0b, 0xfbf0e8),
    (0xa300c4, 0xf6edf8),
    (0x535f44, 0xeef0ed),
    (0xc52869, 0xfdeaf1),
    (0x387784, 0xe5f6f8),
];
#[derive(Clone, Copy, Debug, Default)]
pub struct R(pub f32, pub f32, pub f32, pub f32);
impl R {
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.0 && x <= self.0 + self.2 && y >= self.1 && y <= self.1 + self.3
    }
    pub fn pad(self, n: f32) -> Self {
        R(self.0 + n, self.1 + n, self.2 - 2. * n, self.3 - 2. * n)
    }
}
struct Outline(PathBuilder);
impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, -y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, -y)
    }
    fn quad_to(&mut self, x: f32, y: f32, u: f32, v: f32) {
        self.0.quad_to(x, -y, u, -v)
    }
    fn curve_to(&mut self, x: f32, y: f32, u: f32, v: f32, a: f32, b: f32) {
        self.0.cubic_to(x, -y, u, -v, a, -b)
    }
    fn close(&mut self) {
        self.0.close()
    }
}
#[derive(Clone)]
struct Line {
    id: usize,
    glyphs: Vec<(u16, f32, f32, f32, String, usize)>,
    width: f32,
}
// Rasterize a whole shaped line at a time. Arabic joining, vowel marks
// and kerning retain their fractional offsets relative to the baseline.
type RasterKey = (usize, u32, u32);
struct Raster {
    pixels: Pixmap,
    left: i32,
    top: i32,
}
#[derive(Default)]
struct RasterCache {
    lines: HashMap<RasterKey, Raster>,
    order: VecDeque<RasterKey>,
    bytes: usize,
}
const RASTER_LIMIT: usize = 8 * 1024 * 1024;
impl RasterCache {
    fn insert(&mut self, key: RasterKey, raster: Raster) {
        let bytes = raster.pixels.data().len();
        while self.bytes + bytes > RASTER_LIMIT || self.order.len() >= 2048 {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if let Some(entry) = self.lines.remove(&old) {
                self.bytes -= entry.pixels.data().len();
            }
        }
        self.bytes += bytes;
        self.order.push_back(key);
        self.lines.insert(key, raster);
    }
}
pub struct Fonts {
    faces: Vec<Face<'static>>,
    paths: HashMap<(usize, u16), Option<Path>>,
    lines: HashMap<(usize, String), Arc<Line>>,
    raster: RasterCache,
    pub logo: Pixmap,
    pub school: Pixmap,
}
impl Default for Fonts {
    fn default() -> Self {
        let mut faces = vec![];
        for size in [400., 700., 600.] {
            let mut f = Face::from_slice(include_bytes!("../assets/Alexandria.ttf"), 0).unwrap();
            f.set_variations(&[rustybuzz::Variation {
                tag: Tag::from_bytes(b"wght"),
                value: size,
            }]);
            faces.push(f);
        }
        faces.push(Face::from_slice(include_bytes!("../assets/lucide.ttf"), 0).unwrap());
        // Index 4 preserves numeric range shaping in exported tables.
        faces.push(Face::from_slice(include_bytes!("../assets/Alexandria.ttf"), 0).unwrap());
        for weight in [300., 400., 500., 600., 700., 800., 900.] {
            let mut face = Face::from_slice(include_bytes!("../assets/Alexandria.ttf"), 0).unwrap();
            face.set_variations(&[rustybuzz::Variation {
                tag: Tag::from_bytes(b"wght"),
                value: weight,
            }]);
            faces.push(face);
        }
        Self {
            faces,
            paths: HashMap::new(),
            lines: HashMap::new(),
            raster: RasterCache::default(),
            logo: Pixmap::decode_png(include_bytes!("../assets/logo.png")).unwrap(),
            school: Pixmap::decode_png(include_bytes!("../assets/school.png")).unwrap(),
        }
    }
}
impl Fonts {
    fn shape(&mut self, t: &str, id: usize) -> Arc<Line> {
        let key = (id, t.to_string());
        if let Some(l) = self.lines.get(&key) {
            return l.clone();
        }
        let face = &self.faces[id];
        let mut g = Vec::new();
        let mut x = 0.;
        let mut info = unicode_bidi::BidiInfo::new(t, Some(unicode_bidi::Level::rtl()));
        // Report times, school years and dates are continuous LTR ranges even
        // with Arabic-Indic digits separated by punctuation and a spaced dash.
        if id == 4 {
            let mut prev = None;
            for (offset, ch) in t.char_indices() {
                if matches!(ch,'0'..='9'|'٠'..='٩'|'۰'..='۹') {
                    if let Some(start) = prev {
                        let gap = t[start..offset].trim();
                        if matches!(gap, "-" | "−" | "–" | "—" | "/" | "." | ":" | "٫" | "٬")
                        {
                            info.levels[start..offset].fill(unicode_bidi::Level::new(2).unwrap());
                        }
                    }
                    prev = Some(offset + ch.len_utf8());
                }
            }
        }
        for p in &info.paragraphs {
            let (lv, runs) = info.visual_runs(p, p.range.clone());
            for run in runs {
                let mut buf = UnicodeBuffer::new();
                let rtl = lv[run.start].is_rtl();
                buf.push_str(&t[run.clone()]);
                buf.set_direction(if rtl {
                    Direction::RightToLeft
                } else {
                    Direction::LeftToRight
                });
                buf.guess_segment_properties();
                let out = rustybuzz::shape(face, &[], buf);
                let mut boundaries = out
                    .glyph_infos()
                    .iter()
                    .map(|g| run.start + g.cluster as usize)
                    .collect::<Vec<_>>();
                boundaries.push(run.end);
                boundaries.sort_unstable();
                boundaries.dedup();
                let mut last_cluster = None;
                for (i, a) in out.glyph_infos().iter().zip(out.glyph_positions()) {
                    let first = run.start + i.cluster as usize;
                    let last = boundaries[boundaries.partition_point(|&b| b <= first)];
                    let text = if last_cluster == Some(first) {
                        String::new()
                    } else {
                        t[first..last].to_owned()
                    };
                    last_cluster = Some(first);
                    g.push((
                        i.glyph_id as u16,
                        x + a.x_offset as f32,
                        -(a.y_offset as f32),
                        a.x_advance as f32,
                        text,
                        first,
                    ));
                    x += a.x_advance as f32;
                }
            }
        }
        if self.lines.len() > 3000 {
            self.lines.clear();
            self.raster = RasterCache::default();
        }
        let l = Arc::new(Line {
            id: self.lines.len(),
            glyphs: g,
            width: x,
        });
        self.lines.insert(key, l.clone());
        l
    }
    fn raster_line(&mut self, line: &Line, font: usize, scale: f32, color: u32) -> Option<&Raster> {
        let key = (line.id, scale.to_bits(), color);
        if !self.raster.lines.contains_key(&key) {
            let (mut left, mut top, mut right, mut bottom) = (
                f32::INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
            );
            for &(id, dx, dy, ..) in &line.glyphs {
                if let Some(path) = self.outline(font, id) {
                    let b = path.bounds();
                    left = left.min((dx + b.left()) * scale);
                    top = top.min((dy + b.top()) * scale);
                    right = right.max((dx + b.right()) * scale);
                    bottom = bottom.max((dy + b.bottom()) * scale);
                }
            }
            if !left.is_finite() {
                return None;
            }
            let (left, top) = (left.floor() as i32 - 1, top.floor() as i32 - 1);
            let width = (right.ceil() as i32 - left + 1) as u32;
            let height = (bottom.ceil() as i32 - top + 1) as u32;
            // Huge zoomed captions use the original vector path directly.
            if width as u64 * height as u64 > 65536 {
                return None;
            }
            let mut pixels = Pixmap::new(width, height)?;
            let mut paint = Paint::default();
            paint.set_color(col(color));
            for &(id, dx, dy, ..) in &line.glyphs {
                if let Some(path) = self.outline(font, id) {
                    pixels.fill_path(
                        path,
                        &paint,
                        FillRule::Winding,
                        Transform::from_row(
                            scale,
                            0.,
                            0.,
                            scale,
                            dx * scale - left as f32,
                            dy * scale - top as f32,
                        ),
                        None,
                    );
                }
            }
            self.raster.insert(key, Raster { pixels, left, top });
        }
        self.raster.lines.get(&key)
    }
    fn outline(&mut self, id: usize, g: u16) -> Option<&Path> {
        self.paths
            .entry((id, g))
            .or_insert_with(|| {
                let mut v = Outline(PathBuilder::new());
                self.faces[id].outline_glyph(GlyphId(g), &mut v);
                v.0.finish()
            })
            .as_ref()
    }
}
// Anchors are recorded by the layout even when a control is off screen.
// ScrollStrip moves them with the content, independently of visible hits.
#[derive(Default, Clone, Copy)]
pub(crate) struct Anchors {
    pub swap: Option<f32>,
    pub labels: Option<f32>,
    pub matrix: Option<f32>,
    pub week: Option<(f32, f32, f32)>,
}
impl Anchors {
    pub fn shifted(self, dy: f32) -> Self {
        Self {
            swap: self.swap.map(|v| v + dy),
            labels: self.labels.map(|v| v + dy),
            matrix: self.matrix.map(|v| v + dy),
            week: self.week.map(|(y, h, cw)| (y + dy, h, cw)),
        }
    }
}
pub(crate) const TITLE: f32 = 20.;
pub(crate) const SECTION: f32 = 16.;
pub(crate) const ITEM: f32 = 15.;
pub(crate) const ACTION: f32 = 13.;
pub(crate) const CAPTION: f32 = 12.;
pub struct Board<'a> {
    pub(crate) anchors: Anchors,
    pub weight: usize,
    pub pdf: Option<crate::document::Canvas>,
    pub px: Pixmap,
    pub f: &'a mut Fonts,
    pub scale: f32,
    pub w: f32,
    pub h: f32,
    pub(crate) viewport_h: f32,
    pub dark: bool,
    pub hits: Vec<(R, String)>,
    pub ink: u32,
    pub main: u32,
    pub surface: u32,
    pub muted: u32,
    pub bg: u32,
    pub accent: u32,
    pub glyph: Option<u32>,
    pub selection: Option<u32>,
    pub edge: u32,
    pub radius: f32,
    pub zoom: f32,
}
pub fn col(v: u32) -> Color {
    Color::from_rgba8((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
}
fn round(r: R, d: f32) -> Option<Path> {
    let R(x, y, w, h) = r;
    if w <= 0. || h <= 0. {
        return None;
    }
    let d = d.min(w / 2.).min(h / 2.).max(0.);
    if d == 0. {
        return Some(PathBuilder::from_rect(Rect::from_xywh(x, y, w, h)?));
    }
    let mut p = PathBuilder::new();
    let k = d * 0.5522848;
    p.move_to(x + d, y);
    p.line_to(x + w - d, y);
    p.cubic_to(x + w - d + k, y, x + w, y + d - k, x + w, y + d);
    p.line_to(x + w, y + h - d);
    p.cubic_to(x + w, y + h - d + k, x + w - d + k, y + h, x + w - d, y + h);
    p.line_to(x + d, y + h);
    p.cubic_to(x + d - k, y + h, x, y + h - d + k, x, y + h - d);
    p.line_to(x, y + d);
    p.cubic_to(x, y + d - k, x + d - k, y, x + d, y);
    p.close();
    p.finish()
}
impl<'a> Board<'a> {
    pub fn new(f: &'a mut Fonts, w: f32, h: f32, scale: f32) -> Self {
        let mut board = Self::screen(f, w, h, scale);
        board.px.fill(col(WHITE));
        board
    }
    pub(crate) fn tone(&self, i: usize) -> (u32, u32) {
        let (ink, bg) = [
            (0x126751, 0xe1f3ed),
            (0x146c78, 0xe2f2f5),
            (0x345d91, 0xe8effb),
            (0x995329, 0xffebdc),
            (0x764e89, 0xf1e9f7),
            (0x536745, 0xedf1e9),
            (0x943754, 0xfbe8ef),
            (0x35736f, 0xe6f3f2),
        ][i % 8];
        if self.dark {
            (
                crate::pages::mix(ink, WHITE, 61),
                crate::pages::mix(self.surface, ink, 25),
            )
        } else {
            (ink, bg)
        }
    }
    pub(crate) fn screen(f: &'a mut Fonts, w: f32, h: f32, scale: f32) -> Self {
        Self::buffered_screen(f, w, h, scale, None)
    }
    pub(crate) fn buffered_screen(
        f: &'a mut Fonts,
        w: f32,
        h: f32,
        scale: f32,
        reuse: Option<Pixmap>,
    ) -> Self {
        let (width, height) = ((w * scale).round() as u32, (h * scale).round() as u32);
        let px = reuse
            .filter(|p| p.width() == width && p.height() == height)
            .unwrap_or_else(|| Pixmap::new(width, height).unwrap());
        Self {
            weight: 1,
            pdf: None,
            px,
            f,
            w,
            h,
            viewport_h: h,
            scale,
            dark: false,
            hits: vec![],
            anchors: Anchors::default(),
            ink: INK,
            main: MAIN,
            accent: MAIN,
            glyph: None,
            selection: None,
            surface: WHITE,
            muted: MUTED,
            bg: PAPER,
            edge: LINE,
            radius: 22.,
            zoom: 1.,
        }
    }
    pub fn visible(&self, r: R) -> bool {
        r.0 + r.2 > 0. && r.1 + r.3 > 0. && r.0 < self.w && r.1 < self.h
    }
    pub fn hit(&mut self, r: R, act: impl Into<String>) {
        if self.visible(r) {
            self.hits.push((r, act.into()))
        }
    }
    // RTL action icons drawn from curves. No dependence on the selected Arabic font.
    pub fn history_arrow(&mut self, x: f32, y: f32, undo: bool, ink: u32) {
        let s = if undo { 1. } else { -1. };
        let mut p = PathBuilder::new();
        p.move_to(x - 6. * s, y + 6.);
        p.cubic_to(x - 9. * s, y - 4., x + s, y - 4., x + 7. * s, y - 4.);
        p.move_to(x + 2.5 * s, y - 8.5);
        p.line_to(x + 7. * s, y - 4.);
        p.line_to(x + 2.5 * s, y + 0.5);
        let stroke = Stroke {
            width: 2.,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let mut paint = Paint::default();
        paint.set_color(col(ink));
        if let Some(path) = p.finish() {
            self.px.stroke_path(
                &path,
                &paint,
                &stroke,
                Transform::from_scale(self.scale, self.scale),
                None,
            );
        }
    }
    pub fn fill(&mut self, r: R, d: f32, c: u32) {
        self.alpha(r, d, c, 255)
    }
    pub fn alpha(&mut self, r: R, d: f32, c: u32, opacity: u8) {
        if !self.visible(r) {
            return;
        }
        if let Some(v) = &mut self.pdf {
            if let Some(path) = round(r, d) {
                v.shape(&path, c);
            }
            return;
        }
        let mut p = Paint::default();
        p.set_color_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, opacity);
        if d <= 0. {
            let s = self.scale;
            // A subpixel rule spanning a pixel boundary can have no interior
            // pixels for tiny-skia's AA rectangle scan. Align only that axis.
            let axis = |origin: f32, extent: f32| {
                let (p, n) = (origin * s, extent * s);
                if n > 0. && n < 2. {
                    (p.round(), n.round().max(1.))
                } else {
                    (p, n)
                }
            };
            let (x, w) = axis(r.0, r.2);
            let (y, h) = axis(r.1, r.3);
            if let Some(rect) = Rect::from_xywh(x, y, w, h) {
                // Axis-aligned rules need antialiasing only at a subpixel edge.
                p.anti_alias = [rect.left(), rect.top(), rect.right(), rect.bottom()]
                    .iter()
                    .any(|v| v.fract() != 0.);
                self.px.fill_rect(rect, &p, Transform::identity(), None);
            }
            return;
        }
        let Some(path) = round(r, d) else { return };
        self.px.fill_path(
            &path,
            &p,
            FillRule::Winding,
            Transform::from_scale(self.scale, self.scale),
            None,
        );
    }
    pub fn gradient(&mut self, r: R, d: f32, a: u32, b: u32) {
        if let Some(path) = round(r, d) {
            let mut p = Paint::default();
            p.shader = LinearGradient::new(
                Point::from_xy(r.0, r.1),
                Point::from_xy(r.0 + r.2, r.1 + r.3 * 0.45),
                vec![GradientStop::new(0., col(a)), GradientStop::new(1., col(b))],
                SpreadMode::Pad,
                Transform::identity(),
            )
            .unwrap();
            self.px.fill_path(
                &path,
                &p,
                FillRule::Winding,
                Transform::from_scale(self.scale, self.scale),
                None,
            )
        }
    }
    pub fn card(&mut self, r: R) {
        if !self.dark {
            self.alpha(R(r.0, r.1 + 4., r.2, r.3), self.radius, SCRIM, 5);
        }
        self.fill(r, self.radius, self.edge);
        self.fill(r.pad(0.8), self.radius - 0.8, self.surface)
    }
    pub fn img(&mut self, r: R, school: bool) {
        if let Some(v) = &mut self.pdf {
            v.logo(r);
            return;
        }
        let bitmap = if school { &self.f.school } else { &self.f.logo };
        let mut p = PixmapPaint::default();
        p.quality = FilterQuality::Bicubic;
        let s = self.scale;
        self.px.draw_pixmap(
            0,
            0,
            bitmap.as_ref(),
            &p,
            Transform::from_row(
                s * r.2 / bitmap.width() as f32,
                0.,
                0.,
                s * r.3 / bitmap.height() as f32,
                s * r.0,
                s * r.1,
            ),
            None,
        )
    }
    fn face_id(&self, wt: usize) -> usize {
        if wt >= 3 || self.pdf.is_some() || self.weight == 1 {
            return wt;
        }
        5 + ([0usize, 1, 2, 4, 5][self.weight.min(4)] + [0, 2, 1][wt]).min(6)
    }
    // Measure shaped Arabic, including the chosen weight, before breaking lines.
    pub(crate) fn wrap_ui(&mut self, text: &str, w: f32, size: f32, bold: bool) -> Vec<String> {
        let id = self.face_id(usize::from(bold));
        let units = self.f.faces[id].units_per_em() as f32;
        let mut lines = Vec::new();
        for paragraph in text.lines() {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                if line.is_empty() {
                    line.push_str(word);
                    continue;
                }
                let next = format!("{line} {word}");
                if self.f.shape(&next, id).width * size * self.zoom > w * units {
                    lines.push(line);
                    line = word.to_owned()
                } else {
                    line = next
                }
            }
            lines.push(line);
        }
        lines
    }
    pub fn text(&mut self, r: R, t: &str, sz: f32, color: u32, wt: usize, align: i8) {
        if !self.visible(r) || t.is_empty() || r.2 <= 0. || r.3 <= 0. {
            return;
        }
        let wt = self.face_id(wt);
        let n = t.lines().count().max(1) as f32;
        let height = r.3 / n;
        let face = &self.f.faces[wt];
        let up = face.units_per_em() as f32;
        let middle = ((face.ascender() as f32 + face.descender() as f32) / 2.) / up;
        let mut paint = Paint::default();
        paint.set_color(col(color));
        // A multi-line label uses a common size, even if a single line is long.
        let mut sz = (sz * if wt == 3 { 1. } else { self.zoom }).min(height * 0.91);
        if n > 1. {
            for v in t.lines().filter(|v| !v.is_empty()) {
                sz = sz.min(r.2 * up / self.f.shape(v, wt).width.max(1.));
            }
        }
        for (i, v) in t.lines().enumerate() {
            if v.is_empty() {
                continue;
            }
            let mut line = self.f.shape(v, wt);
            if n == 1. {
                sz = sz.min(r.2 * up / line.width.max(1.));
            }
            if self.pdf.is_some() {
                Arc::make_mut(&mut line).glyphs.sort_by_key(|g| g.5);
            }
            let x = r.0
                + match align {
                    1 => r.2 - line.width * sz / up,
                    -1 => 0.,
                    _ => (r.2 - line.width * sz / up) * 0.5,
                };
            let y = r.1 + height * (i as f32 + 0.5) + sz * middle;
            let k = self.scale * sz / up;
            if self.pdf.is_none() {
                if let Some(run) = self.f.raster_line(&line, wt, k, color) {
                    self.px.draw_pixmap(
                        (x * self.scale).round() as i32 + run.left,
                        (y * self.scale).round() as i32 + run.top,
                        run.pixels.as_ref(),
                        &PixmapPaint::default(),
                        Transform::identity(),
                        None,
                    );
                    continue;
                }
            }
            for &(id, dx, dy, advance, ref cluster, _) in &line.glyphs {
                if let Some(canvas) = &mut self.pdf {
                    canvas.glyph(
                        self.f.outline(wt, id),
                        wt,
                        id,
                        color,
                        sz,
                        up,
                        x + dx * k,
                        y + dy * k,
                        advance,
                        cluster.clone(),
                    );
                    continue;
                }
                if let Some(path) = self.f.outline(wt, id) {
                    self.px.fill_path(
                        path,
                        &paint,
                        FillRule::Winding,
                        Transform::from_row(
                            k,
                            0.,
                            0.,
                            k,
                            x * self.scale + dx * k,
                            y * self.scale + dy * k,
                        ),
                        None,
                    )
                }
            }
        }
    }
    pub fn rt(&mut self, r: R, t: &str, sz: f32, c: u32, b: bool) {
        self.text(r, t, sz, c, b as usize, 1)
    }
    pub fn mid(&mut self, r: R, t: &str, sz: f32, c: u32, b: bool) {
        self.text(r, t, sz, c, b as usize, 0)
    }
    pub fn icon(&mut self, r: R, id: u32, sz: f32, c: u32) {
        let c = if c == self.accent && c != WHITE {
            self.glyph.unwrap_or(c)
        } else {
            c
        };
        if let Some(v) = char::from_u32(id) {
            self.text(r, &v.to_string(), sz, c, 3, 0)
        }
    }
    pub(crate) fn chrome_color(&self) -> u32 {
        if self.dark {
            crate::pages::mix(self.main, 0, 39)
        } else {
            self.main
        }
    }
    pub(crate) fn selected(&mut self, r: R) {
        self.fill(r, 12., if self.dark { self.accent } else { PEACH });
        self.fill(r.pad(1.), 11., self.main);
    }
    pub(crate) fn sheet_close(&mut self, r: R, act: &str) {
        self.fill(r.pad(4.), 11., self.bg);
        self.icon(r, 0xe1b1, 18., self.accent);
        self.hit(r, act);
    }
    pub fn btn(&mut self, r: R, t: &str, act: impl Into<String>, active: bool) {
        let act = act.into();
        let danger =
            (t.starts_with("حذف") || t.starts_with("تأكيد الحذف")) && !act.starts_with("value:");
        let primary = active
            && !danger
            && matches!(
                t.trim_start_matches("+ "),
                "تجربة التوزيع"
                    | "إضافة صف"
                    | "إضافة معلّم"
                    | "إضافة مادة"
                    | "توزيع الحصص"
                    | "بدء التوزيع"
                    | "ابدأ التوزيع"
                    | "بدء البحث"
                    | "ابدأ البحث"
                    | "بدء التحسين"
                    | "ابدأ التحسين"
            );
        let (fg, bg) = if danger {
            if self.dark {
                (0xffa5af, 0x40252c)
            } else {
                (0xa42c41, 0xffedf0)
            }
        } else if primary {
            (BRAND, PEACH)
        } else if active {
            (WHITE, self.main)
        } else {
            (self.accent, self.surface)
        };
        if active || danger {
            self.fill(r, 13., bg);
        } else {
            self.fill(r, 13., self.edge);
            self.fill(r.pad(1.), 12., bg);
        }
        self.mid(r.pad(5.), t, ACTION, fg, true);
        self.hit(r, act)
    }
    pub fn row(
        &mut self,
        r: R,
        icon: u32,
        tone: usize,
        t: &str,
        sub: &str,
        act: impl Into<String>,
    ) {
        self.card(r);
        self.link_content(r, icon, tone, t, sub, act);
    }
    pub(crate) fn link_content(
        &mut self,
        r: R,
        icon: u32,
        tone: usize,
        t: &str,
        sub: &str,
        act: impl Into<String>,
    ) {
        let (fg, bg) = self.tone(tone);
        let box1 = R(r.0 + r.2 - 57., r.1 + (r.3 - 44.) / 2., 44., 44.);
        self.fill(box1, 13., bg);
        self.icon(box1, icon, 21., fg);
        self.icon(R(r.0 + 7., r.1, 28., r.3), 0xe072, 16., self.muted);
        self.rt(
            R(
                r.0 + 36.,
                r.1 + r.3 / 2. - if sub.is_empty() { 13. } else { 23. },
                r.2 - 103.,
                25.,
            ),
            t,
            ITEM,
            self.ink,
            true,
        );
        self.rt(
            R(r.0 + 36., r.1 + r.3 / 2. + 1., r.2 - 103., 21.),
            sub,
            CAPTION,
            self.muted,
            false,
        );
        self.hit(r, act)
    }
}

#[test]
fn school_year_and_time_ranges_keep_start_on_the_left_in_reports() {
    let mut fonts = Fonts::default();
    for sample in ["٠٨:٠٠ – ٠٨:٤٥", "٢٠٢٦-٢٠٢٧", "٢٠٢٦/١٢/٢٦"] {
        let line = fonts.shape(sample, 4);
        let drawn = line
            .glyphs
            .iter()
            .map(|glyph| glyph.4.as_str())
            .collect::<String>();
        assert_eq!(drawn, sample)
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;
    #[test]
    fn line_cache_preserves_color_size_and_arabic_marks_after_eviction() {
        fn raster(f: &mut Fonts, color: u32, size: f32) -> Vec<u8> {
            let line = f.shape("المُعَلِّم", 1);
            let scale = size / f.faces[1].units_per_em() as f32;
            f.raster_line(&line, 1, scale, color)
                .unwrap()
                .pixels
                .data()
                .to_vec()
        }
        let mut f = Fonts::default();
        let old = raster(&mut f, 0x335588, 22.);
        assert!(old != raster(&mut f, 0xffffff, 22.));
        assert!(old != raster(&mut f, 0x335588, 24.));
        for i in 0..1200 {
            raster(&mut f, i, 32.);
            assert!(f.raster.bytes <= RASTER_LIMIT && f.raster.lines.len() <= 2048);
        }
        assert!(f.raster.lines.len() < 1200);
        for i in 0..3020 {
            f.shape(&i.to_string(), 1);
        }
        assert!(f.raster.lines.is_empty());
        assert!(raster(&mut f, 0x335588, 22.) == old);
    }
}
