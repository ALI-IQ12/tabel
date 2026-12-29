use crate::{
    render::*,
    reports::{ar, EXT},
    *,
};
use std::time::{SystemTime, UNIX_EPOCH};
use tiny_skia::Pixmap;
pub struct Download {
    pub name: String,
    pub data: Vec<u8>,
    pub view: bool,
}
// A single bounded strip of the current page. Fixed controls, menus and
// notifications stay outside it. Raster and touch targets move together.
struct ScrollStrip {
    key: (f32, f32, f32, f32, bool),
    base: f32,
    pixels: Pixmap,
    hits: Vec<(R, String)>,
    anchors: Anchors,
    bottom: f32,
    wide: f32,
}
// Reuse the static bars between frames. The expanded home header consists
// of a fixed toolbar and a second area which slides under it.
struct Bars {
    key: (f32, f32, f32, bool, bool),
    pixels: Pixmap,
    hits: Vec<(R, String)>,
}
#[derive(Default)]
pub struct Native {
    recycled: Option<Pixmap>,
    bars: [Option<Bars>; 2],
    pub(crate) previews: std::cell::RefCell<crate::library::Previews>,
    strip: Option<ScrollStrip>,
    horizontal_drag: bool,
    // Only the currently displayed report survives between scroll frames.
    report_pages: std::cell::OnceCell<Vec<reports::Page>>,
    pub(crate) app: App,
    pub(crate) form: Form,
    pub(crate) editor: Option<editor::EditRequest>,
    pub(crate) dropdown: String,
    pub(crate) dropdown_page: usize,
    pub(crate) home_date: calendar::Date,
    pub(crate) y: f32,
    pub(crate) x: f32,
    pub(crate) height: f32,
    pub(crate) width: f32,
    pub(crate) full: bool,
    pub(crate) magnify: usize,
    pub(crate) problem: String,
    pub(crate) report_undo: bool,
    pub(crate) quick: Option<crate::quick::Quick>,
    pub(crate) targets: Vec<usize>,
    pub(crate) lift_targets: Vec<usize>,
    pub(crate) review_data: Option<review::Review>,
    pub(crate) old_scroll: (f32, f32),
    pub(crate) hits: Vec<(R, String)>,
    pub(crate) toast: String,
    pub(crate) load_failed: bool,
    pub outgoing: Option<Download>,
    pub request_import: bool,
    pub request_picker: bool,
    pub recover: bool,
    pub emergency: Option<String>,
    pub exit: bool,
    pub system_dark: bool,
}
fn clock() -> Event {
    let utc = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let z = ((utc.as_secs() + 10800) / 86400) as usize;
    let now = calendar::Date(1970, 1, 1).shift(z as i32);
    Event {
        act: "init".into(),
        date: now.stamp(),
        day: now.day(),
        seed: utc.subsec_nanos(),
        ..Default::default()
    }
}
impl Native {
    /// Explicit fixture for host tests and preview generators only.
    #[cfg(not(target_os = "android"))]
    pub fn with_test_school() -> Self {
        let store = Store {
            school: School::demo(),
            sample: true,
            ..Store::default()
        };
        Self::new(&serde_json::to_string(&store).unwrap())
    }
    pub fn new(saved: &str) -> Self {
        let mut obj = Self::default();
        let mut init = clock();
        init.v = saved.into();
        if let Err(e) = obj.app.act(&init) {
            obj.load_failed = true;
            obj.toast = e;
            init.v.clear();
            let _ = obj.app.act(&init);
        }
        if saved.is_empty() {
            obj.app.db.report.model = 1;
            obj.app.db.report.date = obj.app.date.clone()
        }
        obj.home_date = calendar::Date::parse(&init.date).unwrap();
        obj.prepare();
        obj
    }
    pub(crate) fn dark(&self) -> bool {
        if self.app.db.auto {
            self.system_dark
        } else {
            self.app.db.dark
        }
    }
    pub fn snapshot(&self) -> String {
        serde_json::to_string(&self.app.db).unwrap()
    }
    pub fn dirty(&self) -> bool {
        self.app.save
    }
    pub fn saved(&mut self) {
        self.app.save = false;
        self.emergency = None
    }
    pub fn busy(&self) -> bool {
        matches!(self.app.modal.as_str(), "running" | "trial")
    }
    pub(crate) fn displayed_pages(&self) -> &[reports::Page] {
        self.report_pages
            .get_or_init(|| self.report_for(self.app.modal == "print"))
    }
    pub(crate) fn active_report_page(&self) -> Option<&reports::Page> {
        self.report_pages.get()?.first()
    }
    pub fn report(&self) -> Vec<reports::Page> {
        self.report_for(true)
    }
    fn report_for(&self, printing: bool) -> Vec<reports::Page> {
        let mut options = self.app.db.report.clone();
        options.by_section &= printing;
        let a = &self.app;
        reports::build(
            a.a(),
            if a.report == "library" {
                "all"
            } else {
                &a.report
            },
            if a.report == "teacher" { a.t } else { a.c },
            &options,
        )
    }
    pub fn import(&mut self, s: &str) {
        self.event("import", s)
    }
    pub fn message(&mut self, s: &str) {
        self.toast = s.to_string()
    }
    pub fn dismiss(&mut self) {
        self.toast.clear()
    }
    pub fn tap(&mut self, x: f32, y: f32) {
        self.release_tap((x, y), (x, y));
    }
    pub(crate) fn release_tap(&mut self, start: (f32, f32), end: (f32, f32)) {
        let action = |(x, y)| {
            self.hits
                .iter()
                .rev()
                .find(|(r, _)| r.contains(x, y))
                .map(|(_, cmd)| cmd)
        };
        if let Some(cmd) = action(end) {
            if !cmd.is_empty() && (start == end || action(start) == Some(cmd)) {
                self.dispatch(&cmd.clone());
            }
        }
    }
    pub(crate) fn invalidate_page(&mut self) {
        self.bars = [None, None];
        self.previews.take();
        self.strip = None;
        self.report_pages.take();
    }
    pub fn drag(&mut self, dx: f32, dy: f32) {
        if self.quick.is_none()
            && self.editor.is_none()
            && self.dropdown.is_empty()
            && self.app.modal != "output"
        {
            self.y = (self.y - dy).clamp(0., self.height);
            let next_x = (self.x + dx).clamp(0., self.width);
            self.horizontal_drag |= next_x != self.x;
            self.x = next_x
        }
    }
    // Hide the animation only. Search and manual pause are independent of the surface.
    #[cfg(any(target_os = "android", test))]
    pub(crate) fn search_visibility(&mut self, visible: bool) {
        if !visible {
            if let Some(walk) = self.review_data.as_mut() {
                walk.deadline = None;
            }
        }
    }
    pub(crate) fn auto_trial(&self) -> bool {
        self.app.modal == "result" && self.app.auto_trial
    }
    pub fn tick(&mut self) {
        if self.busy() || self.auto_trial() {
            self.event("tick", "")
        }
    }
    pub(crate) fn event(&mut self, act: &str, value: &str) {
        self.invalidate_page();
        let prev = (
            self.app.page.clone(),
            self.app.modal.clone(),
            self.app.report.clone(),
            self.app.swap,
        );
        self.app.notice.clear();
        self.app.effect.clear();
        let mut e = Event {
            act: act.into(),
            v: value.into(),
            form: std::mem::take(&mut self.form),
            ..Default::default()
        };
        let result = self.app.act(&e);
        #[cfg(any(target_os = "android", feature = "host-highs"))]
        if self.app.modal != "running" {
            self.app.boost.worker = None;
            self.app.boost.frozen = None;
            self.app.native_job = None;
        }
        self.form = std::mem::take(&mut e.form);
        if let Err(msg) = result {
            self.toast = msg;
            return;
        }
        if self.app.swap != prev.3 {
            self.refresh_targets();
        }
        if matches!(act, "fresh" | "applyimport") && self.emergency.is_none() {
            self.emergency = self
                .app
                .history
                .last()
                .and_then(|v| serde_json::to_string(v).ok());
        }
        if !self.app.notice.is_empty() {
            self.toast = self.app.notice.clone()
        }
        if self.app.effect == "export" {
            self.outgoing = Some(Download {
                name: "Jadwali-backup.json".into(),
                data: std::mem::take(&mut self.app.file).into_bytes(),
                view: false,
            })
        }
        let page = prev.0 != self.app.page
            || prev.2 != self.app.report
            || act.starts_with("nav:")
            || act.starts_with("rep:");
        let modal = prev.1 != self.app.modal;
        if modal && self.app.modal != "walk" {
            self.prepare_review();
        }
        if page {
            self.full = false;
            self.magnify = 0;
            self.old_scroll = (0., 0.);
            self.x = 0.;
            self.y = 0.
        }
        if modal && !page {
            if prev.1.is_empty() {
                self.old_scroll = (self.x, self.y)
            }
            (self.x, self.y) = if self.app.modal.is_empty() || self.app.modal == "output" {
                self.old_scroll
            } else {
                (0., 0.)
            }
        }
        if act.starts_with("rep:") || act == "nav:reports" {
            let name = &self.app.report;
            self.app.db.report.paper = if name == "allocations" {
                1
            } else if name == "all" || name == "library" {
                2
            } else {
                0
            };
            self.report_undo = false;
            if name == "teacher" {
                let a = self.app.a();
                self.app.t = reports::people(a)
                    .into_iter()
                    .find(|&t| a.lessons.iter().any(|l| l.t == t))
                    .or_else(|| reports::people(a).first().copied())
                    .unwrap_or(0);
            } else if name == "class" {
                let a = self.app.a();
                self.app.c = a.lessons.iter().map(|l| l.c).min().unwrap_or(0);
            }
        }
        if act.starts_with("move:")
            && self.app.page == "reports"
            && self.app.notice == "تم نقل الحصص"
        {
            self.report_undo = true;
            self.message("تم تبديل الحصتين وتحديث التقرير والجدول النشط.")
        } else if matches!(act, "undo" | "redo") || self.app.page != "reports" {
            self.report_undo = false
        }
        if act == "checkdist" {
            self.form
                .insert("depth".into(), [12, 54, 90][self.app.budget].to_string());
        }
        if act.starts_with("method:") {
            self.form
                .insert("mode".into(), self.app.priority.to_string());
        }
        if page
            || modal && self.app.modal.is_empty()
            || matches!(act, "undo" | "redo" | "reset-limits")
            || self.app.page == "availability" && matches!(act, "t" | "scope-s" | "scope-c")
        {
            self.prepare()
        } else if modal
            && !matches!(
                self.app.modal.as_str(),
                "preflight" | "running" | "paused" | "result" | "advice" | "trial"
            )
        {
            self.prepare()
        }
    }
    pub fn dispatch(&mut self, cmd: &str) {
        if self.editor.is_some() {
            if cmd == "back" || cmd == "close" {
                self.finish_edit(None);
            }
            return;
        }
        self.invalidate_page();
        if self.app.db.auto {
            self.app.db.dark = self.system_dark;
        }
        self.toast.clear();
        if self.quick.is_some() || cmd.starts_with("hold:") {
            self.quick_action(cmd);
            return;
        }
        let v = cmd.split(':').collect::<Vec<_>>();
        let part = |i| v.get(i).copied().unwrap_or("");
        let k = part(1);
        let val = part(2);
        let key = part(0);
        if !self.dropdown.is_empty() {
            self.dropdown.clear();
            if matches!(key, "dismissdrop" | "back") {
                return;
            }
        }
        match key {
            "template" if self.app.page == "classes" => {
                let Some(grade) = k
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| self.app.db.empty_template(n))
                    .map(str::to_owned)
                else {
                    return;
                };
                self.event("open:gradeform:new", "");
                self.form.insert("name".into(), grade);
                self.form.insert("template".into(), "1".into());
            }
            "walk" => self.walk_command(k, std::time::Instant::now()),
            "inherited" => self.message(match k {
                "كل الأيام" => "هذا المنع يسري على جميع الأيام. اختر «جميع الأيام» لتعديله.",
                "كل الصفوف" => {
                    "هذا المنع يسري على جميع الصفوف. اختر «جميع الصفوف» لتعديله."
                }
                _ => "اختر «جميع الصفوف» و«جميع الأيام» لتعديل المنع العام.",
            }),
            "drop" => {
                self.dropdown = k.into();
                self.dropdown_page = 0;
            }
            "drop-page" => {
                self.dropdown = k.into();
                self.dropdown_page = num(val);
            }
            "unfold" => {
                self.form.remove("banclass");
                self.form.remove("banday");
                self.event(cmd, "");
            }
            "" => {}
            "back" => {
                if self.busy() || self.app.modal == "paused" {
                    self.event("stop", "")
                } else if self.app.modal == "print" {
                    self.event("open:output", "")
                } else if self.app.modal == "blocked" {
                    self.dispatch("retry")
                } else if self.app.modal == "walk" {
                    if let Some(data) = &self.review_data {
                        self.event(&format!("open:{}", data.origin), "");
                    } else {
                        self.event("close", "");
                    }
                } else if self.app.modal == "changes"
                    || matches!(self.app.modal.as_str(), "why" | "advice")
                        && self.app.candidate.is_some()
                {
                    self.event("open:result", "")
                } else if !self.app.modal.is_empty() || self.app.swap.is_some() {
                    self.event("close", "")
                } else if self.full {
                    self.dispatch("full")
                } else if self.app.page == "reports" && self.app.report != "library" {
                    self.event("rep:library", "")
                } else if self.app.page == "home" {
                    self.exit = true
                } else {
                    self.event("back", "")
                }
            }
            "counter" => {
                let max = num(part(3)).min(12);
                let current = n(&self.form, k);
                let next = if val == "1" {
                    (current + 1).min(max)
                } else {
                    current.saturating_sub(1)
                };
                self.form.insert(k.to_owned(), next.to_string());
                if k == "d0" {
                    self.form.insert("touched_d0".into(), "1".into());
                }
            }
            "matrix-x" => self.x = k.parse::<f32>().unwrap_or(0.).clamp(0., self.width),
            "edit" => {
                self.begin_edit(k);
                if self.inline_search() {
                    self.y = 0.;
                }
            }
            "reset-query" if matches!(k, "filter" | "q") => {
                self.form.remove(k);
                self.y = 0.;
                self.begin_edit(k);
            }
            #[cfg(target_os = "android")]
            "open" if k == "search" => {
                self.event("open:search", "");
                self.begin_edit("q");
            }
            "set" => {
                if self.app.page == "distribute" && self.app.modal.is_empty() {
                    match k {
                        "budget" => self.app.budget = num(val).min(2),
                        "mode" => self.app.priority = num(val).min(3),
                        _ => {}
                    }
                }
                self.form.insert(k.to_string(), val.to_string());
            }
            "grade" if self.app.modal.starts_with("teacher:") => {
                let s = num(k);
                if s >= self.app.a().subjects.len() {
                    return;
                }
                let all = format!("all{s}");
                let count = self.app.a().classes.len();
                if val == "all" {
                    if self.form.remove(&all).is_none() {
                        self.form.insert(all.clone(), "1".into());
                    }
                } else {
                    let Some((_, group)) = self
                        .app
                        .a()
                        .grade_groups()
                        .into_iter()
                        .find(|(_, v)| v[0] == num(val))
                    else {
                        return;
                    };
                    if self.form.remove(&all).is_some() {
                        for c in 0..count {
                            self.form.insert(format!("pair{c}_{s}"), "1".into());
                        }
                    }
                    let remove = group
                        .iter()
                        .all(|c| self.form.contains_key(&format!("pair{c}_{s}")));
                    for c in group {
                        let key = format!("pair{c}_{s}");
                        if remove {
                            self.form.remove(&key);
                        } else {
                            self.form.insert(key, "1".into());
                        }
                    }
                }
                let selected = format!("s{s}");
                if self.form.contains_key(&all)
                    || (0..count).any(|c| self.form.contains_key(&format!("pair{c}_{s}")))
                {
                    self.form.insert(selected, "1".into());
                } else {
                    self.form.remove(&selected);
                }
            }
            "swatch" if self.app.modal == "look" => {
                if field(&self.form, "palette") == k {
                    self.form.remove("palette");
                } else {
                    self.form.insert("palette".into(), k.into());
                }
            }
            "paint" if self.app.modal == "look" => {
                if let Some(c) = theme::SWATCHES.get(num(val)) {
                    self.form.insert(format!("col{k}"), format!("#{c:06x}"));
                    self.form.remove("palette");
                }
            }
            "flip" => {
                if self.form.remove(k).is_none() {
                    self.form.insert(k.into(), "1".into());
                }
            }
            "unselect" => self.form.retain(|key, _| !key.starts_with("chosen")),
            "availability-set" => {
                self.event(cmd, "");
                self.prepare();
            }
            "select-day" | "select-period" | "select-slot" if self.app.page == "availability" => {
                let id = num(k);
                let a = self.app.a();
                let keys=a.days.iter().flat_map(|&d| (0..a.periods).map(move |p|d*16+p))
                    .filter(|&slot| match key {
                        "select-day"=>slot/16==id,
                        "select-period"=>slot%16==id,
                        _=>slot==id
                    } && !self.app.availability(slot).1)
                    .map(|slot|format!("chosen{slot}")).collect::<Vec<_>>();
                let clear = keys.iter().all(|name| self.form.contains_key(name));
                for name in keys {
                    if clear {
                        self.form.remove(&name);
                    } else {
                        self.form.insert(name, "1".into());
                    }
                }
            }
            "option" => {
                let o = &mut self.app.db.report;
                match k {
                    "model" => {
                        o.model = num(val).clamp(1, 6);
                        self.app.swap = None;
                        self.refresh_targets();
                        self.app.swap_mode = false;
                    }
                    "sections" => o.by_section = val == "1",
                    "paper" => o.paper = num(val).min(2),
                    "weeks" => o.weeks = num(val).clamp(1, 4),
                    "format" => o.format = num(val).min(3),
                    _ => o.template = !o.template,
                }
                self.app.save = true;
                self.x = 0.;
                if self.app.modal == "weeks" {
                    self.event("close", "")
                }
            }
            "document" => {
                let o = &mut self.app.db.report;
                o.number = field(&self.form, "number").into();
                o.date = field(&self.form, "date").into();
                o.manager = field(&self.form, "manager").into();
                self.app.save = true;
                self.event("close", "");
                self.message("حُفظت بيانات المستند")
            }
            "pickdate" => {
                if let Some(date) = calendar::Date::parse(field(&self.form, "home_date"))
                    .filter(|d| (1900..=2200).contains(&d.0))
                {
                    self.home_date = date;
                    self.event("close", "")
                } else {
                    self.message("أدخل تاريخًا صحيحًا بين عامي ١٩٠٠ و٢٢٠٠")
                }
            }
            "shift-day" => {
                let next = self.home_date.shift(if k == "next" { 1 } else { -1 });
                if (1900..=2200).contains(&next.0) {
                    self.home_date = next;
                    self.x = 0.;
                }
            }
            "weekday" => {
                self.x = 0.;
                self.y = 0.;
                if k == "today" {
                    self.home_date = calendar::Date::parse(&self.app.date).unwrap()
                } else {
                    self.home_date = self.home_date.at(num(k).min(6))
                }
                if !self.app.modal.is_empty() {
                    self.event("close", "")
                }
            }
            "openfull" => {
                self.event("rep:all", "");
                self.full = true;
            }
            "full" => {
                self.full = !self.full;
                self.y = 0.;
                self.x = 0.;
                self.app.swap = None;
                self.refresh_targets();
                self.app.swap_mode = false;
            }
            "preview" => {
                self.magnify = 0;
                self.event("open:print", "")
            }
            "bigger" => self.magnify = (self.magnify + 1).min(7),
            "smaller" => self.magnify = self.magnify.saturating_sub(1),
            "value" => {
                self.event(k, val);
                if self.app.modal.starts_with("pick:") {
                    self.event("close", "")
                }
            }
            "write" => {
                let pages = self.report();
                let opt = &self.app.db.report;
                let idx = opt.format;
                let res = match idx {
                    0 => Ok(document::pdf(&pages, opt)),
                    1 => office::word(&pages, opt),
                    2 => office::excel(&pages, opt),
                    _ => Ok(reports::csv(&pages)),
                };
                match res {
                    Ok(data) => {
                        self.outgoing = Some(Download {
                            name: format!("Jadwali-{}.{}", self.app.report, EXT[idx]),
                            data,
                            view: k == "view",
                        });
                        self.event("close", "")
                    }
                    Err(m) => self.toast = m,
                }
            }
            "sim" => {
                self.event("nav:whatif", "");
                self.form.insert("kind".into(), k.into());
                self.form.insert("s".into(), val.into());
            }
            "scenario" => {
                self.form.insert(
                    "mode".into(),
                    if n(&self.form, "kind") == 2 { "1" } else { "0" }.into(),
                );
                self.event(cmd, "")
            }
            "recover" => self.recover = true,
            "pickbackup" => self.request_picker = true,
            "read" => self.request_import = true,
            "retry" => {
                let pair = self.app.swap;
                self.event("close", "");
                self.app.swap = pair;
                self.refresh_targets();
            }
            "cell"
                if self.app.modal.is_empty()
                    && self.app.swap.is_some_and(|(c, _)| c == num(k))
                    && self.lift_targets.contains(&num(val)) =>
            {
                self.offer_lift(num(val));
            }
            "cell" if self.app.page == "week" && self.app.swap.is_some() => {
                self.event(cmd, "");
                if !self.toast.is_empty() && self.app.swap.is_some() {
                    self.problem = std::mem::take(&mut self.toast);
                    self.event("open:blocked", "");
                }
            }
            "cell" if self.app.page == "reports" => {
                if self.app.swap.is_none() {
                    self.app.swap_mode = true;
                    self.event(cmd, "");
                    if self.app.swap.is_some()
                        && self.targets.is_empty()
                        && self.lift_targets.is_empty()
                    {
                        self.message("لا توجد حصص متاحة للتبديل")
                    }
                } else {
                    self.event(&format!("move:{k}:{val}"), "");
                    if self.app.swap.is_some() && !self.toast.is_empty() {
                        self.problem = std::mem::take(&mut self.toast);
                        self.event("open:blocked", "")
                    }
                }
            }
            "submit" => {
                let act = self.app.modal.clone();
                self.event(&act, "")
            }
            "repair-limits" => {
                self.event("nav:distribute", "");
                self.event("method:2", "");
                self.form.insert("mode".into(), "0".into());
                self.event("checkdist", "");
            }
            "repairweek" => {
                self.event("method:2", "");
                self.event("checkdist", "");
            }
            "comparesearch" => {
                self.form.insert("mode".into(), "3".into());
                self.event("open:deep", "");
            }
            "deepsearch" => {
                self.form.insert("depth".into(), "54".into());
                self.event("start", "")
            }
            "dark" if self.app.db.auto => {
                self.app.db.dark = self.system_dark;
                self.event(cmd, "");
            }
            "theme" => self.event(cmd, if self.system_dark { "1" } else { "0" }),
            _ => self.event(cmd, ""),
        }
    }
    fn draw_bars(&mut self, b: &mut Board) {
        if self.full || self.app.page == "availability" || b.h < 345. {
            self.chrome(b);
            return;
        }
        let expanded = self.app.page == "home" && self.y < 172.;
        let key = (b.w, b.h, b.scale, b.dark, expanded);
        let top = if expanded { 234. } else { 62. };
        let width = b.px.width();
        let height = ((top + 102.) * b.scale).ceil() as u32;
        if !self.bars[expanded as usize]
            .as_ref()
            .is_some_and(|bars| bars.key == key)
        {
            let Some(px) = Pixmap::new(width, height) else {
                self.chrome(b);
                return;
            };
            let screen = std::mem::replace(&mut b.px, px);
            let hits = std::mem::take(&mut b.hits);
            let y = self.y;
            if expanded {
                self.y = 0.;
            }
            b.h = height as f32 / b.scale;
            self.chrome(b);
            self.y = y;
            b.h = key.1;
            self.bars[expanded as usize] = Some(Bars {
                key,
                pixels: std::mem::replace(&mut b.px, screen),
                hits: std::mem::replace(&mut b.hits, hits),
            });
        }
        let cache = self.bars[expanded as usize].as_ref().unwrap();
        let offset = if expanded {
            (self.y * b.scale).round() as u32
        } else {
            0
        };
        let stride = width as usize * 4;
        let raw = cache.pixels.data();
        let mut paint = |from: u32, to: u32, n: u32, opaque: bool| {
            if n == 0 {
                return;
            }
            let start = from as usize * stride;
            let len = n as usize * stride;
            let data = &raw[start..start + len];
            if opaque {
                let dst = to as usize * stride;
                b.px.data_mut()[dst..dst + len].copy_from_slice(data);
            } else if let Some(pix) = tiny_skia::PixmapRef::from_bytes(data, width, n) {
                b.px.draw_pixmap(
                    0,
                    to as i32,
                    pix,
                    &Default::default(),
                    tiny_skia::Transform::identity(),
                    None,
                );
            }
        };
        let fixed = if expanded {
            (62. * b.scale).round() as u32
        } else {
            0
        };
        let bottom = (top * b.scale).ceil() as u32;
        paint(0, 0, fixed, true);
        let next = (fixed + offset).min(bottom);
        let solid = bottom
            .saturating_sub((29. * b.scale).ceil() as u32)
            .max(next);
        paint(next, fixed, solid - next, true);
        paint(solid, solid - offset, bottom - solid, false);
        let nav = (93. * b.scale).floor() as u32;
        let dst = (key.1 * b.scale).round() as u32;
        paint(height - nav, dst - nav, nav, true);
        let virtual_h = height as f32 / b.scale;
        for &(mut rect, ref action) in &cache.hits {
            if rect.1 >= virtual_h - 93.1 {
                rect.1 += b.h - virtual_h;
            } else if expanded {
                if rect.1 == 0. && rect.3 == 234. {
                    rect.3 -= self.y;
                } else if rect.1 >= 62. {
                    rect.1 -= self.y;
                    let clip = (62. - rect.1).max(0.);
                    rect.1 += clip;
                    rect.3 -= clip;
                    if rect.3 <= 0. {
                        continue;
                    }
                }
            }
            b.hit(rect, action.clone());
        }
    }
    // On a long swipe most of the old strip is still on screen. Slide the
    // common scanlines, rasterize just the newly exposed band and keep
    // complete button rectangles, including the ones crossing the join.
    fn extend_strip(&mut self, b: &mut Board, old: &mut ScrollStrip, base: f32) -> bool {
        let delta = ((base - old.base) * b.scale).round() as i32;
        let gap = delta.unsigned_abs();
        let total = old.pixels.height();
        if gap == 0 || gap > total / 2 {
            return false;
        }
        let down = delta > 0;
        let width = old.pixels.width();
        let offset = if down { total - gap } else { 0 };
        let Some(buffer) = Pixmap::new(width, gap) else {
            return false;
        };
        let screen = std::mem::replace(&mut b.px, buffer);
        b.px.fill(col(b.bg));
        let y = self.y;
        self.y = base + offset as f32 / b.scale;
        b.h = gap as f32 / b.scale;
        let (_, wide) = self.scroll_content(b);
        self.y = y;
        b.h = old.key.1;
        let band = std::mem::replace(&mut b.px, screen);
        let stride = width as usize * 4;
        let skip = gap as usize * stride;
        let dst = old.pixels.data_mut();
        let keep = dst.len() - skip;
        if down {
            dst.copy_within(skip.., 0);
            dst[keep..].copy_from_slice(band.data());
        } else {
            dst.copy_within(..keep, skip);
            dst[..skip].copy_from_slice(band.data());
        }
        let shift = -delta as f32 / b.scale;
        let end = total as f32 / b.scale;
        let join = if down { offset as f32 / b.scale } else { shift };
        old.hits.retain_mut(|(r, _)| {
            r.1 += shift;
            r.1 + r.3 > 0. && r.1 < end && if down { r.1 < join } else { r.1 >= join }
        });
        for (mut rect, command) in b.hits.drain(..) {
            if down {
                if rect.1 < 0. {
                    continue;
                }
                rect.1 += join;
            }
            old.hits.push((rect, command));
        }
        old.anchors = old.anchors.shifted(shift);
        old.base = base;
        old.wide = old.wide.max(wide);
        true
    }
    // The teacher form used to allocate and composite the entire sheet on
    // each move. Cache the fixed controls separately and scroll the rows
    // directly into the window, like the other long lists.
    fn teacher_phone(&mut self, b: &mut Board) -> (f32, f32) {
        b.bg = b.surface;
        b.radius = 12.;
        let size = self.scroll_page(b);
        let key = (b.w, b.h, b.scale, b.dark, false);
        let top = (b.viewport_h * 0.10).round();
        let rows = (((top + 62.) * b.scale).round() as u32).min(b.px.height());
        let bytes = (rows * b.px.width()) as usize * 4;
        if !self.bars[0].as_ref().is_some_and(|f| f.key == key) {
            let Some(header) = Pixmap::new(b.px.width(), rows) else {
                return size;
            };
            let screen = std::mem::replace(&mut b.px, header);
            let hits = std::mem::take(&mut b.hits);
            b.px.fill(col(b.bg));
            self.chrome(b);
            b.hits.clear();
            b.alpha(R(0., 0., b.w, top + 62.), 0., SCRIM, 112);
            b.hit(R(0., 0., b.w, top), "back");
            self.dialog_content(b, 2);
            self.bars[0] = Some(Bars {
                key,
                pixels: std::mem::replace(&mut b.px, screen),
                hits: std::mem::replace(&mut b.hits, hits),
            });
        }
        let frame = self.bars[0].as_ref().unwrap();
        b.px.data_mut()[..bytes].copy_from_slice(frame.pixels.data());
        b.hits.retain(|(r, _)| r.1 + r.3 > top + 62.);
        b.hits.extend(frame.hits.iter().cloned());
        size
    }
    fn scroll_content(&self, b: &mut Board) -> (f32, f32) {
        if self.app.modal.is_empty() {
            self.page(b)
        } else {
            self.dialog_content(b, 1)
        }
    }
    pub(crate) fn scroll_page(&mut self, b: &mut Board) -> (f32, f32) {
        let key = (b.w, b.h, b.scale, self.x, b.dark);
        let (width, height) = (b.px.width(), b.px.height());
        let available = (5_500_000 / width.max(1)).saturating_sub(height);
        let extra = (height / 2)
            .min((460. * b.scale).ceil() as u32)
            .min(available);
        // A vertical strip has no reuse across different x positions. While
        // panning across columns draw just the visible viewport, skipping
        // the oversized allocation, offscreen rows and full frame copy.
        if std::mem::take(&mut self.horizontal_drag) || extra < height / 16 {
            self.strip = None;
            b.px.fill(col(b.bg));
            return self.scroll_content(b);
        }
        let y = self.y;
        if !self.strip.as_ref().is_some_and(|s| {
            s.key == key && y >= s.base && ((y - s.base) * b.scale).round() <= extra as f32
        }) {
            let mut old = self.strip.take();
            let up = old.as_ref().is_some_and(|old| y < old.base);
            let base = ((y * b.scale - extra as f32 * (if up { 0.7 } else { 0.3 })).round()
                / b.scale)
                .max(0.);
            if old
                .as_mut()
                .is_some_and(|s| s.key == key && self.extend_strip(b, s, base))
            {
                self.strip = old;
            } else {
                let reusable = old
                    .filter(|s| s.pixels.width() == width && s.pixels.height() == height + extra)
                    .map(|s| s.pixels);
                let Some(strip) = reusable.or_else(|| Pixmap::new(width, height + extra)) else {
                    b.px.fill(col(b.bg));
                    return self.scroll_content(b);
                };
                let screen = std::mem::replace(&mut b.px, strip);
                b.px.fill(col(b.bg));
                self.y = base;
                b.h = (height + extra) as f32 / b.scale;
                let (bottom, wide) = self.scroll_content(b);
                self.y = y;
                b.h = key.1;
                self.strip = Some(ScrollStrip {
                    key,
                    base,
                    pixels: std::mem::replace(&mut b.px, screen),
                    hits: std::mem::take(&mut b.hits),
                    anchors: b.anchors,
                    bottom: bottom + base,
                    wide,
                });
            }
        }
        let strip = self.strip.as_ref().unwrap();
        let row = ((y - strip.base) * b.scale).round() as usize;
        let start = row * width as usize * 4;
        let end = start + b.px.data().len();
        b.px.data_mut()
            .copy_from_slice(&strip.pixels.data()[start..end]);
        b.anchors = strip.anchors.shifted(-(row as f32) / b.scale);
        for (r, action) in &strip.hits {
            let moved = R(r.0, r.1 - row as f32 / b.scale, r.2, r.3);
            if b.visible(moved) {
                b.hit(moved, action.clone());
            }
        }
        (strip.bottom - y, strip.wide)
    }
    // Android presents by copying to ANativeWindow. Reuse this buffer after
    // presentation instead of allocating and zeroing a full display per move.
    #[cfg(any(target_os = "android", test))]
    pub(crate) fn recycle_frame(&mut self, image: Pixmap) {
        self.recycled = Some(image);
    }
    pub fn render(&mut self, f: &mut Fonts, w: f32, h: f32, scale: f32) -> Pixmap {
        let mut b = Board::buffered_screen(f, w, h, scale, self.recycled.take());
        let db = &self.app.db;
        let dark = self.dark();
        let look = db.studio[dark as usize]
            .clone()
            .unwrap_or_else(|| Look::preset(dark));
        let cs = look
            .colors
            .map(|s| u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0));
        b.weight = db.font_weight;
        b.dark = dark;
        b.main = if db.hue > 0 && db.studio[dark as usize].is_none() {
            theme::PALETTE[db.hue].1
        } else {
            cs[0]
        };
        b.accent = if dark || db.hue == 0 || db.studio[dark as usize].is_some() {
            cs[1]
        } else {
            b.main
        };
        b.bg = cs[2];
        b.surface = cs[3];
        if db.hue != 0 && db.studio[dark as usize].is_none() {
            let palette = theme::PALETTE[db.hue];
            if dark {
                b.accent = palette.2
            } else {
                b.bg = palette.3;
                b.surface = palette.4
            }
        }
        b.ink = cs[4];
        b.muted = cs[5];
        b.edge = cs[6];
        if db.studio[dark as usize].is_some() {
            b.glyph = Some(cs[7]);
            b.selection = Some(cs[8]);
        }
        b.radius = look.radius as f32;
        b.zoom = db.scale as f32 / 100. * if db.large { 1.12 } else { 1. };
        let cache_dialog = matches!(
            self.app.modal.split(':').next(),
            Some("menu" | "changes" | "compare" | "teacher")
        );
        if !self.app.modal.is_empty() && !cache_dialog {
            b.px.fill(col(b.bg));
        }
        let (bottom, wide) = if self.app.modal == "print" {
            self.print_view(&mut b)
        } else if self.app.modal == "output" {
            let size = self.page(&mut b);
            self.chrome(&mut b);
            self.output(&mut b);
            size
        } else if self.app.modal.starts_with("teacher:") {
            if w <= 560. {
                self.teacher_phone(&mut b)
            } else {
                b.px.fill(col(b.bg));
                self.teacher_sheet(&mut b)
            }
        } else if cache_dialog {
            let size = self.scroll_page(&mut b);
            self.dialog_content(&mut b, 2);
            size
        } else if !self.app.modal.is_empty() {
            self.dialog(&mut b)
        } else {
            let size = self.scroll_page(&mut b);
            let top = self.fixed_swap_actions(&mut b);
            self.fixed_report_labels(&mut b, top);
            self.fixed_week_header(&mut b, top);
            self.fixed_matrix_header(&mut b, top);
            self.draw_bars(&mut b);
            size
        };
        self.height = (bottom + self.y - h
            + if self.app.modal == "print" {
                72.
            } else if self.app.page == "reports" {
                117.
            } else if self.full {
                26.
            } else {
                105.
            })
        .max(0.);
        // Even if a fitted grid barely fits, let its first row move up
        // below the toolbar. The anchor moves with the cached scroll strip.
        if self.app.modal.is_empty() {
            let header = b
                .anchors
                .labels
                .or(b.anchors.matrix)
                .or_else(|| b.anchors.week.map(|(y, _, _)| y));
            if let Some(y) = header {
                self.height = self.height.max((y + self.y - 62.).round());
            }
        }
        self.width = (wide - w).max(0.);
        if self.x > self.width + 0.5 || self.y > self.height + 0.5 {
            self.x = self.x.min(self.width);
            self.y = self.y.min(self.height);
            drop(b);
            return self.render(f, w, h, scale);
        }
        if !self.toast.is_empty() {
            let mut message = String::new();
            let mut used = 0;
            let width = ((w - 60.) / 7.).max(18.) as usize;
            for word in self.toast.split_whitespace() {
                let n = word.chars().count();
                if used != 0 {
                    if used + 1 + n > width {
                        message.push('\n');
                        used = 0;
                    } else {
                        message.push(' ');
                        used += 1;
                    }
                }
                message.push_str(word);
                used += n;
            }
            let height = 44. + (message.lines().count().saturating_sub(1).min(3) * 21) as f32;
            let r = R(19., h - 99. - height, w - 38., height);
            b.fill(r, 14., BRAND);
            b.mid(r.pad(8.), &message, 12., WHITE, false);
            b.hit(r, "")
        }
        if !self.dropdown.is_empty() {
            self.search_menu(&mut b);
        }
        if let Some(menu) = self.quick {
            self.quick_sheet(&mut b, menu);
        }
        self.hits = b.hits;
        b.px
    }
}
pub(crate) const GLYPHS: [u32; 19] = [
    0xe0f8, 0xe233, 0xe2b8, 0xe472, 0xe233, 0xe063, 0xe2a2, 0xe303, 0xe104, 0xe1fe, 0xe471, 0xe0da,
    0xe332, 0xe3ae, 0xe157, 0xe3e6, 0xe35a, 0xe104, 0xe24f,
];
pub(crate) fn item_title(a: &School, id: usize) -> String {
    match id {
        3 => ar(format!("{} معلماً · النصاب والاختصاصات", a.teachers.len())),
        4 => ar(format!("{} صفوف دراسية", a.classes.len())),
        5 => ar(format!("{} مواد · القيود والتفضيلات", a.subjects.len())),
        8 => ar(format!("{} حصة أسبوعية مطلوبة", a.want())),
        15 => ar(format!("{} · {} أيام دوام", a.name, a.days.len())),
        18 => "عدد الحصص لكل صف في اليوم".into(),
        16 => "توزيع جديد أو تحسين الجدول الحالي".into(),
        7 => "الأيام والحصص الممنوعة".into(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod interface_tests {
    use super::*;
    #[test]
    fn teacher_scroll_keeps_fields_and_reuses_visible_strip() {
        let mut u = Native::with_test_school();
        let mut f = Fonts::default();
        u.dispatch("nav:teachers");
        u.dispatch("open:teacher:0");
        u.dispatch("flip:expand2");
        let before = u.form.clone();
        let initial = u.render(&mut f, 390., 760., 1.);
        let p = u.strip.as_ref().unwrap().pixels.data().as_ptr();
        u.drag(0., -125.);
        u.render(&mut f, 390., 760., 1.);
        assert_eq!(u.y, 125.);
        assert_eq!(p, u.strip.as_ref().unwrap().pixels.data().as_ptr());
        for _ in 0..10 {
            u.drag(0., -115.);
            u.render(&mut f, 390., 760., 1.);
        }
        assert_eq!(u.y, u.height);
        u.drag(0., 5000.);
        let after = u.render(&mut f, 390., 760., 1.);
        assert_eq!(u.form, before);
        // Cropping the cached strip can round antialiased corners differently
        // by up to two levels in a single 8-bit channel.
        assert!(initial
            .data()
            .iter()
            .zip(after.data())
            .all(|(&a, &b)| a.abs_diff(b) <= 2));
    }
    #[test]
    fn search_filters_immediately_without_saving_or_closing_the_editor() {
        let mut u = Native::with_test_school();
        let mut f = Fonts::default();
        u.dispatch("nav:teachers");
        u.dispatch("edit:filter");
        assert!(u.live_query("سارة"));
        u.render(&mut f, 390., 844., 1.);
        assert!(u.hits.iter().any(|(_, c)| c == "open:teacher:0"));
        assert!(!u.hits.iter().any(|(_, c)| c == "open:teacher:1"));
        assert!(u.live_query("علي"));
        u.render(&mut f, 390., 844., 1.);
        assert!(!u.hits.iter().any(|(_, c)| c == "open:teacher:0"));
        assert!(u.hits.iter().any(|(_, c)| c == "open:teacher:1"));
        assert!(u.inline_search() && u.app.modal.is_empty());
        u.finish_edit(None);
        assert_eq!(field(&u.form, "filter"), "علي");
        u.dispatch("reset-query:filter");
        assert_eq!(field(&u.form, "filter"), "");
    }
}
