//! Streaming JSON readers that keep only the expected shape and skip anything else unstored.

use std::fmt;

use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

/// What to keep from one JSON value; every other shape gives `Out::default()`.
pub(crate) trait Pick<'de>: Sized {
    type Out: Default;

    fn string(self, _text: &str) -> Self::Out {
        Self::Out::default()
    }

    fn u64(self, _number: u64) -> Self::Out {
        Self::Out::default()
    }

    fn seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Out, A::Error> {
        skip_seq(seq)?;
        Ok(Self::Out::default())
    }

    fn map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Out, A::Error> {
        skip_map(map)?;
        Ok(Self::Out::default())
    }
}

pub(crate) fn skip_seq<'de, A: SeqAccess<'de>>(mut seq: A) -> Result<(), A::Error> {
    while seq.next_element::<IgnoredAny>()?.is_some() {}
    Ok(())
}

pub(crate) fn skip_map<'de, A: MapAccess<'de>>(mut map: A) -> Result<(), A::Error> {
    while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
    Ok(())
}

pub(crate) struct Lenient<P>(pub P);

impl<'de, P: Pick<'de>> DeserializeSeed<'de> for Lenient<P> {
    type Value = P::Out;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<P::Out, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de, P: Pick<'de>> Visitor<'de> for Lenient<P> {
    type Value = P::Out;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_bool<E>(self, _: bool) -> Result<P::Out, E> {
        Ok(P::Out::default())
    }

    fn visit_i64<E>(self, _: i64) -> Result<P::Out, E> {
        Ok(P::Out::default())
    }

    fn visit_u64<E>(self, number: u64) -> Result<P::Out, E> {
        Ok(self.0.u64(number))
    }

    fn visit_f64<E>(self, _: f64) -> Result<P::Out, E> {
        Ok(P::Out::default())
    }

    fn visit_str<E>(self, text: &str) -> Result<P::Out, E> {
        Ok(self.0.string(text))
    }

    fn visit_unit<E>(self) -> Result<P::Out, E> {
        Ok(P::Out::default())
    }

    fn visit_none<E>(self) -> Result<P::Out, E> {
        Ok(P::Out::default())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<P::Out, A::Error> {
        self.0.seq(seq)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<P::Out, A::Error> {
        self.0.map(map)
    }
}

/// A string.
pub(crate) struct Str;

impl Pick<'_> for Str {
    type Out = Option<String>;

    fn string(self, text: &str) -> Option<String> {
        Some(text.to_string())
    }
}

/// A string, or a list whose strings are joined as they are.
pub(crate) struct Text;

impl<'de> Pick<'de> for Text {
    type Out = Option<String>;

    fn string(self, text: &str) -> Option<String> {
        Some(text.to_string())
    }

    fn seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Option<String>, A::Error> {
        let mut joined = String::new();
        while let Some(item) = seq.next_element_seed(Lenient(Str))? {
            joined.push_str(&item.unwrap_or_default());
        }
        Ok(Some(joined))
    }
}

/// A non-negative integer.
pub(crate) struct U64;

impl Pick<'_> for U64 {
    type Out = Option<u64>;

    fn u64(self, number: u64) -> Option<u64> {
        Some(number)
    }
}

/// The string under one key of an object.
pub(crate) struct Field(pub &'static str);

impl<'de> Pick<'de> for Field {
    type Out = Option<String>;

    fn map<A: MapAccess<'de>>(self, mut map: A) -> Result<Option<String>, A::Error> {
        let mut found = None;
        while let Some(key) = map.next_key::<String>()? {
            if key == self.0 {
                found = map.next_value_seed(Lenient(Str))?;
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(found)
    }
}
