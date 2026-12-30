use serde_json::{json, to_value};

use super::*;

#[test]
fn the_fields_come_as_data_and_those_of_the_words_apart() {
    let text = "---\ntitle: Trip\ndays: 3\nopen: true\nwho: [Ana, Luis]\n---\n\n---\nname: trip\n---\n\nWords.\n";
    let said = to_value(of(text)).unwrap();
    assert_eq!(
        said,
        json!({ "title": "Trip", "days": 3.0, "open": true, "who": ["Ana", "Luis"] })
    );
    assert_eq!(
        to_value(in_the_words(text)).unwrap(),
        json!({ "name": "trip" })
    );
    assert_eq!(to_value(of("Words.\n")).unwrap(), json!({}));
    assert_eq!(in_the_words("---\nname: trip\n---\n\nWords.\n"), None);
    assert_eq!(of(&format!("---\na: {}\n---\n", "x".repeat(20_000))), None);
}
