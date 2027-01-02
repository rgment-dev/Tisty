use super::*;

const ONE: &str = "kanban-board";

#[test]
fn only_a_plugin_that_is_open_and_was_given_it_sets_one_out() {
    use tisty_plugin::manifest::Reach;
    use tisty_plugin::record::{Grant, Installed};
    use tisty_plugin::trust::Provenance;

    let approved = Approved::default();
    assert_eq!(may(&approved, ONE), Err("stopped"));
    let round = Grant {
        id: PERMISSION.to_owned(),
        required: false,
        reach: Reach::Everything,
        within: None,
    };
    let record = |granted: Vec<Grant>| Installed {
        id: ONE.to_owned(),
        name: "Kanban".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.0.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Listed,
        declared: vec![round.clone()],
        granted,
        guides: Default::default(),
        linked: Vec::new(),
        stated: Default::default(),
        sealed_by: None,
    };
    approved.open(record(vec![round.clone()]));
    assert_eq!(may(&approved, ONE), Ok(()));
    approved.renew(record(Vec::new()));
    assert_eq!(may(&approved, ONE), Err("stopped"));
}
