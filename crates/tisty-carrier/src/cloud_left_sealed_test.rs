use super::*;

const ALIEN: [&str; 10] = [
    "docs/informe-2024.md",
    "docs/dev_sin_carpeta-0001.md",
    "store/viaje/000001.jpg",
    "attachments/mi foto.jpg",
    "attachments/recibo.pdf",
    "attachments/viaje/playa-0123abcd.jpg",
    "fotos/vacaciones.jpg",
    "notas.txt",
    "docs/informe.pdf",
    "store/leeme.txt",
];

fn put(fake: &Fake, name: &str, body: &[u8]) {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("one");
    std::fs::write(&from, body).unwrap();
    fake.put(name, &from, Expect::Any).unwrap();
}

fn sealed_carrier(setting: &Setting, remote: Arc<dyn Remote>) -> Cloud {
    let sealed: Arc<dyn Remote> = Arc::new(crate::Sealed::new(remote, key(), CLOUD));
    Cloud::over(sealed, home_of(setting, "dev_a"))
}

/// Sealed with an attachment too, never asked to delete the plain copy, and then left.
fn left_sealed(setting: &Setting, fake: &Arc<Fake>) -> Desk {
    let base = written(setting);
    let kept = base.kept("foto.jpg", b"los bytes de una foto");
    base.store()
        .append(kept.told(tisty_core::attach::Via::Window))
        .unwrap();
    base.round(Way::Both);
    to_the_end(&mut turned(fake, setting).unwrap());
    let one = Desk {
        here: base.here,
        carrier: Arc::new(sealed_carrier(setting, fake.clone())),
    };
    one.round(Way::Both);
    one.carrier.leave_word("se fue").unwrap();
    one
}

fn names(fake: &Fake) -> Vec<String> {
    fake.list("")
        .unwrap()
        .into_iter()
        .map(|one| one.name)
        .collect()
}

fn in_the_clear(fake: &Fake) -> Vec<String> {
    names(fake)
        .into_iter()
        .filter(|name| !name.starts_with("sealed/"))
        .filter(|name| !crate::sealed::stays_plain(name, false))
        .collect()
}

fn emptied(setting: &Setting, one: &Desk, remote: Arc<dyn Remote>) -> Result<usize, Trouble> {
    waited_out(setting, "dev_a");
    let carrier = sealed_carrier(setting, remote);
    match crate::all_home(&carrier, &one.here, &[])? {
        true => carrier.wipe(),
        false => Err(Trouble::NotNow("not everything is home".into())),
    }
}

#[test]
fn a_sealed_cloud_read_in_the_clear_is_refused_and_keeps_every_copy() {
    for (setting, fake) in each_kind(|fake| fake) {
        let who = &setting.name;
        let one = left_sealed(&setting, &fake);
        let before = names(&fake);
        let plain: Arc<dyn Remote> = fake.clone();
        let carrier = Cloud::over(plain, home_of(&setting, "dev_a"));

        let home = crate::all_home(&carrier, &one.here, &[]);
        let gone = carrier.wipe();

        assert!(matches!(home, Err(Trouble::Sealed(_))), "{who}: {home:?}");
        assert!(matches!(gone, Err(Trouble::Sealed(_))), "{who}: {gone:?}");
        assert_eq!(names(&fake), before, "{who}");
    }
}

#[test]
fn emptying_a_sealed_cloud_takes_the_plain_copy_nobody_deleted_with_it() {
    for (setting, fake) in each_kind(|fake| fake) {
        let who = &setting.name;
        let one = left_sealed(&setting, &fake);
        let copies = in_the_clear(&fake);
        for top in ["store/", "docs/", "attachments/"] {
            assert!(
                copies.iter().any(|name| name.starts_with(top)),
                "{who}: {copies:?}"
            );
        }

        emptied(&setting, &one, fake.clone()).unwrap();

        assert_eq!(
            names(&fake),
            [tisty_core::moved::NAMED, "sealed/sealed.mark"],
            "{who}"
        );
    }
}

