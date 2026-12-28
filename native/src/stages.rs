//! Stage selection is a view preference. Only saved sections enter the school,
//! the solver and reports. In particular a suggestion never consumes capacity.
use crate::{
    model::{Class, Store},
    reports::grade,
    review::normalize,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Primary,
    Middle,
    Preparatory,
    Secondary,
}
pub const STAGES: [Stage; 4] = [
    Stage::Primary,
    Stage::Middle,
    Stage::Preparatory,
    Stage::Secondary,
];

pub(crate) struct GradeRow<'a> {
    pub title: &'a str,
    pub members: Vec<usize>,
    pub template: Option<usize>,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Primary => "الابتدائية",
            Self::Middle => "المتوسطة",
            Self::Preparatory => "الإعدادية",
            Self::Secondary => "الثانوية",
        }
    }
    pub fn templates(self) -> &'static [&'static str] {
        match self {
            Self::Primary => &[
                "الأول الابتدائي",
                "الثاني الابتدائي",
                "الثالث الابتدائي",
                "الرابع الابتدائي",
                "الخامس الابتدائي",
                "السادس الابتدائي",
            ],
            Self::Middle => &["الأول متوسط", "الثاني متوسط", "الثالث متوسط"],
            Self::Preparatory | Self::Secondary => &[],
        }
    }
    fn recognize(value: &str) -> Option<Self> {
        let s = normalize(value);
        if s.contains("ابتدائ") || s.contains("primary") {
            Some(Self::Primary)
        } else if s.contains("متوسط") || s.contains("middle") {
            Some(Self::Middle)
        } else if s.contains("اعداد") || s.contains("preparatory") {
            Some(Self::Preparatory)
        } else if s.contains("ثانوي") || s.contains("secondary") {
            Some(Self::Secondary)
        } else {
            None
        }
    }
    pub fn of(cl: &Class) -> Self {
        Self::recognize(&cl.stage)
            .or_else(|| Self::recognize(grade(&cl.name).0))
            .unwrap_or(Self::Primary)
    }
    pub(crate) fn same_grade(self, a: &str, b: &str) -> bool {
        a == b || self.slot(a).is_some_and(|j| self.slot(b) == Some(j))
    }
    fn slot(self, title: &str) -> Option<usize> {
        let value = normalize(grade(title).0);
        let base = match self {
            Self::Primary => value.strip_suffix(" ابتدائي"),
            Self::Middle => value
                .strip_suffix(" المتوسط")
                .or_else(|| value.strip_suffix(" متوسط")),
            _ => return None,
        }
        .unwrap_or(&value);
        self.templates()
            .iter()
            .position(|name| normalize(name.split_whitespace().next().unwrap_or("")) == base)
    }
}

impl Store {
    pub(crate) fn stage(&self) -> Stage {
        self.selected_stage
            .or_else(|| self.school.classes.first().map(Stage::of))
            .unwrap_or(Stage::Primary)
    }
    pub(crate) fn grade_rows(&self) -> Vec<GradeRow<'_>> {
        let stage = self.stage();
        let mut result: Vec<_> = stage
            .templates()
            .iter()
            .enumerate()
            .map(|(i, &title)| GradeRow {
                title,
                members: vec![],
                template: Some(i),
            })
            .collect();
        for (title, members) in self.school.grade_groups() {
            let class = &self.school.classes[members[0]];
            if Stage::of(class) != stage {
                continue;
            }
            if let Some(slot) = stage.slot(title) {
                if result[slot].members.is_empty() {
                    result[slot].members = members;
                    result[slot].template = None;
                    continue;
                }
            }
            result.push(GradeRow {
                title,
                members,
                template: None,
            });
        }
        result
    }
}
