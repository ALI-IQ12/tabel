//! One edit transaction. The system editor owns selection, composition and
//! clipboard operations. Only search fields stream intermediate IME updates.
use crate::{field, Native};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[repr(i32)]
pub enum InputKind {
    Text,
    Integer,
    Clock,
    Date,
    Search,
    Code,
}

#[derive(Debug)]
pub struct EditRequest {
    pub key: String,
    pub value: String,
    pub label: String,
    pub kind: InputKind,
}

fn indexed(key: &str, prefix: &str) -> bool {
    key.strip_prefix(prefix).is_some_and(|suffix| {
        !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit() || c == '_')
    })
}

fn describe(key: &str, modal: &str) -> (InputKind, &'static str) {
    use InputKind::*;
    match key {
        "q" | "filter" => (Search, "بحث"),
        "load" => (Integer, "النصاب الأسبوعي"),
        "max" | "cap" => (Integer, "الحد اليومي"),
        "chain" => (Integer, "أقصى حصص متتالية"),
        "periods" => (Integer, "عدد الحصص"),
        "length" => (Integer, "مدة الحصة بالدقائق"),
        "pause" => (Integer, "مدة الاستراحة"),
        "after" => (Integer, "الاستراحة بعد الحصة"),
        "radius" => (Integer, "استدارة الحواف"),
        "spacing" => (Integer, "التباعد"),
        "shadow" => (Integer, "الظل"),
        "name" => (
            Text,
            match modal.split(':').next().unwrap_or("") {
                "school" => "اسم المدرسة",
                "teacher" => "اسم المعلّم الكامل",
                "subject" => "اسم المادة",
                "snapshot" => "اسم النسخة",
                _ => "اسم الصف",
            },
        ),
        "manager" | "director" => (Text, "اسم المدير"),
        "city" => (Text, "المديرية"),
        "stage" => (Text, "المرحلة"),
        "year" => (Code, "العام الدراسي"),
        "number" => (Code, "رقم الجدول"),
        "code" => (
            Code,
            if modal.starts_with("teacher:") {
                "رمز المعلّم"
            } else {
                "الاسم المختصر"
            },
        ),
        "start" => (Clock, "بداية الدوام"),
        "home_date" | "date" => (Date, "التاريخ · سنة / شهر / يوم"),
        _ if indexed(key, "begin") => (Clock, "بداية الحصة"),
        _ if indexed(key, "end") => (Clock, "نهاية الحصة"),
        _ if indexed(key, "division") => (Text, "اسم الشعبة"),
        _ if indexed(key, "g") => (Integer, "النصاب لكل صف ومادة"),
        _ if indexed(key, "l") || indexed(key, "limit") || indexed(key, "d") => {
            (Integer, "عدد الحصص")
        }
        _ => (Text, "تعديل القيمة"),
    }
}

fn digit(ch: char) -> char {
    match ch {
        '٠'..='٩' => (b'0' + (ch as u32 - 0x660) as u8) as char,
        '۰'..='۹' => (b'0' + (ch as u32 - 0x6f0) as u8) as char,
        _ => ch,
    }
}
impl Native {
    pub(crate) fn begin_edit(&mut self, key: &str) {
        if key.is_empty() || indexed(key, "col") {
            return;
        }
        let (kind, label) = describe(key, &self.app.modal);
        self.editor = Some(EditRequest {
            key: key.into(),
            value: field(&self.form, key).to_owned(),
            label: label.into(),
            kind,
        });
    }
    pub fn edit_request(&self) -> Option<&EditRequest> {
        self.editor.as_ref()
    }
    pub(crate) fn inline_search(&self) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|e| e.kind == InputKind::Search)
    }
    #[cfg(any(test, target_os = "android"))]
    pub(crate) fn live_query(&mut self, text: &str) -> bool {
        let Some(e) = self.editor.as_ref().filter(|e| e.kind == InputKind::Search) else {
            return false;
        };
        if text.len() > 600
            || text.contains(['\n', '\r', '\0'])
            || field(&self.form, &e.key) == text
        {
            return false;
        }
        self.form.insert(e.key.clone(), text.to_owned());
        self.x = 0.;
        self.y = 0.;
        self.invalidate_page();
        true
    }
    pub fn finish_edit(&mut self, value: Option<&str>) {
        let Some(edit) = self.editor.take() else {
            return;
        };
        let Some(value) = value else {
            return;
        };
        let text = value.trim();
        let clean = match edit.kind {
            InputKind::Integer | InputKind::Clock | InputKind::Date => {
                text.chars().map(digit).collect::<String>()
            }
            _ => text.to_string(),
        };
        if clean.len() > 600 || clean.contains(['\r', '\n', '\0']) {
            self.message("النص طويل أو يحتوي على أسطر متعددة. لم يُحفظ التغيير.");
            return;
        }
        if edit.kind == InputKind::Integer && !clean.is_empty() && clean.parse::<usize>().is_err() {
            self.message("أدخل رقمًا صحيحًا. لم يُحفظ التغيير.");
            return;
        }
        self.form.insert(edit.key, clean);
        self.invalidate_page();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_text_is_committed_once_and_cancel_keeps_the_field() {
        let mut ui = Native::with_test_school();
        ui.dispatch("open:school");
        ui.dispatch("edit:name");
        assert_eq!(ui.edit_request().unwrap().kind, InputKind::Text);
        ui.finish_edit(Some("  مدرسة النّور ١٢ – A  "));
        ui.dispatch("edit:name");
        assert_eq!(ui.edit_request().unwrap().value, "مدرسة النّور ١٢ – A");
        ui.dispatch("back");
        ui.finish_edit(Some("stale"));
        assert_eq!(field(&ui.form, "name"), "مدرسة النّور ١٢ – A");
        ui.dispatch("edit:name");
        ui.finish_edit(Some(""));
        assert_eq!(field(&ui.form, "name"), "");
    }
    #[test]
    fn localized_digits_work_for_numbers_and_times() {
        let mut ui = Native::with_test_school();
        for (key, kind, input, expected) in [
            ("g2_1", InputKind::Integer, "٩", "9"),
            ("l0_1", InputKind::Integer, "۷", "7"),
            ("periods", InputKind::Integer, "٦", "6"),
            ("begin2", InputKind::Clock, "٠٧:٤۵", "07:45"),
            ("date", InputKind::Date, "٢٠٢٦/١٢/٢٧", "2026/12/27"),
            ("q", InputKind::Search, "عَلِيّ", "عَلِيّ"),
            ("division0", InputKind::Text, "أ", "أ"),
            ("code", InputKind::Code, "ج١١", "ج١١"),
        ] {
            ui.dispatch(&format!("edit:{key}"));
            assert_eq!(ui.edit_request().unwrap().kind, kind);
            ui.finish_edit(Some(input));
            assert_eq!(field(&ui.form, key), expected);
        }
        ui.dispatch("edit:col1");
        assert!(
            ui.edit_request().is_none(),
            "colour swatches never open the keyboard"
        );
        ui.dispatch("edit:periods");
        ui.finish_edit(Some("abc"));
        assert_eq!(field(&ui.form, "periods"), "6");
    }
}
