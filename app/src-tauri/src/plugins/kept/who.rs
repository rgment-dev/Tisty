use serde::Serialize;
use tisty_plugin::record::Installed;
use tisty_plugin::trust::Provenance;

pub(crate) const fn provenance_name(provenance: Provenance) -> &'static str {
    match provenance {
        Provenance::Loose => "loose",
        Provenance::Listed => "listed",
        Provenance::Reviewed => "reviewed",
        Provenance::ReviewedToChangeTisty => "reviewedToChangeTisty",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Who {
    pub id: String,
    pub name: String,
    /// Where it came from, in the words the window already takes it in.
    pub provenance: &'static str,
}

/// The plugin that asks, as the window names it to the person.
pub fn who(record: &Installed) -> Who {
    Who {
        id: record.id.clone(),
        name: record.name.clone(),
        provenance: provenance_name(record.provenance),
    }
}
