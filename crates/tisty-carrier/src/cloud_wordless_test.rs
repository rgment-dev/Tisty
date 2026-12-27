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

const ID: &str = "store/.store-id";

// In the app a cloud goes by the id of the store it was sealed with.
const OURS: &str = "01MAVRWT2P57BHQRR9MNCG8W7Y";

fn turned_key(turned: u32) -> CloudKey {
    CloudKey::of_turn(&Seed::from_bytes(&[7; 32]), turned)
}

fn read_by(setting: &Setting, remote: Arc<dyn Remote>, device: &str, turned: u32) -> Desk {
    let sealed = crate::Sealed::new(remote, turned_key(turned), OURS);
    Desk {
        here: desk(setting, device).here,
        carrier: Arc::new(Cloud::over(Arc::new(sealed), home_of(setting, device))),
    }
}

fn joined_by(setting: &Setting, fake: &Arc<Fake>, device: &str, turned: u32, with: &Desk) -> Desk {
    let two = read_by(setting, fake.clone(), device, turned);
    two.vouches_for(with);
    with.vouches_for(&two);
    two
}

fn the_key_changes(setting: &Setting, fake: &Arc<Fake>) {
    let home = home_of(setting, "dev_a");
    let keys = (turned_key(0), turned_key(1));
    to_the_end(&mut Turning::rekey(fake.clone(), &home, keys, OURS, "dev_a").unwrap());
}

/// A cloud sealed under the id of its store, and a second computer that has its key and syncs there.
fn known_by_its_store(setting: &Setting, fake: &Arc<Fake>, turned: u32) -> (Desk, Desk) {
    let store = setting.room.path().join("dev_a").join("data").join(STORE);
    std::fs::create_dir_all(&store).unwrap();
    std::fs::write(store.join(tisty_sync::MARKER), OURS).unwrap();
    let one = written(setting);
    let home = home_of(setting, "dev_a");
    let on = Turning::begin(fake.clone(), &home, turned_key(0), OURS, "dev_a", Turn::On);
    to_the_end(&mut on.unwrap());
    if turned == 1 {
        the_key_changes(setting, fake);
    }
    let two = joined_by(setting, fake, "dev_b", turned, &one);
    two.round(Way::Both);
    (one, two)
}

fn all_is_said_again(setting: &Setting, fake: &Arc<Fake>, turned: u32, (one, two): (&Desk, &Desk)) {
    assert_eq!(read_at(&**fake, ID), OURS.as_bytes(), "{}", setting.name);
    let said = tisty_sync::Sealing::Sealed(tisty_sync::SealedAs::of(OURS, turned));
    assert_eq!(tisty_sync::sealing_in(&word(fake)), said);
    let three = joined_by(setting, fake, "dev_c", turned, one);
    three.vouches_for(two);
    three.round(Way::Both);
    assert_eq!(
        three.titles(),
        ["antes de cifrar", "escrito sin la palabra"]
    );
}

fn stays_without_its_id(fake: &Fake, two: &Desk, why: &str) {
    let there = names(fake);
    assert!(!there.contains(&ID.to_string()), "{why}");
    let said = two.carry(Way::Both, Holds::Everywhere);
    assert!(said.is_err(), "{why}: {said:?}");
    assert_eq!(names(fake), there, "{why}");
}

#[test]
fn a_computer_with_the_key_says_again_which_store_a_sealed_cloud_holds() {
    for turned in [0, 1] {
        for gone in [&[ID][..], &[tisty_sync::NAMED, ID][..]] {
            for (setting, fake) in each_kind(|fake| fake) {
                let (one, two) = known_by_its_store(&setting, &fake, turned);
                for name in gone {
                    fake.delete(name, None).unwrap();
                }
                two.wrote("escrito sin la palabra");

                two.round(Way::Both);

                all_is_said_again(&setting, &fake, turned, (&one, &two));
            }
        }
    }
}

