//! Reads a table and counts it as it comes: one with too much stops at the first that is too many.

use std::cell::{Cell as Kept, RefCell};
use std::collections::HashSet;
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{Deserialize, DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};

use super::{
    Cell, CellSaid, Column, Format, Frozen, LONGEST, MOST_CELLS, MOST_COLUMNS, MOST_FORMATS,
    MOST_FROZEN, MOST_MERGED, MOST_NUMBERS, MOST_ROWS, MOST_SHEETS, Merged, Number, Odd, Sheet,
    SheetName, Table, Value,
};

impl Table {
    pub fn read(text: &str) -> Result<Self, Odd> {
        if text.len() > LONGEST * 4 || text.encode_utf16().count() > LONGEST {
            return Err(Odd::TooBig);
        }
        let count = Count::default();
        let mut from = serde_json::Deserializer::from_str(text);
        let read = As::new(&count)
            .deserialize(&mut from)
            .and_then(|table| from.end().map(|()| table));
        read.map_err(|_| match count.many.get() {
            true => Odd::TooBig,
            false => Odd::Invalid(count.place()),
        })
    }
}

impl<'de> Deserialize<'de> for Table {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        As::new(&Count::default()).deserialize(from)
    }
}

enum Step {
    Field(&'static str),
    Nth(usize),
}

#[derive(Default)]
struct Count {
    cells: Kept<usize>,
    merged: Kept<usize>,
    formats: RefCell<HashSet<Format>>,
    numbers: RefCell<HashSet<Number>>,
    /// Whether it was refused for being too many.
    many: Kept<bool>,
    at: RefCell<Vec<Step>>,
}

impl Count {
    /// Reads what is there, and stays there when it is not well.
    fn at<T, E>(&self, step: Step, read: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        self.at.borrow_mut().push(step);
        let read = read()?;
        self.at.borrow_mut().pop();
        Ok(read)
    }

    fn place(&self) -> String {
        let steps = self.at.borrow();
        steps
            .iter()
            .fold("table".to_owned(), |place, step| match step {
                Step::Field(name) => format!("{place}.{name}"),
                Step::Nth(at) => format!("{place}[{at}]"),
            })
    }

    fn fits<E: Error>(&self, many: usize, most: usize) -> Result<(), E> {
        if many <= most {
            return Ok(());
        }
        self.many.set(true);
        Err(E::custom("too many"))
    }

    fn one_more<E: Error>(&self, of: &Kept<usize>, most: usize) -> Result<(), E> {
        of.set(of.get() + 1);
        self.fits(of.get(), most)
    }

    fn format<E: Error>(&self, format: Format) -> Result<(), E> {
        let mut formats = self.formats.borrow_mut();
        formats.insert(format);
        self.fits(formats.len(), MOST_FORMATS)?;
        let Some(number) = format.number else {
            return Ok(());
        };
        well(number.holds())?;
        let mut numbers = self.numbers.borrow_mut();
        numbers.insert(number);
        self.fits(numbers.len(), MOST_NUMBERS)
    }
}

fn well<E: Error>(it_is: bool) -> Result<(), E> {
    it_is
        .then_some(())
        .ok_or_else(|| E::custom("not of a table"))
}

/// What is read with the count at hand.
trait Part: Sized {
    fn read<'de, D: Deserializer<'de>>(from: D, count: &Count) -> Result<Self, D::Error>;
}

struct As<'a, T>(&'a Count, PhantomData<T>);

impl<'a, T> As<'a, T> {
    fn new(count: &'a Count) -> Self {
        Self(count, PhantomData)
    }
}

impl<'de, T: Part> DeserializeSeed<'de> for As<'_, T> {
    type Value = T;

    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<T, D::Error> {
        T::read(from, self.0)
    }
}

impl<T: Part> Part for Vec<T> {
    fn read<'de, D: Deserializer<'de>>(from: D, count: &Count) -> Result<Self, D::Error> {
        struct All<'a, T>(&'a Count, PhantomData<T>);
        impl<'de, T: Part> Visitor<'de> for All<'_, T> {
            type Value = Vec<T>;

            fn expecting(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                to.write_str("a list")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Vec<T>, A::Error> {
                let mut all = Vec::new();
                while let Some(one) = self.0.at(Step::Nth(all.len()), || {
                    from.next_element_seed(As::new(self.0))
                })? {
                    all.push(one);
                }
                Ok(all)
            }
        }
        from.deserialize_seq(All(count, PhantomData))
    }
}

