use super::*;

const CLOUD: &str = "01JSTORE";

#[path = "cloud_frozen_test.rs"]
mod frozen;
const NAME: &str = "store/dev_a/active.tisty";

fn key(n: u8) -> CloudKey {
    CloudKey::of(&Seed::from_bytes(&[n; 32]))
}

fn sealed_here(said: &[u8]) -> Vec<u8> {
    sealed(&key(1), CLOUD, NAME, said).unwrap()
}

fn refused(sealed: &[u8]) -> Option<Unsealed> {
    opened(&key(1), CLOUD, NAME, sealed).err()
}

#[test]
fn what_is_sealed_opens_whole_whatever_its_size() {
    for size in [
        0,
        1,
        100,
        BLOCK - 1,
        BLOCK,
        BLOCK + 1,
        2 * BLOCK,
        3 * BLOCK + 17,
    ] {
        let said: Vec<u8> = (0..size).map(|at| (at % 251) as u8).collect();
        let sealed = sealed_here(&said);

        assert!(is_sealed(&sealed));
        let back = opened(&key(1), CLOUD, NAME, &sealed).unwrap();
        assert_eq!(*back, said, "size {size}");
    }
}

#[test]
fn sealing_streams_from_a_reader_into_a_writer() {
    let said = vec![9u8; 2 * BLOCK + 5];
    let mut sealed = Vec::new();
    seal(&key(1), CLOUD, NAME, &mut &said[..], &mut sealed).unwrap();
    let mut back = Vec::new();

    open(&key(1), CLOUD, NAME, &mut &sealed[..], &mut back).unwrap();

    assert_eq!(back, said);
}

#[test]
fn the_same_text_never_seals_the_same_way_twice() {
    assert_ne!(sealed_here(b"hello"), sealed_here(b"hello"));
}

#[test]
fn another_key_name_or_cloud_does_not_open_it() {
    let sealed = sealed_here(b"hello");

    assert_eq!(
        opened(&key(2), CLOUD, NAME, &sealed).err(),
        Some(Unsealed::Refused)
    );
    assert_eq!(
        opened(&key(1), CLOUD, "store/dev_b/active.tisty", &sealed).err(),
        Some(Unsealed::Refused)
    );
    assert_eq!(
        opened(&key(1), "01JOTHER", NAME, &sealed).err(),
        Some(Unsealed::Refused)
    );
}

#[test]
fn a_name_spelled_either_way_is_one_name() {
    let composed = "docs/Reuni\u{f3}n.md";
    let decomposed = "docs/Reunio\u{301}n.md";
    let sealed = sealed(&key(1), CLOUD, composed, b"hello").unwrap();

    assert_eq!(
        opened(&key(1), CLOUD, decomposed, &sealed)
            .unwrap()
            .as_slice(),
        b"hello"
    );
}

#[test]
fn a_changed_byte_is_refused() {
    let mut sealed = sealed_here(b"hello");
    let last = sealed.len() - 1;
    sealed[last] ^= 1;

    assert_eq!(refused(&sealed), Some(Unsealed::Refused));
}

#[test]
fn a_block_dropped_cut_or_moved_is_refused() {
    let said = vec![7u8; 3 * BLOCK];
    let sealed = sealed_here(&said);
    let start = FILE.len() + 1 + HEAD;
    let one = BLOCK + TAG;

    let dropped_last = sealed[..start + 2 * one].to_vec();
    let mut moved = sealed.clone();
    let (first, second) = (start..start + one, start + one..start + 2 * one);
    let a = sealed[first.clone()].to_vec();
    let b = sealed[second.clone()].to_vec();
    moved[first].copy_from_slice(&b);
    moved[second].copy_from_slice(&a);
    let cut = sealed[..sealed.len() - 5].to_vec();

    for broken in [dropped_last, moved, cut] {
        assert_eq!(refused(&broken), Some(Unsealed::Refused));
    }
}

#[test]
fn bytes_tisty_never_sealed_and_newer_ones_are_told_apart() {
    assert!(!is_sealed(b"{\"v\":18}"));
    assert_eq!(refused(b"{\"v\":18}"), Some(Unsealed::Foreign));
    assert_eq!(refused(b"TCS"), Some(Unsealed::Foreign));
    assert!(!is_sealed(b"TCS report for the week"));
    assert_eq!(refused(b"TCS report for the week"), Some(Unsealed::Foreign));

    let mut newer = sealed_here(b"hello");
    newer[4] = VERSION + 1;
    assert_eq!(refused(&newer), Some(Unsealed::Newer));

    let header_only = sealed_here(b"hello")[..FILE.len() + 1 + HEAD].to_vec();
    assert_eq!(refused(&header_only), Some(Unsealed::Refused));
}

