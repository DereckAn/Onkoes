//! The TV screen: page template and the timeline's hour range.

use askama::Template;

/// The part of the day the timeline shows, in minutes after midnight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayRange {
    pub start: u32,
    pub end: u32,
}

/// A full-hour line on the timeline, `top_pct` from the top (0–100).
#[derive(Debug, PartialEq)]
pub struct HourMark {
    pub label: String,
    pub top_pct: f32,
}

impl DayRange {
    /// From `DAY_START` / `DAY_END` values like "06:00" and "23:00".
    pub fn parse(start: &str, end: &str) -> Result<Self, String> {
        let (start, end) = (parse_hhmm(start)?, parse_hhmm(end)?);
        if end <= start {
            return Err("DAY_END must be later than DAY_START".into());
        }
        Ok(Self { start, end })
    }

    /// One mark per full hour inside the range.
    pub fn hour_marks(&self) -> Vec<HourMark> {
        let span = (self.end - self.start) as f32;
        (self.start.div_ceil(60)..=self.end / 60)
            .map(|h| HourMark {
                label: format!("{h:02}:00"),
                top_pct: (h * 60 - self.start) as f32 * 100.0 / span,
            })
            .collect()
    }
}

/// "06:00" or "6:00" -> minutes after midnight. "24:00" is allowed as an end.
fn parse_hhmm(s: &str) -> Result<u32, String> {
    let bad = || format!("expected a time like 06:00, got {s:?}");
    let (h, m) = s.trim().split_once(':').ok_or_else(bad)?;
    if m.len() != 2 || !h.chars().chain(m.chars()).all(|c| c.is_ascii_digit()) {
        return Err(bad());
    }
    let (h, m): (u32, u32) = (h.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?);
    if m > 59 || h > 24 || (h == 24 && m > 0) {
        return Err(bad());
    }
    Ok(h * 60 + m)
}

#[derive(Template)]
#[template(path = "tv.html")]
pub struct TvPage {
    pub day: DayRange,
    pub hours: Vec<HourMark>,
}

impl TvPage {
    pub fn new(day: DayRange) -> Self {
        Self {
            day,
            hours: day.hour_marks(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_times() {
        assert_eq!(parse_hhmm("06:00"), Ok(360));
        assert_eq!(parse_hhmm("6:30"), Ok(390));
        assert_eq!(parse_hhmm("24:00"), Ok(1440));
        for bad in ["", "6", "06:0", "25:00", "24:30", "12:60", "+6:00", "ab:cd"] {
            assert!(parse_hhmm(bad).is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn end_must_be_after_start() {
        assert!(DayRange::parse("23:00", "06:00").is_err());
        assert!(DayRange::parse("06:00", "06:00").is_err());
    }

    #[test]
    fn hour_marks_span_the_range() {
        let marks = DayRange::parse("06:00", "23:00").unwrap().hour_marks();
        assert_eq!(marks.len(), 18);
        assert_eq!(
            marks[0],
            HourMark {
                label: "06:00".into(),
                top_pct: 0.0
            }
        );
        assert_eq!(
            marks[17],
            HourMark {
                label: "23:00".into(),
                top_pct: 100.0
            }
        );
    }

    #[test]
    fn hour_marks_skip_partial_hours() {
        let marks = DayRange::parse("06:30", "08:00").unwrap().hour_marks();
        let labels: Vec<_> = marks.iter().map(|m| m.label.as_str()).collect();
        assert_eq!(labels, ["07:00", "08:00"]);
        assert!((marks[0].top_pct - 100.0 / 3.0).abs() < 1e-4);
    }
}