impl Part for SheetName {
    fn read<'de, D: Deserializer<'de>>(from: D, _: &Count) -> Result<Self, D::Error> {
        Self::deserialize(from)
    }
}

impl Part for Column {
    fn read<'de, D: Deserializer<'de>>(from: D, _: &Count) -> Result<Self, D::Error> {
        let one = Self::deserialize(from)?;
        well(one.width.is_none_or(|width| (1.0..=255.0).contains(&width)))?;
        Ok(one)
    }
}

impl Part for Frozen {
    fn read<'de, D: Deserializer<'de>>(from: D, _: &Count) -> Result<Self, D::Error> {
        let one = Self::deserialize(from)?;
        well(one.rows <= MOST_FROZEN && one.columns <= MOST_FROZEN)?;
        Ok(one)
    }
}

impl Part for Merged {
    fn read<'de, D: Deserializer<'de>>(from: D, count: &Count) -> Result<Self, D::Error> {
        count.one_more(&count.merged, MOST_MERGED)?;
        let one = Self::deserialize(from)?;
        well(one.holds())?;
        Ok(one)
    }
}

impl Part for Cell {
    fn read<'de, D: Deserializer<'de>>(from: D, count: &Count) -> Result<Self, D::Error> {
        struct One<'a>(&'a Count);
        impl One<'_> {
            fn bare<E: Error>(self, value: Option<Value>) -> Result<Cell, E> {
                let value = value.ok_or_else(|| E::custom("not of a cell"))?;
                Ok(Cell {
                    value: Some(value),
                    ..Cell::default()
                })
            }
        }
        impl<'de> Visitor<'de> for One<'_> {
            type Value = Cell;

            fn expecting(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                to.write_str("a cell")
            }

            fn visit_unit<E: Error>(self) -> Result<Cell, E> {
                Ok(Cell::default())
            }

            fn visit_bool<E: Error>(self, said: bool) -> Result<Cell, E> {
                self.bare(Some(Value::Is(said)))
            }

            fn visit_i64<E: Error>(self, said: i64) -> Result<Cell, E> {
                self.visit_f64(said as f64)
            }

            fn visit_u64<E: Error>(self, said: u64) -> Result<Cell, E> {
                self.visit_f64(said as f64)
            }

            fn visit_f64<E: Error>(self, said: f64) -> Result<Cell, E> {
                self.bare(Value::number(said))
            }

            fn visit_str<E: Error>(self, said: &str) -> Result<Cell, E> {
                self.bare(Value::words(said))
            }

            fn visit_map<A: MapAccess<'de>>(self, from: A) -> Result<Cell, A::Error> {
                let said = CellSaid::deserialize(MapAccessDeserializer::new(from))?;
                let numbered = said.format.is_some_and(|one| one.number.is_some());
                well(said.date.is_none() || (said.value.is_none() && !numbered))?;
                if let Some(format) = said.format {
                    self.0.format(format)?;
                }
                Ok(Cell {
                    value: said.value.or(said.date.map(Value::At)),
                    link: said.link,
                    format: said.format.unwrap_or_default(),
                })
            }
        }
        count.one_more(&count.cells, MOST_CELLS)?;
        from.deserialize_any(One(count))
    }
}

/// Sets a field that may be said once.
fn said_once<T, E: Error>(
    field: &mut Option<T>,
    name: &'static str,
    read: impl FnOnce() -> Result<T, E>,
) -> Result<(), E> {
    if field.is_some() {
        return Err(E::duplicate_field(name));
    }
    *field = Some(read()?);
    Ok(())
}

impl Part for Sheet {
    fn read<'de, D: Deserializer<'de>>(from: D, count: &Count) -> Result<Self, D::Error> {
        const FIELDS: &[&str] = &["name", "rows", "columns", "frozen", "merged"];
        struct One<'a>(&'a Count);
        impl<'de> Visitor<'de> for One<'_> {
            type Value = Sheet;