#[test]
fn emptying_a_sealed_cloud_never_touches_what_tisty_did_not_write() {
    for (setting, fake) in each_kind(|fake| fake) {
        let who = &setting.name;
        // Some were there when the place was sealed, and the rest came after.
        let (before, after) = ALIEN.split_at(ALIEN.len() / 2);
        for name in before {
            put(&fake, name, b"de la persona");
        }
        let one = left_sealed(&setting, &fake);
        for name in after {
            put(&fake, name, b"de la persona");
        }

        emptied(&setting, &one, fake.clone()).unwrap();

        let mut left = in_the_clear(&fake);
        left.retain(|name| name != tisty_core::moved::NAMED);
        let mut alien = ALIEN.map(String::from);
        left.sort();
        alien.sort();
        assert_eq!(left, alien, "{who}");
    }
}

#[test]
fn what_was_deleted_after_sealing_goes_from_the_plain_copy_too() {
    let (setting, fake) = drive();
    let one = left_sealed(&setting, &fake);
    for name in [
        "docs/dev_a-0002.md",
        "docs/a-0003.md",
        "store/dev_a/000001.hilo",
        "attachments/borrada-0123abcd.jpg",
        "attachments/0f/de-una-version-vieja-0123abcd.jpg",
    ] {
        put(&fake, name, b"borrado despues de cifrar");
    }

    emptied(&setting, &one, fake.clone()).unwrap();

    assert!(in_the_clear(&fake).is_empty());
}

#[test]
fn a_document_left_in_the_clear_goes_though_the_history_beside_it_already_went() {
    let (setting, fake) = drive();
    let one = left_sealed(&setting, &fake);
    fake.delete("store/dev_a/active.tisty", None).unwrap();
    assert!(in_the_clear(&fake).contains(&doc_name()));

    emptied(&setting, &one, fake.clone()).unwrap();

    assert!(in_the_clear(&fake).is_empty());
}

#[test]
fn an_attachment_only_in_the_clear_holds_the_emptying_back_until_it_is_home() {
    let (setting, fake) = drive();
    let one = left_sealed(&setting, &fake);
    let kept = one.kept("lenta.mov", b"subida que termino despues de cifrar");
    one.store()
        .append(kept.told(tisty_core::attach::Via::Window))
        .unwrap();
    let at = tisty_core::attach::resolve(&kept.at, &one.here.data).unwrap();
    let body = std::fs::read(&at).unwrap();
    put(&fake, &kept.at, &body);
    std::fs::remove_file(&at).unwrap();
    let before = names(&fake);

    let held = emptied(&setting, &one, fake.clone());

    assert!(matches!(held, Err(Trouble::NotNow(_))), "{held:?}");
    assert_eq!(names(&fake), before);
    std::fs::write(&at, &body).unwrap();
    emptied(&setting, &one, fake.clone()).unwrap();
    assert!(in_the_clear(&fake).is_empty());
}

#[test]
fn a_cloud_decrypted_since_it_was_left_is_refused_once_and_then_read_in_the_clear() {
    let (setting, fake) = drive();
    let one = left_sealed(&setting, &fake);
    let plain: Arc<dyn Remote> = fake.clone();
    let mut theirs = Turning::begin(
        plain.clone(),
        &home_of(&setting, "dev_b"),
        key(),
        CLOUD,
        "dev_b",
        Turn::Off,
    )
    .unwrap();
    to_the_end(&mut theirs);

    let first = emptied(&setting, &one, fake.clone());

    assert!(matches!(first, Err(Trouble::Unsealed(_))), "{first:?}");
    let home = home_of(&setting, "dev_a");
    assert_eq!(
        tisty_sync::sealing_of(&super::super::super::standing::mirrored_at(&home)),
        tisty_sync::Sealing::Plain
    );
    waited_out(&setting, "dev_a");
    let carrier = Cloud::over(plain, &home);
    assert_eq!(crate::all_home(&carrier, &one.here, &[]), Ok(true));
    carrier.wipe().unwrap();
    assert_eq!(names(&fake), [tisty_core::moved::NAMED]);
}

