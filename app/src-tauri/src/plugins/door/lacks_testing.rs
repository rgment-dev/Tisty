use std::collections::BTreeMap;

use tisty_plugin::manifest::Reach;
use tisty_plugin::record::Grant;
use tisty_plugin::trust::Provenance;

use super::*;

fn grant(id: &str) -> Grant {
    Grant {
        id: id.to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    }
}

pub fn record(declared: &[&str], granted: &[&str], linked: &[&str]) -> Installed {
    Installed {
        id: "kanban-board".to_owned(),
        name: "Kanban".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Reviewed,
        sealed_by: None,
        declared: declared.iter().map(|one| grant(one)).collect(),
        granted: granted.iter().map(|one| grant(one)).collect(),
        guides: BTreeMap::new(),
        linked: linked.iter().map(|one| (*one).to_owned()).collect(),
        stated: Default::default(),
    }
}

pub fn system(ask: Ask) -> Lacks {
    Lacks::system(ask)
}
