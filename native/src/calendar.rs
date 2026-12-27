//! Gregorian school dates. Sunday is column zero in both schedule views.
use crate::{model::DAYS, reports::ar};
#[derive(Clone, Copy, PartialEq, Debug, Eq, Default)]
pub(crate) struct Date(pub i32, pub u32, pub u32);
pub const MONTHS: [&str; 12] = [
    "كانون الثاني",
    "شباط",
    "آذار",
    "نيسان",
    "أيار",
    "حزيران",
    "تموز",
    "آب",
    "أيلول",
    "تشرين الأول",
    "تشرين الثاني",
    "كانون الأول",
];
fn length(y: i32, m: u32) -> u32 {
    match m {
        2 if y % 400 == 0 || y % 4 == 0 && y % 100 != 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
impl Date {
    pub fn parse(s: &str) -> Option<Self> {
        let s = s
            .trim()
            .chars()
            .map(|c| match c {
                '٠'..='٩' => char::from(b'0' + (c as u32 - 1632) as u8),
                '۰'..='۹' => char::from(b'0' + (c as u32 - 1776) as u8),
                _ => c,
            })
            .collect::<String>();
        let mut parts = s.split(['-', '.', '/']).collect::<Vec<_>>();
        if parts.len() != 3
            || parts
                .iter()
                .any(|s| s.is_empty() || s.len() > 4 || !s.bytes().all(|x| x.is_ascii_digit()))
        {
            return None;
        }
        if parts[0].len() != 4 {
            parts.reverse()
        }
        let y = parts[0].parse().ok()?;
        let m = parts[1].parse().ok()?;
        let d = parts[2].parse().ok()?;
        ((1000..9999).contains(&y) && (1..=12).contains(&m) && (1..=length(y, m)).contains(&d))
            .then_some(Self(y, m, d))
    }
    pub fn shift(self, n: i32) -> Self {
        let Self(mut y, mut m, day) = self;
        let mut d = day as i64 + n as i64;
        while d < 1 {
            if m == 1 {
                m = 12;
                y -= 1
            } else {
                m -= 1
            }
            d += length(y, m) as i64;
        }
        while d > length(y, m) as i64 {
            d -= length(y, m) as i64;
            if m == 12 {
                m = 1;
                y += 1
            } else {
                m += 1
            }
        }
        Self(y, m, d as u32)
    }
    pub fn day(self) -> usize {
        let y = self.0 - i32::from(self.1 < 3);
        ((y + y / 4 - y / 100
            + y / 400
            + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][self.1 as usize - 1]
            + self.2 as i32)
            % 7) as usize
    }
    pub fn at(self, day: usize) -> Self {
        self.shift(day as i32 - self.day() as i32)
    }
    pub fn stamp(self) -> String {
        format!("{:04}/{:02}/{:02}", self.0, self.1, self.2)
    }
    pub fn label(self) -> String {
        format!(
            "{} {} {}",
            DAYS[self.day()],
            ar(self.2),
            MONTHS[self.1 as usize - 1]
        )
    }
}
#[test]
fn sunday_week_and_rollover() {
    let leap = Date::parse("٢٩/٠٢/٢٠٢٤").unwrap();
    assert_eq!(leap.day(), 4);
    assert_eq!(leap.at(6), Date(2024, 3, 2));
    assert_eq!(leap.at(0), Date(2024, 2, 25));
    assert_eq!(Date(2026, 1, 1).at(0), Date(2025, 12, 28));
    assert!(Date::parse("٢٩/٠٢/٢١٠٠").is_none());
    assert_eq!(Date(1970, 1, 1).day(), 4);
}