#[test]
fn the_word_goes_back_before_the_id_and_a_cut_between_leaves_no_id_alone() {
    let mut ids = 0;
    for passing in 0..40 {
        let (setting, fake) = drive();
        let (one, two) = known_by_its_store(&setting, &fake, 0);
        fake.delete(tisty_sync::NAMED, None).unwrap();
        fake.delete(ID, None).unwrap();
        let cutting = cutting::Cutting::over(&fake);
        cutting.cut_after(passing);
        let shaky = read_by(&setting, cutting, "dev_b", 0);

        let _ = shaky.carry(Way::Both, Holds::Everywhere);

        let there = names(&fake);
        if there.contains(&ID.to_string()) {
            ids += 1;
            assert!(there.contains(&tisty_sync::NAMED.to_string()), "{passing}");
        }
        two.wrote("escrito sin la palabra");
        two.round(Way::Both);
        all_is_said_again(&setting, &fake, 0, (&one, &two));
    }
    assert!(ids > 0 && ids < 40, "{ids}");
}

#[test]
fn the_id_is_not_put_back_by_a_newcomer_nor_with_the_key_before_nor_by_another_store() {
    let (setting, fake) = drive();
    let (one, two) = known_by_its_store(&setting, &fake, 0);
    fake.delete(ID, None).unwrap();
    let new = joined_by(&setting, &fake, "dev_c", 0, &one);
    new.wrote("recién llegado");
    let store = new.here.data.join(STORE).join(tisty_sync::MARKER);
    std::fs::write(&store, OURS).unwrap();
    stays_without_its_id(&fake, &new, "a newcomer");

    let marker = two.here.data.join(STORE).join(tisty_sync::MARKER);
    std::fs::write(&marker, "01MAVRWT2P57BHQRR9MNCG8W7Z").unwrap();
    stays_without_its_id(&fake, &two, "another store");
    std::fs::write(&marker, OURS).unwrap();

    the_key_changes(&setting, &fake);
    stays_without_its_id(&fake, &two, "the key before");
}

#[test]
fn the_id_is_not_put_back_where_someone_moved_away_nor_while_it_turns_nor_with_nothing_that_opens()
{
    let (setting, fake) = drive();
    let (_one, two) = known_by_its_store(&setting, &fake, 0);
    fake.delete(ID, None).unwrap();

    put_at(&*fake, tisty_core::moved::NAMED, b"moved on");
    stays_without_its_id(&fake, &two, "someone moved away");
    fake.delete(tisty_core::moved::NAMED, None).unwrap();

    let rests = word(&fake);
    for phase in ["rekey:copying:dev_z:1", "copying:open:dev_z:1"] {
        let turning = format!("{rests}sealing = \"{phase}\"\n");
        put_at(&*fake, tisty_sync::NAMED, turning.as_bytes());
        stays_without_its_id(&fake, &two, phase);
    }
    put_at(&*fake, tisty_sync::NAMED, rests.as_bytes());

    let copies = names(&fake)
        .into_iter()
        .filter(|name| name.starts_with("sealed/") && name != "sealed/sealed.mark");
    for name in copies {
        put_at(&*fake, &name, &[0; 200]);
    }
    stays_without_its_id(&fake, &two, "nothing opens");
}

#[test]
fn a_wipe_cut_anywhere_is_never_undone_by_a_computer_that_still_has_the_key() {
    let mut without = 0;
    for passing in 0..60 {
        let (setting, fake) = drive();
        let (_one, two) = known_by_its_store(&setting, &fake, 0);
        put_at(&*fake, tisty_core::moved::NAMED, b"moved on");
        let cutting = cutting::Cutting::over(&fake);
        cutting.cut_after(passing);
        let _ = read_by(&setting, cutting, "dev_z", 0).carrier.wipe();
        let had = names(&fake).contains(&ID.to_string());
        without += usize::from(!had);

        let _ = two.carry(Way::Both, Holds::Everywhere);

        assert_eq!(names(&fake).contains(&ID.to_string()), had, "{passing}");
    }
    assert!(without > 0);
}