#[test]
fn the_mark_tells_the_right_phrase_another_and_a_damaged_mark_apart() {
    let mark = mark(&key(1), CLOUD).unwrap();

    assert_eq!(mark_says(&key(1), CLOUD, &mark), Mark::Holds);
    assert_eq!(mark_says(&key(2), CLOUD, &mark), Mark::OtherPhrase);

    let mut damaged = mark.clone();
    let last = damaged.len() - 1;
    damaged[last] ^= 1;
    assert_eq!(mark_says(&key(1), CLOUD, &damaged), Mark::Damaged);
    assert_eq!(mark_says(&key(1), CLOUD, &mark[..10]), Mark::Damaged);
    assert_eq!(mark_says(&key(1), "01JOTHER", &mark), Mark::OtherPhrase);
}

#[test]
fn a_mark_never_opens_as_a_file_nor_a_file_as_a_mark() {
    let mark = mark(&key(1), CLOUD).unwrap();
    let as_file = [&FILE[..], &[VERSION], &mark[MARK.len() + 1 + KEY_ID..]].concat();

    assert_eq!(
        opened(&key(1), CLOUD, "", &as_file).err(),
        Some(Unsealed::Refused)
    );
}

#[test]
fn a_name_with_either_slash_is_one_name() {
    let sealed = sealed(&key(1), CLOUD, r"store\dev_a\active.tisty", b"hello").unwrap();

    assert_eq!(
        opened(&key(1), CLOUD, NAME, &sealed).unwrap().as_slice(),
        b"hello"
    );
}

#[test]
fn a_damaged_key_id_never_makes_the_right_phrase_look_wrong() {
    let mut mark = mark(&key(1), CLOUD).unwrap();
    mark[MARK.len() + 1] ^= 1;

    assert_eq!(mark_says(&key(1), CLOUD, &mark), Mark::Holds);
    assert_eq!(mark_says(&key(2), CLOUD, &mark), Mark::OtherPhrase);
}

#[test]
fn a_mark_from_a_newer_tisty_says_so() {
    let mut mark = mark(&key(1), CLOUD).unwrap();
    mark[MARK.len()] = TURNED + 1;

    assert_eq!(mark_says(&key(1), CLOUD, &mark), Mark::Newer);
}

#[test]
fn a_name_with_a_leading_or_doubled_slash_is_one_name() {
    let sealed = sealed_here(b"hello");

    for spelled in ["/store/dev_a/active.tisty", "store//dev_a/./active.tisty"] {
        assert_eq!(
            opened(&key(1), CLOUD, spelled, &sealed).unwrap().as_slice(),
            b"hello"
        );
    }
}

#[test]
fn a_header_cut_short_or_an_unknown_old_version_is_damage_not_plain_text() {
    let sealed = sealed_here(b"hello");

    assert_eq!(refused(&sealed[..3]), Some(Unsealed::Refused));
    let mut older = sealed.clone();
    older[4] = 0;
    assert_eq!(refused(&older), Some(Unsealed::Refused));
}

#[test]
fn the_marks_of_two_clouds_do_not_show_one_person() {
    let one = mark(&key(1), CLOUD).unwrap();
    let two = mark(&key(1), "01JOTHER").unwrap();
    let id = MARK.len() + 1..MARK.len() + 1 + KEY_ID;

    assert_ne!(one[id.clone()], two[id]);
}

#[test]
fn the_name_of_a_key_holds_for_its_cloud_and_tells_clouds_and_phrases_apart() {
    let one = CloudKey::of(&Seed::from_bytes(&[1; 32]));
    let other = CloudKey::of(&Seed::from_bytes(&[2; 32]));

    assert_eq!(
        one.named_for("store_one"),
        one.clone().named_for("store_one")
    );
    assert_eq!(one.named_for("store_one").len(), 32);
    assert_ne!(one.named_for("store_one"), one.named_for("store_two"));
    assert_ne!(one.named_for("store_one"), other.named_for("store_one"));
}

#[test]
fn a_key_written_as_text_reads_back_the_same_and_anything_else_reads_as_none() {
    let said = key(1).to_text();

    assert_eq!(
        CloudKey::from_text(&said).map(|back| back.named_for(CLOUD)),
        Some(key(1).named_for(CLOUD))
    );
    assert!(CloudKey::from_text("not a key").is_none());
    assert!(CloudKey::from_text(&said[..said.len() - 2]).is_none());
}

