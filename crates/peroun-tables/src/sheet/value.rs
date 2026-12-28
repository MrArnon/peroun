//! Display text of spreadsheet values.

use std::borrow::Cow;

use calamine::{DataRef, ExcelDateTime};

use crate::model::float_text as float;

fn duration(seconds: i64) -> String {
    let sign = if seconds < 0 { "-" } else { "" };
    let s = seconds.unsigned_abs();
    format!("{sign}{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn date_time(value: &ExcelDateTime) -> String {
    if value.is_duration() {
        return duration((value.as_f64() * 86_400.0).round() as i64);
    }
    match value.as_datetime() {
        Some(stamp) => {
            let text = stamp.to_string();
            // Whole seconds, as the sheet shows them.
            let text = text.split('.').next().unwrap_or_default().to_string();
            match text.strip_suffix(" 00:00:00") {
                Some(day) => day.to_string(),
                None => text,
            }
        }
        None => float(value.as_f64()),
    }
}

/// `2026-12-26T18:00:00.5` as `2026-12-26 18:00:00`; a midnight time is left out.
fn iso_date(text: &str) -> String {
    let mut out: String = text.chars().take(19).collect();
    if out.len() > 10 && out.as_bytes()[10] == b'T' {
        out.replace_range(10..11, " ");
    }
    match out.strip_suffix(" 00:00:00") {
        Some(day) => day.to_string(),
        None => out,
    }
}

/// `PT18H30M00S` (with optional days and a sign) as `18:30:00`.
fn iso_duration(text: &str) -> String {
    let parsed = (|| {
        let (negative, rest) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let rest = rest.strip_prefix('P')?;
        let mut seconds = 0.0;
        let mut number = String::new();
        let mut in_time = false;
        for c in rest.chars() {
            match c {
                '0'..='9' | '.' => number.push(c),
                'T' if number.is_empty() => in_time = true,
                'D' | 'H' | 'M' | 'S' => {
                    let n: f64 = number.parse().ok()?;
                    number.clear();
                    seconds += n * match (c, in_time) {
                        ('D', false) => 86_400.0,
                        ('H', true) => 3_600.0,
                        ('M', true) => 60.0,
                        ('S', true) => 1.0,
                        _ => return None,
                    };
                }
                _ => return None,
            }
        }
        number
            .is_empty()
            .then_some(if negative { -seconds } else { seconds })
    })();
    parsed.map_or_else(|| text.to_string(), |s| duration(s.round() as i64))
}

fn non_empty(text: Cow<'_, str>) -> Option<Cow<'_, str>> {
    (!text.is_empty()).then_some(text)
}

pub(crate) fn text_of_ref<'a>(value: &'a DataRef<'_>) -> Option<Cow<'a, str>> {
    let text = match value {
        DataRef::Empty => return None,
        DataRef::Int(n) => Cow::Owned(n.to_string()),
        DataRef::Float(f) => Cow::Owned(float(*f)),
        DataRef::String(s) => Cow::Borrowed(s.as_str()),
        DataRef::SharedString(s) => Cow::Borrowed(*s),
        DataRef::Bool(b) => Cow::Borrowed(if *b { "TRUE" } else { "FALSE" }),
        DataRef::DateTime(d) => Cow::Owned(date_time(d)),
        DataRef::DateTimeIso(s) => Cow::Owned(iso_date(s)),
        DataRef::DurationIso(s) => Cow::Owned(iso_duration(s)),
        DataRef::Error(e) => Cow::Owned(e.to_string()),
    };
    non_empty(text)
}

#[cfg(feature = "reader")]
pub(crate) fn text_of(value: &calamine::Data) -> Option<Cow<'_, str>> {
    let text = match value {
        calamine::Data::Empty => return None,
        calamine::Data::Int(n) => Cow::Owned(n.to_string()),
        calamine::Data::Float(f) => Cow::Owned(float(*f)),
        calamine::Data::String(s) => Cow::Borrowed(s.as_str()),
        calamine::Data::Bool(b) => Cow::Borrowed(if *b { "TRUE" } else { "FALSE" }),
        calamine::Data::DateTime(d) => Cow::Owned(date_time(d)),
        calamine::Data::DateTimeIso(s) => Cow::Owned(iso_date(s)),
        calamine::Data::DurationIso(s) => Cow::Owned(iso_duration(s)),
        calamine::Data::Error(e) => Cow::Owned(e.to_string()),
    };
    non_empty(text)
}

#[cfg(test)]
mod tests {
    use calamine::{ExcelDateTime, ExcelDateTimeType};

    use super::{date_time, float};

    #[test]
    fn dates_show_whole_seconds_and_leave_out_midnight() {
        let at = |value| {
            date_time(&ExcelDateTime::new(
                value,
                ExcelDateTimeType::DateTime,
                false,
            ))
        };
        assert_eq!(at(46_382.0), "2026-12-26");
        assert_eq!(at(46_382.75), "2026-12-26 18:00:00");
        assert_eq!(at(46_382.75 + 0.5 / 86_400.0), "2026-12-26 18:00:00");
        assert_eq!(at(1.0), "1900-01-01");
    }

    #[test]
    fn floats_use_an_exponent_only_at_extreme_magnitudes() {
        assert_eq!(float(0.1), "0.1");
        assert_eq!(float(1234.5), "1234.5");
        assert_eq!(float(0.0), "0");
        assert_eq!(float(123_456_789_012_345.0), "123456789012345");
        assert_eq!(float(1e300), "1e300");
        assert_eq!(float(-1.5e-10), "-1.5e-10");
        for value in [1e300, -1.5e-10, 2.5e16, 7e-6] {
            assert_eq!(float(value).parse::<f64>().unwrap(), value);
        }
    }
}
