//! A table that a plugin says and Tisty writes: its sheets, their cells and how these look. Nothing here is of one kind
//! of file, and no text of the plugin says how one is written.

mod held;
mod read;
pub mod workbook;

pub use held::{Address, Currency, Hue, Moment, SheetName, Value};

use crate::manifest::hidden_or_reordering;

const MOST_SHEETS: usize = 50;
const MOST_CELLS: usize = 100_000;
/// Different from each other.
const MOST_FORMATS: usize = 500;
/// The ways to write a number that a program keeps in one file.
const MOST_NUMBERS: usize = 200;
const MOST_MERGED: usize = 1_000;
const MOST_ROWS: usize = 1_048_576;
const MOST_COLUMNS: usize = 16_384;
const MOST_FROZEN: usize = 100;
const MOST_DECIMALS: u8 = 6;
/// All of it, as it is sent.
pub const LONGEST: usize = 900_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Odd {
    TooBig,
    /// Where it stops being a table, as `table.sheets[0].rows[3][1]`.
    Invalid(String),
}

/// What is saved, as sheets of cells: up to 100,000 of them and 500 different formats, counting every sheet.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    serde(deny_unknown_fields),
    schemars(rename = "Table")
)]
pub struct Table {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "In order: at least one, and up to 50.", length(min = 1, max = MOST_SHEETS))
    )]
    pub sheets: Vec<Sheet>,
}

/// One sheet of a table.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    serde(deny_unknown_fields),
    schemars(rename = "TableSheet")
)]
pub struct Sheet {
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "What its tab says: up to 31 characters, none of []:*?/\\ and no apostrophe at an end. No two sheets of a table have the same, whatever the case."
        )
    )]
    pub name: SheetName,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "From the top, each with its cells from the first column. A null leaves a cell empty."
        )
    )]
    pub rows: Vec<Vec<Cell>>,
    #[cfg_attr(
        feature = "contract",
        serde(default),
        schemars(description = "How the columns look, from the first.")
    )]
    pub columns: Vec<Column>,
    #[cfg_attr(
        feature = "contract",
        serde(default),
        schemars(description = "What stays in sight as the rest moves.")
    )]
    pub frozen: Frozen,
    #[cfg_attr(
        feature = "contract",
        serde(default),
        schemars(
            description = "Cells shown as one, with what the first says. They do not cross, and the others say nothing.",
            length(max = MOST_MERGED)
        )
    )]
    pub merged: Vec<Merged>,
}

/// Left out or well said, and never a null.
fn given<'de, D, T>(from: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    T::deserialize(from).map(Some)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cell {
    pub value: Option<Value>,
    pub link: Option<Address>,
    pub format: Format,
}

impl Cell {
    fn is_bare(&self) -> bool {
        self.value.is_none() && self.link.is_none()
    }

    /// What it says when it is not a number nor a yes. One that leads somewhere is never blank.
    fn words(&self) -> Option<&str> {
        let blank = |said: &str| {
            said.chars()
                .all(|one| one.is_whitespace() || hidden_or_reordering(one))
        };
        match (&self.value, &self.link) {
            (Some(Value::Words(said)), Some(link)) if blank(said) => Some(link.as_str()),
            (Some(Value::Words(said)), _) => Some(said),
            (None, Some(link)) => Some(link.as_str()),
            _ => None,
        }
    }
}

/// A cell with more than its value.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(rename = "TableCell")
)]
struct CellSaid {
    #[serde(default, deserialize_with = "given")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "Value",
            description = "Words, a number, or yes or no. Words are always words, whatever they begin with."
        )
    )]
    value: Option<Value>,
    #[serde(default, deserialize_with = "given")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "Moment",
            description = "A day, as 2026-12-30, or a time of one, as 2026-12-30T18:30, from March 1900. It takes the place of value, and is shown as the computer writes them."
        )
    )]
    date: Option<Moment>,
    #[serde(default, deserialize_with = "given")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "Address",
            description = "Where the cell leads when the person follows it: http, https or mailto, with no name of a user. Tisty says the address over it, and in it when there is no value or it is blank."
        )
    )]
    link: Option<Address>,
    #[serde(default, deserialize_with = "given")]
    #[cfg_attr(
        feature = "contract",
        schemars(with = "Format", description = "How it looks.")
    )]
    format: Option<Format>,
}

/// How a cell looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(deny_unknown_fields, default)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(rename = "TableFormat")
)]
pub struct Format {
    #[cfg_attr(feature = "contract", schemars(description = "In bold."))]
    pub bold: bool,
    #[cfg_attr(feature = "contract", schemars(description = "In italics."))]
    pub italic: bool,
    #[serde(default, deserialize_with = "given")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "Align",
            description = "Where it stands. Left out, words at the start and numbers at the end."
        )
    )]
    pub align: Option<Align>,
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether it goes on in another line when it does not fit, and shows the lines it has."
        )
    )]
    pub wrap: bool,
    #[serde(default, deserialize_with = "given")]
    #[cfg_attr(
        feature = "contract",
        schemars(with = "Hue", description = "Of the words, as #1a2b3c.")
    )]
    pub color: Option<Hue>,
    #[serde(default, deserialize_with = "given")]
    #[cfg_attr(
        feature = "contract",
        schemars(with = "Hue", description = "Behind them, as #1a2b3c.")
    )]
    pub background: Option<Hue>,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "A thin line all around.")
    )]
    pub border: bool,
    #[serde(default, deserialize_with = "given")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "Number",
            description = "How a number is written. A date has its own way and takes none."
        )
    )]
    pub number: Option<Number>,
}

