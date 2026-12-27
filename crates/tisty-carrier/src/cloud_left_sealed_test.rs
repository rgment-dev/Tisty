use super::*;
use std::collections::BTreeSet;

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

fn wiped(setting: &Setting, one: &Desk, remote: Arc<dyn Remote>) -> crate::Wiped {
    waited_out(setting, "dev_a");
    let carrier = sealed_carrier(setting, remote);
    assert_eq!(crate::all_home(&carrier, &one.here, &[]), Ok(true));
    carrier
        .wipe_along(&crate::vouched_for(&one.here), &mut |_, _| {})
        .unwrap()
}

struct Away {
    one: Desk,
    name: String,
    body: Vec<u8>,
    at: std::path::PathBuf,
}

/// An attachment the log knows, missing here and standing only in the clear.
fn only_in_the_clear(setting: &Setting, fake: &Arc<Fake>) -> Away {
    let one = left_sealed(setting, fake);
    let kept = one.kept("lenta.mov", b"subida que termino despues de cifrar");
    one.store()
        .append(kept.told(tisty_core::attach::Via::Window))
        .unwrap();
    let at = tisty_core::attach::resolve(&kept.at, &one.here.data).unwrap();
    let body = std::fs::read(&at).unwrap();
    put(fake, &kept.at, &body);
    std::fs::remove_file(&at).unwrap();
    Away {
        one,
        name: kept.at,
        body,
        at,
    }
}

