const SEED: &str = "# Kit\n\n## Aims\n\nLearn.\n\n## Costs\n\nTen.\n\n## Dates\n\nMay.\n\n## Notes\n\nOne.\n";

fn led_of(who: &Machine, file: &str) -> tisty_core::api::documents::entries::Reading {
    use tisty_core::api::documents::entries;

    let id = doc_named(who, file);
    let state = tisty_core::State::replay(&tisty_core::store::read_all(&who.store).unwrap());
    let kept = &state.docs[&id];
    let (log, latest) = (&kept.entries_led, kept.print.as_deref());
    let seen = entries::seen(&who.data, file);
    let body = body(&who.data, file);
    let read = entries::named(&body, entries::By::Headings, log, latest, seen.as_ref());
    if let Some(d) = read.news.clone() {
        says(who, Op::DocEntry { id, d });
    }
    if let Some(seen) = &read.seen {
        entries::keep(&who.data, file, seen).unwrap();
    }
    read
}

fn entry_of(who: &Machine, file: &str, id: &str) -> Option<String> {
    use tisty_core::api::documents::entries;

    let read = led_of(who, file);
    let at = read.found(id)?.at.entry;
    let body = body(&who.data, file);
    let all = entries::entries(&body, entries::By::Headings);
    Some(body[entries::bytes(&body, &all[at].lines)].trim().to_owned())
}

/// Two computers with one document whose entries both asked for, and the id of its «Aims».
fn both_asked() -> (Machine, Machine, tempfile::TempDir, String) {
    let one = machine("uno");
    keyed(&one);
    let shared = tempfile::tempdir().unwrap();
    filed(&one, "uno-0001", SEED);
    edited(&one, "uno-0001", SEED);
    round(&one, shared.path(), Way::Both);
    let two = blank("dos");
    round(&two, shared.path(), Way::Both);
    keyed(&two);
    round(&two, shared.path(), Way::Both);
    let ids = [&one, &two].map(|who| led_of(who, "uno-0001").named[0].id.clone());
    assert_eq!(ids[0], ids[1]);
    let [id, _] = ids;
    (one, two, shared, id)
}

/// Each writes its own without the other, and both go round and round.
fn both_wrote(one: &Machine, two: &Machine, shared: &Path, ways: [&str; 2]) -> Vec<String> {
    for (who, way) in [(one, ways[0]), (two, ways[1])] {
        edited(who, "uno-0001", way);
        led_of(who, "uno-0001");
    }
    let mut asked = Vec::new();
    for who in [two, one, two, one, two] {
        let moved = round(who, shared, Way::Both);
        answered(who, &moved.to_answer());
asked.extend(moved.undecided_ids());
        led_of(who, "uno-0001");
    }
    asked.dedup();
    asked
}

#[test]
fn an_entry_renamed_here_and_another_written_there_are_joined_and_the_id_is_the_same_on_both() {
    let (one, two, shared, _) = both_asked();
    let id = led_of(&one, "uno-0001").named[0].id.clone();
    let renamed = SEED.replace("## Aims", "## Goals");
    let written = SEED.replace("One.\n", "One.\n\n## More\n\nNew.\n");

    let asked = both_wrote(&one, &two, shared.path(), [&renamed, &written]);

    assert!(asked.is_empty(), "{asked:?}");
    let whole = body(&one.data, "uno-0001");
    assert_eq!(whole, body(&two.data, "uno-0001"));
    assert!(
        whole.contains("## Goals\n\nLearn.") && whole.contains("## More\n\nNew."),
        "{whole}"
    );
    for who in [&one, &two] {
        assert_eq!(
            entry_of(who, "uno-0001", &id).as_deref(),
            Some("## Goals\n\nLearn.")
        );
    }
}

#[test]
fn what_two_computers_did_to_one_entry_is_asked_with_the_words_of_both_kept() {
    let moved = SEED.replace("## Aims\n\nLearn.\n\n", "") + "\n## Aims\n\nLearn.\n";
    let cases = [
        (
            SEED.replace("Learn.", "Learn to swim."),
            SEED.replace("Learn.", "Learn to row."),
        ),
        (moved, SEED.replace("Learn.", "Learn to row.")),
    ];
    for (here, there) in cases {
        let (one, two, shared, id) = both_asked();

        let asked = both_wrote(&one, &two, shared.path(), [&here, &there]);

        assert_eq!(asked, ["uno-0001"], "{here}");
        assert_eq!(body(&one.data, "uno-0001"), here);
        assert_eq!(body(&two.data, "uno-0001"), there);
        for (who, words) in [(&one, &here), (&two, &there)] {
            let said = entry_of(who, "uno-0001", &id).unwrap();
            assert!(
                words.contains(&said) && said.starts_with("## Aims"),
                "{said}"
            );
        }
    }
}

#[test]
fn an_entry_moved_to_two_places_at_once_is_never_lost_nor_doubled() {
    let without = SEED.replace("## Aims\n\nLearn.\n\n", "");
    let last = format!("{without}\n## Aims\n\nLearn.\n");
    let middle = without.replace("## Dates", "## Aims\n\nLearn.\n\n## Dates");
    let (one, two, shared, id) = both_asked();

    both_wrote(&one, &two, shared.path(), [&last, &middle]);

    for who in [&one, &two] {
        let whole = body(&who.data, "uno-0001");
        assert_eq!(whole.matches("Learn.").count(), 1, "{whole}");
        assert_eq!(
            entry_of(who, "uno-0001", &id).as_deref(),
            Some("## Aims\n\nLearn.")
        );
    }
}
