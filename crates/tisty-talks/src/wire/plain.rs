//! Reads JSON as what it says and nothing else. The library's own reading takes some names for orders to itself, holds
//! whatever it is given, and of a name said twice keeps the last without a word.

use std::cell::Cell;
use std::fmt;

use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

/// What a line may take once read, near enough, in bytes.
const HELD_AT_MOST: usize = 128 * 1024 * 1024;
const EACH: usize = 40;
/// An object with anything in it takes a whole page of its own.
const EACH_OBJECT: usize = 650;

pub fn read(line: &[u8]) -> Option<Value> {
    let room = Cell::new(HELD_AT_MOST);
    let mut from = serde_json::Deserializer::from_slice(line);
    let read = Plain(&room).deserialize(&mut from).ok()?;
    from.end().ok()?;
    Some(read)
}

#[derive(Clone, Copy)]
struct Plain<'a>(&'a Cell<usize>);

impl Plain<'_> {
    fn takes<E: Error>(self, bytes: usize) -> Result<(), E> {
        let left = self.0.get().checked_sub(bytes);
        self.0.set(left.ok_or_else(|| E::custom("too much"))?);
        Ok(())
    }
}

impl<'de> DeserializeSeed<'de> for Plain<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<Value, D::Error> {
        from.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Plain<'_> {
    type Value = Value;

    fn expecting(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str("any JSON")
    }

    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E: Error>(self, it: bool) -> Result<Value, E> {
        Ok(it.into())
    }

    fn visit_i64<E: Error>(self, it: i64) -> Result<Value, E> {
        Ok(it.into())
    }

    fn visit_u64<E: Error>(self, it: u64) -> Result<Value, E> {
        Ok(it.into())
    }

    fn visit_f64<E: Error>(self, it: f64) -> Result<Value, E> {
        Ok(it.into())
    }

    fn visit_str<E: Error>(self, it: &str) -> Result<Value, E> {
        self.takes(it.len())?;
        Ok(it.into())
    }

    fn visit_string<E: Error>(self, it: String) -> Result<Value, E> {
        self.takes(it.len())?;
        Ok(it.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Value, A::Error> {
        let mut all = Vec::new();
        while let Some(one) = from.next_element_seed(self)? {
            self.takes(EACH)?;
            all.push(one);
        }
        Ok(all.into())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Value, A::Error> {
        let mut all = Map::new();
        while let Some(name) = from.next_key::<String>()? {
            let page = if all.is_empty() { EACH_OBJECT } else { EACH };
            self.takes(page + name.len())?;
            let said = from.next_value_seed(self)?;
            if all.insert(name, said).is_some() {
                return Err(A::Error::custom("a name said twice"));
            }
        }
        Ok(all.into())
    }
}