#[test]
fn a_sealed_cloud_says_how_far_its_emptying_went_over_both_copies() {
    let (setting, fake) = drive();
    let one = left_sealed(&setting, &fake);
    let before = names(&fake).len();
    let mut told = Vec::new();

    let gone = one
        .carrier
        .wipe_along(&mut |gone, of| told.push((gone, of)))
        .unwrap();

    assert_eq!(gone, before - names(&fake).len());
    let whole: Vec<(usize, usize)> = (0..=gone).map(|one| (one, gone)).collect();
    assert_eq!(told, whole);
}

#[test]
fn an_emptying_cut_anywhere_is_taken_up_again_and_never_leaves_only_the_plain_copy() {
    for at in 0..3 {
        let calls = {
            let (setting, fake) = each_kind(|fake| fake).remove(at);
            let one = left_sealed(&setting, &fake);
            let before = fake.counts().requests;
            emptied(&setting, &one, fake.clone()).unwrap();
            fake.counts().requests - before
        };
        for cut in 0..calls as usize {
            let (setting, fake) = each_kind(|fake| fake).remove(at);
            let who = format!("{} cut at {cut}", setting.name);
            let one = left_sealed(&setting, &fake);
            let whole = names(&fake)
                .iter()
                .filter(|name| name.starts_with("sealed/"))
                .count();
            fake.fail_after(
                cut,
                Hitch::Limited {
                    wait: Duration::from_secs(61),
                },
            );

            let first = emptied(&setting, &one, fake.clone());
            let sealed = names(&fake)
                .iter()
                .filter(|name| name.starts_with("sealed/"))
                .count();
            assert!(
                in_the_clear(&fake).is_empty() || sealed == whole,
                "{who}: sealed copies went before the plain ones"
            );
            if first.is_err() {
                emptied(&setting, &one, fake.clone())
                    .unwrap_or_else(|why| panic!("{who}: {why:?}"));
            }

            assert_eq!(
                names(&fake),
                [tisty_core::moved::NAMED, "sealed/sealed.mark"],
                "{who}"
            );
            assert_eq!(one.titles(), ["antes de cifrar"], "{who}");
            assert!(one.doc(DOC).is_some(), "{who}");
        }
    }
}

fn copied(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let at = entry.unwrap().path();
        let there = to.join(at.file_name().unwrap());
        match at.is_dir() {
            true => copied(&at, &there),
            false => std::fs::copy(&at, &there).map(|_| ()).unwrap(),
        }
    }
}

#[test]
fn an_emptying_whose_tisty_was_closed_half_way_is_taken_up_again() {
    let calls = {
        let (setting, fake) = drive();
        let one = left_sealed(&setting, &fake);
        let before = fake.counts().requests;
        one.carrier.wipe().unwrap();
        fake.counts().requests - before
    };
    for cut in 0..calls as usize {
        let (setting, fake) = drive();
        let one = left_sealed(&setting, &fake);
        let home = home_of(&setting, "dev_a");
        let kept = setting.room.path().join("as-it-was");
        copied(&home, &kept);
        let paused = Hitch::Limited {
            wait: Duration::from_secs(61),
        };
        fake.fail_after(cut, paused);
        let _ = one.carrier.wipe();
        // Closed at once, it wrote down nothing of what had already gone.
        let _ = std::fs::remove_dir_all(&home);
        copied(&kept, &home);

        let again = emptied(&setting, &one, fake.clone());

        let holding: Vec<String> = names(&fake)
            .into_iter()
            .filter(|name| name != "sealed/sealed.mark")
            .filter(|name| !crate::sealed::stays_plain(name, false))
            .collect();
        assert!(holding.is_empty(), "cut {cut}: {again:?}: {holding:?}");
        // With every copy gone and only the names of the place left, the retry says it was found emptied.
        assert!(
            matches!(again, Ok(_) | Err(Trouble::CloudEmptied { .. })),
            "cut {cut}: {again:?}"
        );
    }
}
