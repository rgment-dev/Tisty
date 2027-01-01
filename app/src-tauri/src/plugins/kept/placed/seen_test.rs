use serde_json::json;

use tisty_plugin::bridge::holds;
use tisty_plugin::record::Installed;

use super::*;
use crate::plugins::asking::placed::testing::*;
use crate::plugins::kept::placed::granted;

#[test]
fn the_whole_path_is_of_what_is_in_a_place_the_plugin_may_look_in() {
    let mut lab = Lab::new();
    let folder = lab.folder("notes");
    lab.folder("notes/review");
    lab.folder("notes/.ssh");
    lab.folder("other");
    std::fs::write(folder.join("review/one.md"), "x").unwrap();
    std::fs::write(folder.join(".ssh/id_rsa"), "x").unwrap();
    std::fs::write(lab.home.path().join("other/two.md"), "x").unwrap();
    let every = holding(&["files.read", "mirror.in", "mirror.out"]);
    let (sheet, _) = lab.ask(&every, notes(&["read"])).unwrap();
    let given = lab.say_yes(sheet).remove(0);
    let at = |record: &Installed, one: &Placed, file: Option<&str>| {
        let file = file.map(|one| serde_json::from_value::<Inside>(json!(one)).unwrap());
        lab.here(|here| whereabouts(here, &|id| granted(record, id), (one, false), file.as_ref()))
    };
    let whole = |at: &Path| Some(standing::shown(at));

    assert_eq!(at(&every, &given, None), whole(&folder));
    assert_eq!(
        at(&every, &given, Some("review")),
        whole(&folder.join("review"))
    );
    let file = at(&every, &given, Some("review/one.md"));
    assert_eq!(file, whole(&folder.join("review").join("one.md")));

    assert_eq!(at(&every, &given, Some("review/none.md")), None);
    assert_eq!(at(&every, &given, Some(".ssh/id_rsa")), None);
    assert_eq!(at(&holding(&["mirror.out"]), &given, None), None);
    let written = Placed {
        uses: vec![PlaceUse::Out],
        ..given.clone()
    };
    assert_eq!(at(&every, &written, None), None);
    let brought = Placed {
        uses: vec![PlaceUse::In],
        ..given.clone()
    };
    let may = holds(&every, "mirror.in");
    assert_eq!(at(&every, &brought, None), whole(&folder).filter(|_| may));

    let both = |lasting: &Placed, once: &Placed| {
        let one = |placed: &Placed| {
            let mut all = Places::default();
            all.keep(placed.clone());
            all
        };
        lab.here(|here| {
            led_to(
                here,
                &|id| granted(&every, id),
                (&one(lasting), &one(once)),
                &given.id,
                None,
            )
        })
    };
    assert_eq!(both(&written, &given), whole(&folder));
    assert_eq!(both(&given, &written), whole(&folder));
    assert_eq!(both(&written, &written), None);

    if crate::making_links::link(&lab.home.path().join("other"), &folder.join("out")) {
        assert_eq!(at(&every, &given, Some("out/two.md")), None);
    }
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(at(&every, &given, None), None);
}
