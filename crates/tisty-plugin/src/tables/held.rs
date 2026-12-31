//! What a cell or a sheet may say, read once: whoever holds one of these holds one that is well.

use jiff::civil::Date;
use serde::de::{Deserialize, Deserializer, Error, Visitor};
use url::Url;

use crate::manifest::hidden_or_reordering;

const LONGEST_NAME: usize = 31;
const LONGEST_WORDS: usize = 32_767;
const LONGEST_ADDRESS: usize = 2_000;
/// What fits over a cell.
const LONGEST_SHOWN: usize = 255;
const LARGEST_NUMBER: f64 = 9.99e307;
/// Programs do not agree on the days before it.
const FIRST_DAY: Date = jiff::civil::date(1900, 3, 1);
const COUNTED_FROM: Date = jiff::civil::date(1899, 12, 30);

/// As a program that keeps text in two bytes counts it.
fn long(text: &str) -> usize {
    text.encode_utf16().count()
}

macro_rules! read_from_words {
    ($($name:ident),+) => {$(
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
                let said = String::deserialize(from)?;
                Self::of(&said).ok_or_else(|| D::Error::custom(stringify!($name)))
            }
        }
    )+};
}

read_from_words!(SheetName, Moment, Address, Hue, Currency);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetName(String);

impl SheetName {
    pub fn of(said: &str) -> Option<Self> {
        let odd = |one: char| {
            one.is_control()
                || hidden_or_reordering(one)
                || "[]:*?/\\\u{fffe}\u{ffff}".contains(one)
        };
        let well = !said.trim().is_empty()
            && long(said) <= LONGEST_NAME
            && !said.contains(odd)
            && !said.starts_with('\'')
            && !said.ends_with('\'')
            // A program keeps it for itself.
            && !said.eq_ignore_ascii_case("history");
        well.then(|| Self(said.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Words(String),
    Number(f64),
    Is(bool),
    At(Moment),
}

impl Value {
    pub(super) fn words(said: &str) -> Option<Self> {
        let said = said.replace("\r\n", "\n").replace('\r', "\n");
        let odd = |one: char| {
            (one.is_control() && !matches!(one, '\n' | '\t'))
                || matches!(one, '\u{fffe}' | '\u{ffff}')
        };
        (long(&said) <= LONGEST_WORDS && !said.contains(odd)).then_some(Self::Words(said))
    }

    pub(super) fn number(said: f64) -> Option<Self> {
        // With what is added, there is no zero below zero.
        (said.abs() <= LARGEST_NUMBER).then_some(Self::Number(said + 0.0))
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Said;
        impl Visitor<'_> for Said {
            type Value = Value;

            fn expecting(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                to.write_str("words, a number, or yes or no")
            }

            fn visit_bool<E: Error>(self, said: bool) -> Result<Value, E> {
                Ok(Value::Is(said))
            }

            fn visit_i64<E: Error>(self, said: i64) -> Result<Value, E> {
                self.visit_f64(said as f64)
            }

            fn visit_u64<E: Error>(self, said: u64) -> Result<Value, E> {
                self.visit_f64(said as f64)
            }

            fn visit_f64<E: Error>(self, said: f64) -> Result<Value, E> {
                Value::number(said).ok_or_else(|| E::custom("number"))
            }

            fn visit_str<E: Error>(self, said: &str) -> Result<Value, E> {
                Value::words(said).ok_or_else(|| E::custom("words"))
            }
        }
        from.deserialize_any(Said)
    }
}

/// A day, or a time of one, with no place in the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub day: Date,
    /// Since the day began.
    pub minutes: Option<u16>,
}

impl Moment {
    pub fn of(said: &str) -> Option<Self> {
        let shape: String = said
            .chars()
            .map(|one| if one.is_ascii_digit() { '0' } else { one })
            .collect();
        let figures = |from: usize, to: usize| said.get(from..to)?.parse::<i16>().ok();
        let minutes = match shape.as_str() {
            "0000-00-00" => None,
            "0000-00-00T00:00" => {
                let (hour, minute) = (figures(11, 13)?, figures(14, 16)?);
                (hour < 24 && minute < 60).then_some(())?;
                Some(u16::try_from(hour * 60 + minute).ok()?)
            }
            _ => return None,
        };
        let part = |from: usize, to: usize| i8::try_from(figures(from, to)?).ok();
        let day = Date::new(figures(0, 4)?, part(5, 7)?, part(8, 10)?).ok()?;
        (day >= FIRST_DAY).then_some(Self { day, minutes })
    }

