use super::*;

fn names(fake: &Fake) -> Vec<String> {
    let all = fake.list("").unwrap().into_iter();
    all.map(|one| one.name).collect()
}

/// A computer that never met this cloud, with something of its own to send and an attachment, which goes up first.
fn newcomer(setting: &Setting) -> Desk {
    let two = desk(setting, "dev_b");
    two.wrote("lo que nadie mas debe leer");
    let kept = two.kept("foto.jpg", b"los bytes de una foto");
    two.store()
        .append(kept.told(tisty_core::attach::Via::Window))
        .unwrap();
    two
}

fn stops_with_nothing_written(fake: &Fake, two: &Desk, why: &str) {
    let there = names(fake);
    for way in [Way::Both, Way::Push, Way::Again] {
        let said = two.carry(way, Holds::Everywhere);
        assert!(matches!(said, Err(Trouble::Wordless(_))), "{why}: {said:?}");
    }
    assert_eq!(names(fake), there, "{why}");
}

#[test]
fn sealed_files_with_no_word_of_them_are_never_met_with_a_copy_in_the_clear() {
    for (setting, fake) in each_kind(|fake| fake) {
        sealed_on(&setting, &fake);
        fake.delete(tisty_sync::NAMED, None).unwrap();
        let two = newcomer(&setting);
        stops_with_nothing_written(&fake, &two, &setting.name);

        fake.delete("store/.store-id", None).unwrap();
        stops_with_nothing_written(&fake, &two, &format!("{}, nor its store", setting.name));
    }
}

#[test]
fn a_cloud_with_a_turned_key_and_no_word_is_not_written_in_the_clear_either() {
    let (setting, fake) = drive();
    sealed_on(&setting, &fake);
    rekey::rekeyed(&setting, &fake, 0);
    for name in [tisty_sync::NAMED, "store/.store-id"] {
        fake.delete(name, None).unwrap();
    }

    stops_with_nothing_written(&fake, &newcomer(&setting), "at the second key");
}

#[test]
fn a_computer_that_wrote_there_in_the_clear_stops_once_the_word_goes() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    fake.delete(tisty_sync::NAMED, None).unwrap();
    one.wrote("escrito despues");
    let there = names(&fake);

    let said = one.carry(Way::Both, Holds::Everywhere);

    assert!(matches!(said, Err(Trouble::Wordless(_))), "{said:?}");
    assert_eq!(names(&fake), there);
}

#[test]
fn a_cloud_decrypted_is_written_in_the_clear_while_its_sealed_copy_is_still_going() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    to_the_end(&mut turning_off(&fake, &setting).unwrap());
    assert!(
        names(&fake)
            .iter()
            .any(|name| name.starts_with("sealed/docs/"))
    );

    one.wrote("de nuevo en claro");
    one.round(Way::Both);

    let two = desk(&setting, "dev_b");
    two.vouches_for(&one);
    two.round(Way::Both);
    assert_eq!(two.titles(), ["antes de cifrar", "de nuevo en claro"]);
}

#[test]
fn a_cloud_never_sealed_is_begun_as_ever_whatever_else_is_in_a_folder_of_that_name() {
    for (setting, fake) in each_kind(|fake| fake) {
        put_at(&*fake, "sealed/contrato.pdf", b"firmado");
        newcomer(&setting).round(Way::Both);
        assert!(names(&fake).contains(&tisty_sync::NAMED.to_string()));
    }
}

fn everyone_reads_again(setting: &Setting, fake: &Arc<Fake>, turned: u32, all: [&Desk; 2]) {
    let said = tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of(CLOUD, turned));
    assert_eq!(
        tisty_sync::sealing_in(&word(fake)),
        said,
        "{}",
        setting.name
    );
    let three = rekey::reading_at(setting, fake, "dev_c", all[0], turned);
    three.vouches_for(all[1]);
    three.round(Way::Both);
    assert_eq!(
        three.titles(),
        ["antes de cifrar", "escrito sin la palabra"]
    );
}

#[test]
fn a_computer_with_the_key_puts_the_word_back_at_its_turn_and_the_round_goes_on() {
    for turned in [0, 1] {
        for (setting, fake) in each_kind(|fake| fake) {
            let one = sealed_on(&setting, &fake);
            if turned == 1 {
                rekey::rekeyed(&setting, &fake, 0);
            }
            let two = rekey::reading_at(&setting, &fake, "dev_b", &one, turned);
            two.round(Way::Both);
            fake.delete(tisty_sync::NAMED, None).unwrap();
            two.wrote("escrito sin la palabra");

            two.round(Way::Both);

            everyone_reads_again(&setting, &fake, turned, [&one, &two]);
        }
    }
}

#[test]
fn a_computer_left_with_the_key_before_never_puts_the_word_back() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let two = rekey::reading_at(&setting, &fake, "dev_b", &one, 0);
    two.round(Way::Both);
    rekey::rekeyed(&setting, &fake, 0);
    fake.delete(tisty_sync::NAMED, None).unwrap();
    two.wrote("con la llave de antes");
    let there = names(&fake);

    let said = two.carry(Way::Both, Holds::Everywhere);

    assert!(matches!(said, Err(Trouble::Sealed(_))), "{said:?}");
    assert_eq!(names(&fake), there);
}

#[test]
fn a_computer_with_the_key_never_puts_back_the_word_of_a_cloud_deleted_whole() {
    let (setting, fake) = drive();
    let one = sealed_on(&setting, &fake);
    let two = rekey::reading_at(&setting, &fake, "dev_b", &one, 0);
    two.round(Way::Both);
    for name in names(&fake) {
        fake.delete(&name, None).unwrap();
    }

    let said = two.carry(Way::Both, Holds::Everywhere);

    assert!(
        matches!(said, Err(Trouble::CloudEmptied { .. })),
        "{said:?}"
    );
    assert!(!names(&fake).contains(&tisty_sync::NAMED.to_string()));
}