fn beside(at: &std::path::Path) -> Vec<std::ffi::OsString> {
    let mut all: Vec<std::ffi::OsString> = std::fs::read_dir(at.parent().unwrap())
        .unwrap()
        .map(|one| one.unwrap().file_name())
        .collect();
    all.sort();
    all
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
    let body = b"borrado despues de cifrar";
    let stamp = &sha_of(body)[2..10];
    for name in [
        "docs/dev_a-0002.md",
        "docs/a-0003.md",
        "store/dev_a/000001.hilo",
        &format!("attachments/borrada-{stamp}.jpg"),
        &format!("attachments/0f/de-una-version-vieja-{stamp}.jpg"),
    ] {
        put(&fake, name, body);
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
fn an_attachment_only_in_the_clear_is_brought_home_and_then_the_cloud_is_emptied() {
    for (setting, fake) in each_kind(|fake| fake) {
        let who = &setting.name;
        let away = only_in_the_clear(&setting, &fake);

        emptied(&setting, &away.one, fake.clone()).unwrap();

        assert_eq!(away.one.held(&away.name), Some(away.body), "{who}");
        assert!(in_the_clear(&fake).is_empty(), "{who}");
    }
}

#[test]
fn an_attachment_whose_clear_copy_holds_other_bytes_holds_the_emptying_back() {
    for (setting, fake) in each_kind(|fake| fake) {
        let who = &setting.name;
        let away = only_in_the_clear(&setting, &fake);
        fake.delete(&away.name, None).unwrap();
        put(&fake, &away.name, &vec![b'x'; away.body.len()]);
        let before = names(&fake);
        let here = beside(&away.at);

        let held = emptied(&setting, &away.one, fake.clone());

        assert!(matches!(held, Err(Trouble::NotNow(_))), "{who}: {held:?}");
        let missing = sealed_carrier(&setting, fake.clone())
            .home_from_the_clear(&away.one.here)
            .unwrap();
        assert_eq!(missing, [away.name.as_str()], "{who}");
        assert_eq!(names(&fake), before, "{who}");
        assert_eq!(away.one.held(&away.name), None, "{who}");
        assert_eq!(beside(&away.at), here, "{who}");
    }
}

#[test]
fn a_provider_failing_anywhere_never_costs_an_attachment_that_is_not_home_yet() {
    for at in 0..3 {
        let calls = {
            let (setting, fake) = each_kind(|fake| fake).remove(at);
            let away = only_in_the_clear(&setting, &fake);
            let before = fake.counts().requests;
            emptied(&setting, &away.one, fake.clone()).unwrap();
            fake.counts().requests - before
        };
        for cut in 0..calls as usize {
            let (setting, fake) = each_kind(|fake| fake).remove(at);
            let who = format!("{} cut at {cut}", setting.name);
            let away = only_in_the_clear(&setting, &fake);
            let clear = in_the_clear(&fake);
            fake.fail_after(
                cut,
                Hitch::Limited {
                    wait: Duration::from_secs(61),
                },
            );

            let first = emptied(&setting, &away.one, fake.clone());

            if away.one.held(&away.name).as_ref() != Some(&away.body) {
                assert_eq!(in_the_clear(&fake), clear, "{who}: {first:?}");
            }
            if first.is_err() {
                emptied(&setting, &away.one, fake.clone())
                    .unwrap_or_else(|why| panic!("{who}: {why:?}"));
            }
            assert_eq!(away.one.held(&away.name), Some(away.body), "{who}");
            assert!(in_the_clear(&fake).is_empty(), "{who}");
        }
    }
}

fn sha_of(body: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(body)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Bytes whose stamp happens to be all digits, so it reads like a date.
fn stamped_like_a_date() -> (String, Vec<u8>) {
    (0u32..)
        .find_map(|turn| {
            let body = format!("foto {turn}").into_bytes();
            let said = sha_of(&body);
            let stamp = &said[2..10];
            stamp
                .bytes()
                .all(|one| one.is_ascii_digit())
                .then(|| (format!("attachments/x-{stamp}.jpg"), body))
        })
        .unwrap()
}

#[test]
fn a_name_that_ends_like_tistys_stamp_is_only_tistys_when_the_log_or_the_bytes_say_so() {
    for (setting, fake) in each_kind(|fake| fake) {
        let who = &setting.name;
        let one = left_sealed(&setting, &fake);
        let theirs = [
            "attachments/build-4ea7601d.zip",
            "attachments/fiesta-20240101.jpg",
        ];
        let (ours, body) = stamped_like_a_date();
        for name in theirs {
            put(&fake, name, b"de la persona");
        }
        put(&fake, &ours, &body);

        let done = wiped(&setting, &one, fake.clone());

        assert_eq!(done.left, 2, "{who}");
        let mut left = in_the_clear(&fake);
        left.sort();
        assert_eq!(left, theirs, "{who}");
    }
}

#[test]
fn an_attachment_only_in_a_folder_of_the_older_layout_is_brought_home_before_it_goes() {
    for (setting, fake) in each_kind(|fake| fake) {
        let who = &setting.name;
        let away = only_in_the_clear(&setting, &fake);
        let older = away.name.replace("attachments/", "attachments/ab/");
        fake.delete(&away.name, None).unwrap();
        put(&fake, &older, &away.body);

        emptied(&setting, &away.one, fake.clone()).unwrap();

        assert_eq!(away.one.held(&away.name), Some(away.body), "{who}");
        assert!(in_the_clear(&fake).is_empty(), "{who}");
    }
}

#[test]
fn what_was_said_at_the_door_goes_and_the_rest_in_that_folder_stays() {
    for (setting, fake) in each_kind(|fake| fake) {
        let who = &setting.name;
        let one = left_sealed(&setting, &fake);
        for name in [
            "knock/dev_z.ask",
            "knock/dev_z.key",
            "knock/dev_z.giver",
            "knock/dev_z.open",
            "knock/unsealed.json",
            "knock/notas.txt",
            "knock/claves.key",
            "knock/dentro/dev_z.ask",
        ] {
            put(&fake, name, b"{}");
        }

        let done = wiped(&setting, &one, fake.clone());

        let mut left = in_the_clear(&fake);
        left.sort();
        let theirs = [
            "knock/claves.key",
            "knock/dentro/dev_z.ask",
            "knock/notas.txt",
        ];
        assert_eq!(left, theirs, "{who}");
        assert_eq!(done.left, 3, "{who}");
    }
}

#[test]
fn a_conflict_copy_the_provider_made_stays_and_is_counted() {
    for (setting, fake) in each_kind(|fake| fake) {
        let who = &setting.name;
        let one = left_sealed(&setting, &fake);
        let real = in_the_clear(&fake)
            .into_iter()
            .find(|name| name.starts_with("attachments/"))
            .unwrap();
        let copy = real.replace(".jpg", " (1).jpg");
        assert_ne!(copy, real, "{who}");
        put(&fake, &copy, &one.held(&real).unwrap());

        let done = wiped(&setting, &one, fake.clone());

        assert_eq!(in_the_clear(&fake), [copy], "{who}");
        assert_eq!(done.left, 1, "{who}");
    }
}

#[test]
fn an_emptying_says_how_many_files_it_did_not_know_and_never_counts_its_own_marks() {
    for theirs in [&ALIEN[..0], &ALIEN[..]] {
        for (setting, fake) in each_kind(|fake| fake) {
            let who = format!("{} with {}", setting.name, theirs.len());
            let one = left_sealed(&setting, &fake);
            for name in theirs {
                put(&fake, name, b"de la persona");
            }
            for mark in [tisty_core::moved::NAMED, "sealed/sealed.mark"] {
                assert!(names(&fake).iter().any(|name| name == mark), "{who}");
            }

            let done = wiped(&setting, &one, fake.clone());

            assert_eq!(done.left, theirs.len(), "{who}");
        }
    }
}

#[test]
fn a_cloud_never_encrypted_leaves_nothing_it_did_not_know() {
    for (setting, _fake) in each_kind(|fake| fake) {
        let who = &setting.name;
        let one = written(&setting);
        one.carrier.leave_word("se fue").unwrap();
        assert_eq!(crate::all_home(&*one.carrier, &one.here, &[]), Ok(true));

        let done = one
            .carrier
            .wipe_along(&crate::vouched_for(&one.here), &mut |_, _| {})
            .unwrap();

        assert!(done.gone > 0, "{who}");
        assert_eq!(done.left, 0, "{who}");
    }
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
        .wipe_along(&crate::vouched_for(&one.here), &mut |gone, of| {
            told.push((gone, of))
        })
        .unwrap()
        .gone;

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

fn holding(files: &[(&str, &str)]) -> bool {
    let (_setting, fake) = drive();
    for (name, body) in files {
        put(&fake, name, body.as_bytes());
    }
    let machines = BTreeSet::from(["dev_a".to_string()]);
    crate::clear_copies_in(&*fake, &machines).unwrap()
}

#[test]
fn a_place_holds_clear_copies_by_its_plain_word_or_by_what_this_store_wrote_there() {
    let plain = (tisty_sync::NAMED, "shape = 3\n");
    let sealed = (tisty_sync::NAMED, "shape = 3\nsealed = \"store_one\"\n");
    let turning = (
        tisty_sync::NAMED,
        "shape = 3\nsealing = \"copying:seal:dev_b:1\"\n",
    );
    let ours = ("docs/a-0001.md", "# Plan\n");
    let theirs = [("docs/carta.pdf", "a letter"), ("notas.txt", "a list")];

    assert!(!holding(&[]), "an empty place");
    assert!(holding(&[plain]), "a plain word");
    assert!(!holding(&[sealed, ours]), "a sealed word");
    assert!(!holding(&[turning, ours]), "a word half way");
    assert!(holding(&[ours]), "a loose document of ours");
    assert!(!holding(&theirs), "only the person's files");
}