#[test]
fn a_turned_key_written_as_text_says_its_turn_and_reads_back() {
    let seed = Seed::from_bytes(&[1; 32]);
    for turned in [1, 2, u32::MAX] {
        let key = CloudKey::of_turn(&seed, turned);
        let said = key.to_text();

        let back = CloudKey::from_text(&said).unwrap();

        assert!(said.starts_with(&format!("{turned}.")), "{}", said.len());
        assert_eq!(back.turned(), turned);
        assert_eq!(*back.to_bytes(), *key.to_bytes());
    }
}

#[test]
fn a_key_is_found_again_by_the_name_the_log_gives_it_and_one_of_another_phrase_never() {
    let seed = Seed::from_bytes(&[1; 32]);
    for turned in [0, 1, MOST_TURNS] {
        let named = CloudKey::of_turn(&seed, turned).named_for(CLOUD);

        let found = CloudKey::of_named(&seed, CLOUD, &named).unwrap();

        assert_eq!(found.turned(), turned);
    }
    let past = CloudKey::of_turn(&seed, MOST_TURNS + 1).named_for(CLOUD);
    assert!(CloudKey::of_named(&seed, CLOUD, &past).is_none());
    let theirs = CloudKey::of(&Seed::from_bytes(&[2; 32])).named_for(CLOUD);
    assert!(CloudKey::of_named(&seed, CLOUD, &theirs).is_none());
}

#[test]
fn the_name_of_a_key_says_its_turn_and_the_first_goes_by_the_one_it_always_had() {
    let seed = Seed::from_bytes(&[1; 32]);

    let first = CloudKey::of(&seed).named_for(CLOUD);
    let third = CloudKey::of_turn(&seed, 2).named_for(CLOUD);

    assert_eq!(first.len(), 32);
    assert!(first.bytes().all(|one| one.is_ascii_hexdigit()));
    assert_eq!(turn_named(&first), Some(0));
    assert_eq!(third.len(), 34);
    assert!(third.starts_with("2."));
    assert_eq!(turn_named(&third), Some(2));
    for odd in ["0.ab", "01.ab", "+1.ab", ".ab", "65.ab", "4294967296.ab"] {
        assert_eq!(turn_named(odd), None, "{odd}");
    }
}

#[test]
fn a_key_follows_the_logged_one_when_it_is_that_very_one_or_comes_later_and_never_from_before() {
    let seed = Seed::from_bytes(&[1; 32]);
    let key = |turned| CloudKey::of_turn(&seed, turned);
    let named = |turned| key(turned).named_for(CLOUD);

    assert!(key(1).follows(CLOUD, &named(0)));
    assert!(key(2).follows(CLOUD, &named(0)));
    assert!(key(1).follows(CLOUD, &named(1)));
    assert!(!key(1).follows(CLOUD, &named(2)));
    assert!(!key(0).follows(CLOUD, &named(1)));
    assert!(!key(MOST_TURNS + 1).follows(CLOUD, &named(0)));
    let theirs = CloudKey::of_turn(&Seed::from_bytes(&[2; 32]), 1);
    assert!(!theirs.follows(CLOUD, &named(1)));
    assert!(!key(1).follows(CLOUD, "65.ab"));
}

#[test]
fn a_turn_is_said_one_way_only() {
    let said = key(1).to_text();
    assert!(CloudKey::from_text(&format!("1.{}", *said)).is_some());

    for turn in ["0.", "01.", "+1.", ".", "1.1.", "4294967296."] {
        assert!(
            CloudKey::from_text(&format!("{turn}{}", *said)).is_none(),
            "{turn}"
        );
    }
}

#[test]
fn a_mark_left_by_a_turn_says_turned_and_the_version_after_it_is_newer() {
    let mut left = mark_turned();
    assert_eq!(left[MARK.len()], 2);
    assert_eq!(mark_says(&key(1), CLOUD, &left), Mark::Turned);
    assert_eq!(mark_says(&key(2), "another", &left), Mark::Turned);

    left[MARK.len()] = 3;

    assert_eq!(mark_says(&key(1), CLOUD, &left), Mark::Newer);
}

#[test]
fn a_build_from_before_turns_reads_the_mark_of_one_as_newer_and_never_as_damaged() {
    let old = frozen::CloudKey::from_bytes(&key(1).to_bytes());
    let holds = mark(&key(1), CLOUD).unwrap();
    assert_eq!(frozen::mark_says(&old, CLOUD, &holds), frozen::Mark::Holds);

    assert_eq!(
        frozen::mark_says(&old, CLOUD, &mark_turned()),
        frozen::Mark::Newer
    );
}

#[test]
fn a_build_from_before_turns_reads_no_key_in_the_text_of_a_turned_one() {
    let said = key(1).to_text();
    assert!(frozen::CloudKey::from_text(&said).is_some());

    assert!(frozen::CloudKey::from_text(&format!("1.{}", *said)).is_none());
}