            fn expecting(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                to.write_str("a sheet")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Sheet, A::Error> {
                let count = self.0;
                let (mut name, mut rows, mut columns) = (None, None, None);
                let (mut frozen, mut merged) = (None, None);
                macro_rules! read {
                    ($field:ident) => {{
                        const NAME: &str = stringify!($field);
                        count.at(Step::Field(NAME), || {
                            said_once(&mut $field, NAME, || from.next_value_seed(As::new(count)))
                        })?
                    }};
                }
                while let Some(field) = from.next_key::<String>()? {
                    match field.as_str() {
                        "name" => read!(name),
                        "rows" => read!(rows),
                        "columns" => read!(columns),
                        "frozen" => read!(frozen),
                        "merged" => read!(merged),
                        other => return Err(A::Error::unknown_field(other, FIELDS)),
                    }
                }
                let sheet = Sheet {
                    name: name.ok_or_else(|| A::Error::missing_field("name"))?,
                    rows: rows.ok_or_else(|| A::Error::missing_field("rows"))?,
                    columns: columns.unwrap_or_default(),
                    frozen: frozen.unwrap_or_default(),
                    merged: merged.unwrap_or_default(),
                };
                count.at(Step::Field("rows"), || settled_rows(&sheet, count))?;
                count.at(Step::Field("columns"), || {
                    count.fits(sheet.columns.len(), MOST_COLUMNS)
                })?;
                count.at(Step::Field("merged"), || settled_merged(&sheet, count))?;
                Ok(sheet)
            }
        }
        from.deserialize_map(One(count))
    }
}

fn settled_rows<E: Error>(sheet: &Sheet, count: &Count) -> Result<(), E> {
    count.fits(sheet.rows.len(), MOST_ROWS)?;
    let widest = sheet.rows.iter().map(Vec::len).max().unwrap_or(0);
    count.fits(widest, MOST_COLUMNS)
}

fn settled_merged<E: Error>(sheet: &Sheet, count: &Count) -> Result<(), E> {
    let all = &sheet.merged;
    for (at, one) in all.iter().enumerate() {
        let alone = !all[..at].iter().any(|other| one.crosses(other));
        count.at(Step::Nth(at), || well(alone))?;
    }
    // What a cell says under another would be saved with nobody seeing it.
    for (row, cells) in sheet.rows.iter().enumerate() {
        for (column, _) in cells.iter().enumerate().filter(|(_, one)| !one.is_bare()) {
            if let Some(at) = all.iter().position(|one| one.covers(row, column)) {
                return count.at(Step::Nth(at), || well(false));
            }
        }
    }
    Ok(())
}

impl Part for Table {
    fn read<'de, D: Deserializer<'de>>(from: D, count: &Count) -> Result<Self, D::Error> {
        struct One<'a>(&'a Count);
        impl<'de> Visitor<'de> for One<'_> {
            type Value = Table;

            fn expecting(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                to.write_str("a table")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Table, A::Error> {
                let count = self.0;
                let mut sheets: Option<Sheets> = None;
                while let Some(field) = from.next_key::<String>()? {
                    if field != "sheets" {
                        return Err(A::Error::unknown_field(&field, &["sheets"]));
                    }
                    count.at(Step::Field("sheets"), || {
                        said_once(&mut sheets, "sheets", || {
                            from.next_value_seed(As::new(count))
                        })
                    })?;
                }
                let Sheets(sheets) = sheets.ok_or_else(|| A::Error::missing_field("sheets"))?;
                Ok(Table { sheets })
            }
        }
        from.deserialize_map(One(count))
    }
}

struct Sheets(Vec<Sheet>);

impl Part for Sheets {
    fn read<'de, D: Deserializer<'de>>(from: D, count: &Count) -> Result<Self, D::Error> {
        struct All<'a>(&'a Count);
        impl<'de> Visitor<'de> for All<'_> {
            type Value = Sheets;

            fn expecting(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                to.write_str("some sheets")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Sheets, A::Error> {
                let count = self.0;
                let (mut all, mut names) = (Vec::<Sheet>::new(), HashSet::new());
                loop {
                    let at = Step::Nth(all.len());
                    let one: Option<Sheet> =
                        count.at(at, || from.next_element_seed(As::new(count)))?;
                    let Some(one) = one else { break };
                    count.fits(all.len() + 1, MOST_SHEETS)?;
                    let new = names.insert(one.name.as_str().to_lowercase());
                    count.at(Step::Nth(all.len()), || {
                        count.at(Step::Field("name"), || well(new))
                    })?;
                    all.push(one);
                }
                well(!all.is_empty())?;
                Ok(Sheets(all))
            }
        }
        from.deserialize_seq(All(count))
    }
}