    /// The days since the one that tables count from, with what has gone of the last.
    pub fn counted(&self) -> f64 {
        let days = COUNTED_FROM.duration_until(self.day).as_hours() / 24;
        days as f64 + f64::from(self.minutes.unwrap_or(0)) / 1440.0
    }
}

/// Where a person goes when they follow it. It is written anew from what was read, never as it came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    to: String,
    shown: String,
}

impl Address {
    pub fn of(said: &str) -> Option<Self> {
        let odd = |one: char| one.is_control() || one.is_whitespace() || hidden_or_reordering(one);
        if said.contains(odd) {
            return None;
        }
        let read = Url::parse(said).ok()?;
        let to = read.as_str();
        // As much as a person needs to know where they go.
        let place = match read.scheme() {
            "http" | "https" => {
                let host = read.host_str().filter(|host| !host.is_empty())?;
                let nobody = read.username().is_empty() && read.password().is_none();
                nobody.then_some(())?;
                let port = read
                    .port()
                    .map_or_else(String::new, |port| format!(":{port}"));
                format!("{}://{host}{port}/", read.scheme())
            }
            "mailto" => {
                let bare = read.query().is_none() && read.fragment().is_none();
                (bare && is_a_mailbox(read.path())).then(|| to.to_owned())?
            }
            _ => return None,
        };
        (to.is_ascii() && to.starts_with(&place) && to.len() <= LONGEST_ADDRESS).then_some(())?;
        let shown = if to.len() <= LONGEST_SHOWN {
            to.to_owned()
        } else {
            (place.len() < LONGEST_SHOWN).then_some(())?;
            format!("{}…", to.get(..LONGEST_SHOWN - 1)?)
        };
        Some(Self {
            to: to.to_owned(),
            shown,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.to
    }

    /// What is said over it: all of it when it fits, or as much as fits with the whole place in sight.
    pub fn shown(&self) -> &str {
        &self.shown
    }
}

fn is_a_mailbox(said: &str) -> bool {
    let plain =
        |more: &'static str| move |one: char| one.is_ascii_alphanumeric() || more.contains(one);
    said.split_once('@').is_some_and(|(who, host)| {
        !who.is_empty()
            && !host.is_empty()
            && who.chars().all(plain("._+-"))
            && host.chars().all(plain(".-"))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hue([u8; 3]);

impl Hue {
    /// Of what leads somewhere.
    pub const LINKED: Self = Self([0x05, 0x63, 0xc1]);

    pub fn of(said: &str) -> Option<Self> {
        let figures = said.strip_prefix('#')?;
        let well = figures.len() == 6 && figures.bytes().all(|one| one.is_ascii_hexdigit());
        let [_, red, green, blue] = u32::from_str_radix(well.then_some(figures)?, 16)
            .ok()?
            .to_be_bytes();
        Some(Self([red, green, blue]))
    }

    pub fn figures(&self) -> String {
        let [red, green, blue] = self.0;
        format!("{red:02X}{green:02X}{blue:02X}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Currency([u8; 3]);

impl Currency {
    pub fn of(said: &str) -> Option<Self> {
        let letters: [u8; 3] = said.as_bytes().try_into().ok()?;
        letters
            .iter()
            .all(u8::is_ascii_uppercase)
            .then_some(Self(letters))
    }

    pub fn letters(&self) -> String {
        self.0.iter().map(|one| char::from(*one)).collect()
    }
}

#[cfg(feature = "contract")]
mod schema {
    use std::borrow::Cow;

    use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

    use super::{Address, Currency, Hue, LONGEST_ADDRESS, LONGEST_NAME, Moment, SheetName, Value};

    macro_rules! said_as {
        ($($name:ident => $schema:tt),+ $(,)?) => {$(
            impl JsonSchema for $name {
                fn inline_schema() -> bool {
                    true
                }

                fn schema_name() -> Cow<'static, str> {
                    stringify!($name).into()
                }

                fn json_schema(_: &mut SchemaGenerator) -> Schema {
                    json_schema!($schema)
                }
            }
        )+};
    }

    said_as! {
        SheetName => { "type": "string", "minLength": 1, "maxLength": LONGEST_NAME },
        Value => { "type": ["string", "number", "boolean"] },
        Moment => { "type": "string", "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}(T[0-9]{2}:[0-9]{2})?$" },
        Address => { "type": "string", "maxLength": LONGEST_ADDRESS },
        Hue => { "type": "string", "pattern": "^#[0-9A-Fa-f]{6}$" },
        Currency => { "type": "string", "pattern": "^[A-Z]{3}$" },
    }
}