/// Where the content of a cell stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(rename = "TableAlign")
)]
pub enum Align {
    Start,
    Center,
    End,
}

/// How a number is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(rename = "TableNumber")
)]
pub struct Number {
    #[serde(rename = "as")]
    #[cfg_attr(feature = "contract", schemars(description = "What it counts."))]
    pub counts: Counts,
    #[serde(default, deserialize_with = "given")]
    #[cfg_attr(
        feature = "contract",
        schemars(with = "u8", 
            description = "How many figures after the point. Left out, those a plain number has, none in a percent and two in money.",
            range(max = MOST_DECIMALS)
        )
    )]
    pub decimals: Option<u8>,
    #[serde(default)]
    #[cfg_attr(
        feature = "contract",
        schemars(
            description = "Whether the thousands are set apart. Money always sets them apart."
        )
    )]
    pub grouped: bool,
    #[serde(default, deserialize_with = "given")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "Currency",
            description = "The three letters of the money, as EUR. Only with money, which needs it."
        )
    )]
    pub currency: Option<Currency>,
}

impl Number {
    fn holds(&self) -> bool {
        self.decimals.is_none_or(|many| many <= MOST_DECIMALS)
            && self.currency.is_some() == (self.counts == Counts::Money)
    }

    /// With the figures after the point that a plain number has, when nobody says how many.
    fn of(mut self, value: Option<&Value>) -> Self {
        if let (Counts::Plain, true, None, Some(Value::Number(number))) =
            (self.counts, self.grouped, self.decimals, value)
        {
            let most = usize::from(MOST_DECIMALS);
            let said = format!("{number:.most$}");
            let after = said.trim_end_matches('0').split_once('.');
            self.decimals = after.and_then(|(_, after)| after.len().try_into().ok());
        }
        self
    }
}

/// What a number counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(rename = "TableCounts")
)]
pub enum Counts {
    /// Nothing but itself.
    Plain,
    /// Parts of a whole. A half is written 50 %.
    Percent,
    /// Money, with the letters of which.
    Money,
}

/// How a column looks.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(rename = "TableColumn")
)]
pub struct Column {
    #[serde(default, deserialize_with = "given")]
    #[cfg_attr(
        feature = "contract",
        schemars(
            with = "f64",
            description = "How wide it is, in figures of the letter of the table. Left out, as wide as any.",
            range(min = 1, max = 255)
        )
    )]
    pub width: Option<f64>,
}

/// The first rows and columns of a sheet, which stay in sight.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields, default)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(rename = "TableFrozen")
)]
pub struct Frozen {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "How many rows.", range(max = MOST_FROZEN))
    )]
    pub rows: usize,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "How many columns.", range(max = MOST_FROZEN))
    )]
    pub columns: usize,
}

/// Several cells shown as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "contract",
    derive(schemars::JsonSchema),
    schemars(rename = "TableMerged")
)]
pub struct Merged {
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The first row, counted from 0.")
    )]
    pub row: usize,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "The first column, counted from 0.")
    )]
    pub column: usize,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "How many rows.", range(min = 1))
    )]
    pub rows: usize,
    #[cfg_attr(
        feature = "contract",
        schemars(description = "How many columns.", range(min = 1))
    )]
    pub columns: usize,
}

impl Merged {
    fn holds(&self) -> bool {
        let within = |from: usize, many: usize, most: usize| {
            many > 0 && from.checked_add(many).is_some_and(|ends| ends <= most)
        };
        within(self.row, self.rows, MOST_ROWS)
            && within(self.column, self.columns, MOST_COLUMNS)
            && (self.rows > 1 || self.columns > 1)
    }

    fn crosses(&self, other: &Self) -> bool {
        self.row < other.row + other.rows
            && other.row < self.row + self.rows
            && self.column < other.column + other.columns
            && other.column < self.column + self.columns
    }

    /// Whether it is one of those the first takes the place of.
    fn covers(&self, row: usize, column: usize) -> bool {
        (row, column) != (self.row, self.column)
            && (self.row..self.row + self.rows).contains(&row)
            && (self.column..self.column + self.columns).contains(&column)
    }
}

#[cfg(feature = "contract")]
impl schemars::JsonSchema for Cell {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TableCellOrValue".into()
    }

    fn json_schema(made: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let more = made.subschema_for::<CellSaid>();
        schemars::json_schema!({
            "anyOf": [{ "type": ["string", "number", "boolean", "null"] }, more],
        })
    }
}

#[cfg(test)]
#[path = "tables_test.rs"]
mod tests;
