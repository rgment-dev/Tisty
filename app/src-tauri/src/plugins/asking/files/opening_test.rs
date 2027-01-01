use std::time::Instant;

use super::*;
use crate::plugins::calls::files::listing_testing::Lab;
use crate::plugins::kept::placed::standing::same;

#[test]
fn a_script_is_read_as_text_from_where_the_plugin_may_read_and_nowhere_else() {
    let lab = Lab::new();
    lab.put("save.sh", "\u{feff}exit 0\r\n");
    lab.put("raw.sh", [0xff, 0xfe, 0x00]);
    lab.put("long.sh", " ".repeat(SCRIPTS_AT_MOST + 1));
    lab.put("tisty/own.sh", "exit 0");
    let reads = |inside| lab.here(|here| script_in(here, &lab.place, Some(inside), &|_| None));

    let (said, at) = reads("save.sh").unwrap();
    assert_eq!(said, "exit 0\r\n");
    assert!(same(&at, &lab.place.real.join("save.sh")));
    assert_eq!(reads("raw.sh").unwrap_err(), Refused::Unfit);
    assert_eq!(reads("long.sh").unwrap_err(), Refused::TooBig);
    assert_eq!(reads("tisty/own.sh").unwrap_err(), Refused::Unfit);
    assert_eq!(reads("none.sh").unwrap_err(), Refused::Missing);
}

#[test]
fn whoever_waits_for_its_turn_leaves_once_nobody_waits_for_it() {
    let turn = Mutex::new(());
    let taken = alone(&turn, &|| false).unwrap();
    assert_eq!(alone(&turn, &|| true).err(), Some(Refused::Cancelled));
    let from = Instant::now();
    let later = || from.elapsed() > Duration::from_millis(100);
    assert_eq!(alone(&turn, &later).err(), Some(Refused::Cancelled));
    drop(taken);
    assert!(alone(&turn, &|| true).is_ok());
}
