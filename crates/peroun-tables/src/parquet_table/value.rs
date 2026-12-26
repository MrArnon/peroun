use parquet::record::Field;
use serde_json::{Map, Number, Value};

use crate::model::float_text;

const HEX_MAX_BYTES: usize = 64;

/// How a top-level column's plain integers are shown, for units the record reader leaves raw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hint {
    Plain,
    TimestampNanos,
    TimeNanos,
}

pub(super) fn text(field: &Field, hint: Hint) -> Option<String> {
    Some(match field {
        Field::Null => return None,
        Field::Long(v) if hint == Hint::TimestampNanos => timestamp(*v, 1_000_000_000),
        Field::Long(v) if hint == Hint::TimeNanos => time(*v, 1_000_000_000),
        Field::Bool(v) => v.to_string(),
        Field::Byte(v) => v.to_string(),
        Field::Short(v) => v.to_string(),
        Field::Int(v) => v.to_string(),
        Field::Long(v) => v.to_string(),
        Field::UByte(v) => v.to_string(),
        Field::UShort(v) => v.to_string(),
        Field::UInt(v) => v.to_string(),
        Field::ULong(v) => v.to_string(),
        Field::Float16(v) => float32(v.to_f32()),
        Field::Float(v) => float32(*v),
        Field::Double(v) => float_text(*v),
        Field::Decimal(_) => decimal_text(field),
        Field::Str(v) => v.clone(),
        Field::Bytes(v) => hex(v.data()),
        Field::Date(v) => date(i64::from(*v)),
        Field::TimeMillis(v) => time(i64::from(*v), 1_000),
        Field::TimeMicros(v) => time(*v, 1_000_000),
        Field::TimestampMillis(v) => timestamp(*v, 1_000),
        Field::TimestampMicros(v) => timestamp(*v, 1_000_000),
        Field::Group(_) | Field::ListInternal(_) | Field::MapInternal(_) => json(field).to_string(),
    })
}

fn json(field: &Field) -> Value {
    match field {
        Field::Null => Value::Null,
        Field::Bool(v) => Value::Bool(*v),
        Field::Byte(v) => Value::from(*v),
        Field::Short(v) => Value::from(*v),
        Field::Int(v) => Value::from(*v),
        Field::Long(v) => Value::from(*v),
        Field::UByte(v) => Value::from(*v),
        Field::UShort(v) => Value::from(*v),
        Field::UInt(v) => Value::from(*v),
        Field::ULong(v) => Value::from(*v),
        Field::Float16(v) => float(widen(v.to_f32())),
        Field::Float(v) => float(widen(*v)),
        Field::Double(v) => float(*v),
        Field::Decimal(_) => decimal(decimal_text(field)),
        Field::Group(row) => Value::Object(
            row.get_column_iter()
                .map(|(name, value)| (name.clone(), json(value)))
                .collect(),
        ),
        Field::ListInternal(list) => Value::Array(list.elements().iter().map(json).collect()),
        Field::MapInternal(map) => {
            let mut object = Map::new();
            for (key, value) in map.entries() {
                let key = text(key, Hint::Plain).unwrap_or_else(|| "null".to_string());
                object.insert(key, json(value));
            }
            Value::Object(object)
        }
        _ => text(field, Hint::Plain).map_or(Value::Null, Value::String),
    }
}

fn float32(value: f32) -> String {
    let magnitude = value.abs();
    if magnitude != 0.0 && !(1e-5..1e16).contains(&magnitude) {
        format!("{value:e}")
    } else {
        format!("{value}")
    }
}

/// The `f64` nearest the shortest text of `value`, so 0.1 stays 0.1.
fn widen(value: f32) -> f64 {
    value.to_string().parse().unwrap_or(f64::from(value))
}

fn float(v: f64) -> Value {
    Number::from_f64(v).map_or_else(|| Value::String(v.to_string()), Value::Number)
}

/// The reader writes a scale-0 decimal with a trailing point.
fn decimal_text(field: &Field) -> String {
    let text = field.to_string();
    match text.strip_suffix('.') {
        Some(whole) => whole.to_string(),
        None => text,
    }
}

/// An integer when whole and in range, a number when an `f64` shows the same digits, else the
/// exact text.
fn decimal(text: String) -> Value {
    if let Ok(whole) = text.parse::<i64>() {
        return Value::from(whole);
    }
    let scale = text
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len());
    match text.parse::<f64>() {
        Ok(v) if format!("{v:.scale$}") == text => float(v),
        _ => Value::String(text),
    }
}

fn hex(bytes: &[u8]) -> String {
    let shown = &bytes[..bytes.len().min(HEX_MAX_BYTES)];
    let mut out = String::with_capacity(2 + 2 * shown.len() + 3);
    out.push_str("0x");
    for byte in shown {
        out.push_str(&format!("{byte:02x}"));
    }
    if bytes.len() > HEX_MAX_BYTES {
        out.push('…');
    }
    out
}

/// The proleptic Gregorian date `days` after 1970-01-01.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

fn date(days: i64) -> String {
    let (year, month, day) = civil(days);
    format!("{year:04}-{month:02}-{day:02}")
}

fn fraction(part: i64, per_second: i64) -> String {
    if part == 0 {
        return String::new();
    }
    let width = per_second.ilog10() as usize;
    let digits = format!("{part:0width$}");
    format!(".{}", digits.trim_end_matches('0'))
}

fn clock(seconds: i64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3_600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn time(value: i64, per_second: i64) -> String {
    let seconds = value.div_euclid(per_second);
    let part = value.rem_euclid(per_second);
    format!("{}{}", clock(seconds), fraction(part, per_second))
}

fn timestamp(value: i64, per_second: i64) -> String {
    let seconds = value.div_euclid(per_second);
    let part = value.rem_euclid(per_second);
    format!(
        "{} {}{}",
        date(seconds.div_euclid(86_400)),
        clock(seconds.rem_euclid(86_400)),
        fraction(part, per_second)
    )
}

#[cfg(test)]
mod tests {
    use parquet::data_type::{ByteArray, Decimal};

    use super::*;

    #[test]
    fn decimals_in_json_are_numbers_when_exact() {
        let field = |d| Field::Decimal(d);
        assert_eq!(
            json(&field(Decimal::from_i32(150, 5, 2))),
            serde_json::json!(1.5)
        );
        assert_eq!(json(&field(Decimal::from_i64(-7, 3, 0))).to_string(), "-7");
        assert_eq!(
            json(&field(Decimal::from_i64(-70, 3, 1))).to_string(),
            "-7.0"
        );
        let wide = ByteArray::from(vec![
            0x4b, 0x3b, 0x4c, 0xa8, 0x5a, 0x86, 0xc4, 0x7a, 0x09, 0x8a, 0x22, 0x3f, 0xff, 0xff,
            0xff, 0xff,
        ]);
        let text = decimal_text(&field(Decimal::from_bytes(wide.clone(), 38, 4)));
        assert_eq!(
            json(&field(Decimal::from_bytes(wide, 38, 4))),
            Value::String(text)
        );
    }

    #[test]
    fn a_whole_decimal_has_no_trailing_point() {
        let field = Field::Decimal(Decimal::from_i32(123, 5, 0));
        assert_eq!(text(&field, Hint::Plain).as_deref(), Some("123"));
    }
}
