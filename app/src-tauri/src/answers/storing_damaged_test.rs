use std::sync::Arc;

use tisty_carrier::{Cloud, Expect, Hitch, Last, Moved, Remote, Sealed, Stepped, Trouble, Turning};
use tisty_core::config::Holds;
use tisty_share_proto::cloud::CloudKey;
use tisty_share_proto::seed::Seed;

use super::*;
use crate::answers::papers::read_minded;
use crate::handed::tests::Shelf;

const CLOUD: &str = "store_one";
const OLDER: &str = "# El plan\n\nlo que quedó en el otro equipo\n";
const LAST: &str = "# El plan\n\nlo último, que solo tiene quien lo escribió en el suyo\n";

struct Machine {
    session: Mutex<Session>,
    home: std::path::PathBuf,
    _room: tempfile::TempDir,
}

fn key(turned: u32) -> CloudKey {
    CloudKey::of_turn(&Seed::from_bytes(&[7; 32]), turned)
}

fn machine() -> Machine {
    let room = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(room.path().join("data"), room.path().join("config"));
    let mut session = Session::at(paths).unwrap();
    let here = session.config.device_id.clone();
    session
        .commit(tisty_core::Op::DeviceJoin {
            d: here,
            k: Some(tisty_core::DeviceKind::Machine),
            p: None,
        })
        .unwrap();
    Machine {
        home: room.path().join("cloud"),
        session: Mutex::new(session),
        _room: room,
    }
}

impl Machine {
    fn device(&self) -> tisty_core::DeviceId {
        held(&self.session).config.device_id.clone()
    }

    fn keeps_the_store_of(&self, other: &Machine) {
        let stores = [other, self].map(|one| held(&one.session).paths.store());
        let [theirs, ours] = stores.map(|store| store.join(tisty_core::store::MARKER));
        std::fs::copy(theirs, ours).unwrap();
    }

    fn knows(&self, other: &Machine) {
        let paths = held(&other.session).paths.clone();
        let shown = tisty_core::signing::shown_kept(&paths, &other.device()).unwrap();
        let data = held(&self.session).paths.data().to_path_buf();
        tisty_core::vouched::confirm(&data, &other.device(), &shown);
    }

    // As the window goes round: what comes is read, and whatever nobody answers for is told.
    fn round(&self, plain: &Arc<Shelf>) -> Result<Moved, Trouble> {
        let sealed = Sealed::opened(plain.clone(), key(0), CLOUD, &key(0).named_for(CLOUD));
        let carrier = Cloud::over(Arc::new(sealed.unwrap()), self.home.clone());
        let (here, alive) = {
            let session = held(&self.session);
            let alive: Vec<String> = session
                .state
                .docs
                .values()
                .map(|one| one.file.clone())
                .collect();
            (
                tisty_carrier::Here::of(&session.paths, &session.config),
                alive,
            )
        };
        let mut quiet = |_: tisty_carrier::Reached| {};
        let done = tisty_carrier::Carrier::carry(
            &carrier,
            &here,
            tisty_carrier::Round {
                way: tisty_carrier::Way::Both,
                alive: &alive,
                holds: Holds::Everywhere,
                saying: &mut quiet,
            },
        )?;
        held(&self.session).reload().unwrap();
        let docs = held(&self.session).paths.docs();
        retold(
            &mut held(&self.session),
            read_stamped(&docs, &done.to_answer()),
        );
        Ok(done)
    }

    fn writes(&self, file: &str, body: &str) {
        let mut session = held(&self.session);
        tisty_core::docs::write(&session.paths.docs(), file, body).unwrap();
        assert!(session.retell(file, body, None));
    }

    fn body(&self, file: &str) -> String {
        tisty_core::docs::read(&held(&self.session).paths.docs(), file).unwrap()
    }

    fn last(&self, file: &str) -> Option<String> {
        let session = held(&self.session);
        let kept = session.state.docs.values().find(|one| one.file == file);
        kept.and_then(|one| one.print.clone())
    }

    fn told(&self) -> usize {
        let store = held(&self.session).paths.store();
        tisty_core::store::read_all(store).unwrap().len()
    }

    fn rekeys(&self, plain: &Arc<Shelf>) -> Result<(), Hitch> {
        let files: Vec<String> = {
            let session = held(&self.session);
            let docs = session.state.docs.values();
            docs.map(|one| one.file.clone()).collect()
        };
        let known: std::collections::BTreeMap<String, Option<Last>> = files
            .into_iter()
            .map(|file| {
                let last = crate::damaged::last_text(&self.session, &file);
                (file, last)
            })
            .collect();
        let lasts = tisty_carrier::Lasts {
            data: held(&self.session).paths.data().to_path_buf(),
            said: Box::new(move |file: &str| known.get(file).cloned().flatten()),
        };
        let keys = (key(0), key(1));
        let device = self.device();
        let turning = Turning::rekey(plain.clone(), &self.home, keys, CLOUD, &device.0)?;
        let mut turning = turning.knowing(lasts);
        for _ in 0..200 {
            if turning.step()? == Stepped::Closed {
                return Ok(());
            }
        }
        panic!("the copy never ended");
    }
}

fn spoiled(plain: &Shelf, name: &str) -> Vec<u8> {
    let mut said = Vec::new();
    plain.fetch(name, 0, &mut said).unwrap();
    let middle = said.len() / 2;
    said[middle] ^= 1;
    let held = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(held.path(), &said).unwrap();
    plain.put(name, held.path(), Expect::Any).unwrap();
    said
}

#[test]
fn opening_an_older_text_for_rounds_on_end_never_makes_it_the_last_one() {
    let (one, two) = (machine(), machine());
    let plain = Arc::new(Shelf::default());
    let file = crate::answers::papers::doc_made(&mut held(&one.session), None, None, false)
        .unwrap()
        .id;
    one.writes(&file, "# El plan\n");
    two.keeps_the_store_of(&one);
    one.knows(&two);
    two.knows(&one);
    one.round(&plain).unwrap();
    two.round(&plain).unwrap();
    // Written there, so the history knows that computer said it once.
    two.writes(&file, OLDER);
    two.round(&plain).unwrap();
    one.round(&plain).unwrap();
    assert_eq!(one.body(&file), OLDER);
    one.writes(&file, LAST);
    one.round(&plain).unwrap();
    let there = format!("sealed/docs/{file}.md");
    let damaged = spoiled(&plain, &there);

    let _ = two.round(&plain);
    let (last, told) = (one.last(&file), two.told());
    assert_eq!(
        two.last(&file),
        last,
        "the history says it was written over"
    );
    for _ in 0..4 {
        assert_eq!(read_minded(&two.session, file.clone()).unwrap(), OLDER);
        assert!(!held(&two.session).reread(&file, OLDER));
        let _ = two.round(&plain);
    }

    assert_eq!(two.last(&file), last);
    assert_eq!(two.told(), told, "reading it wrote in the history");
    let mut up = Vec::new();
    plain.fetch(&there, 0, &mut up).unwrap();
    assert_eq!(up, damaged, "the older text went up");

    let stopped = two.rekeys(&plain);
    assert_eq!(
        stopped,
        Err(Hitch::Barred(Trouble::DamagedPapers {
            files: vec![file.clone()],
            unread: None,
        }))
    );
    let told = crate::damaged::stopping(&held(&two.session), std::slice::from_ref(&file));
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].name, "El plan");
    assert_eq!(told[0].on, [held(&two.session).state.called(&one.device())]);

    let turning = Turning::resume_rekey(plain.clone(), &two.home, (key(0), key(1))).unwrap();
    assert!(turning.abort(|| Ok(())).unwrap());
    one.rekeys(&plain).unwrap();
    let next = Sealed::opened(plain.clone(), key(1), CLOUD, &key(1).named_for(CLOUD)).unwrap();
    let mut said = Vec::new();
    next.fetch(&format!("docs/{file}.md"), 0, &mut said)
        .unwrap();
    assert_eq!(String::from_utf8(said).unwrap(), LAST);
}

#[test]
fn a_text_changed_outside_tisty_is_still_told_when_it_is_read() {
    let one = machine();
    let file = crate::answers::papers::doc_made(&mut held(&one.session), None, None, false)
        .unwrap()
        .id;
    one.writes(&file, OLDER);
    let docs = held(&one.session).paths.docs();
    tisty_core::docs::write(&docs, &file, LAST).unwrap();

    read_minded(&one.session, file.clone()).unwrap();

    let print = tisty_core::docs::print_of_text(LAST);
    assert_eq!(one.last(&file), Some(print));
}

#[test]
fn a_text_someone_wrote_over_is_told_again_once_it_is_brought_back_here() {
    let (one, two) = (machine(), machine());
    let plain = Arc::new(Shelf::default());
    let file = crate::answers::papers::doc_made(&mut held(&one.session), None, None, false)
        .unwrap()
        .id;
    one.writes(&file, OLDER);
    two.keeps_the_store_of(&one);
    one.knows(&two);
    two.knows(&one);
    one.round(&plain).unwrap();
    two.round(&plain).unwrap();
    two.writes(&file, LAST);
    two.round(&plain).unwrap();
    one.round(&plain).unwrap();
    assert_eq!(one.body(&file), LAST);
    let docs = held(&one.session).paths.docs();
    tisty_core::docs::write(&docs, &file, OLDER).unwrap();

    read_minded(&one.session, file.clone()).unwrap();

    let print = tisty_core::docs::print_of_text(OLDER);
    assert_eq!(one.last(&file), Some(print));
}

#[test]
fn a_newer_text_left_behind_stays_among_the_versions_of_who_wrote_it() {
    const TAKEN_UP: &str = "# El plan\n\nlo que quedó en el otro, y sigue de aquí\n";
    let (one, two) = (machine(), machine());
    let plain = Arc::new(Shelf::default());
    let file = crate::answers::papers::doc_made(&mut held(&one.session), None, None, false)
        .unwrap()
        .id;
    one.writes(&file, OLDER);
    two.keeps_the_store_of(&one);
    one.knows(&two);
    two.knows(&one);
    one.round(&plain).unwrap();
    two.round(&plain).unwrap();
    one.writes(&file, LAST);
    one.round(&plain).unwrap();
    let there = format!("sealed/docs/{file}.md");
    spoiled(&plain, &there);
    let _ = two.round(&plain);
    assert!(two.rekeys(&plain).is_err());

    two.writes(&file, TAKEN_UP);
    two.round(&plain).unwrap();
    // What the turn puts in the place of the damaged one.
    let sealed = Sealed::opened(plain.clone(), key(0), CLOUD, &key(0).named_for(CLOUD)).unwrap();
    let docs = held(&two.session).paths.docs();
    let at = tisty_core::docs::resolve(&docs, &file).unwrap();
    sealed
        .put(&format!("docs/{file}.md"), &at, Expect::Any)
        .unwrap();
    one.round(&plain).unwrap();

    assert_eq!(one.body(&file), TAKEN_UP);
    let data = held(&one.session).paths.data().to_path_buf();
    let kept = tisty_core::history::versions(&data, &file);
    let print = tisty_core::docs::print_of_text(LAST);
    assert!(kept.iter().any(|one| one.print == print), "{kept:?}");
    let body = tisty_core::history::read(&data, &file, &print);
    assert_eq!(body.as_deref(), Some(LAST));
}

#[test]
fn a_look_given_to_one_language_leaves_alone_another_that_was_written_over_elsewhere() {
    const ES: &str = "---\nlang: es\n---\n\n# El plan\n";
    const EN: &str = "---\nlang: en\n---\n\n# The plan\n";
    const EN_LAST: &str = "---\nlang: en\n---\n\n# The plan\n\nthe last word\n";
    let (one, two) = (machine(), machine());
    let plain = Arc::new(Shelf::default());
    let made = || {
        crate::answers::papers::doc_made(&mut held(&one.session), None, None, false)
            .unwrap()
            .id
    };
    let (es, en) = (made(), made());
    one.writes(&es, ES);
    one.writes(&en, EN);
    let id = |machine: &Machine, file: &str| {
        let session = held(&machine.session);
        let mut docs = session.state.docs.values();
        docs.find(|one| one.file == file).unwrap().id
    };
    let (first, other) = (id(&one, &es), id(&one, &en));
    let joining = held(&one.session).state.joining(other, first);
    held(&one.session).commit_all(joining).unwrap();
    two.keeps_the_store_of(&one);
    one.knows(&two);
    two.knows(&one);
    one.round(&plain).unwrap();
    two.round(&plain).unwrap();
    one.writes(&en, EN_LAST);
    one.round(&plain).unwrap();
    spoiled(&plain, &format!("sealed/docs/{en}.md"));
    let _ = two.round(&plain);
    let last = one.last(&en);
    assert_eq!(two.last(&en), last);
    assert_eq!(two.body(&en), EN);
    let dressed = |machine: &Machine| {
        let mut session = held(&machine.session);
        crate::answers::tongues::dressed(
            &mut session,
            &first.to_string(),
            Some("letter".into()),
            false,
            false,
            None,
        )
        .unwrap();
    };

    dressed(&two);

    assert_eq!(two.body(&en), EN);
    assert_eq!(two.last(&en), last);
    dressed(&one);
    assert_ne!(
        one.body(&en),
        EN_LAST,
        "where it is whole it takes the look"
    );
}

#[test]
fn an_older_text_someone_chooses_on_purpose_is_told_as_the_last_one() {
    let (one, two) = (machine(), machine());
    let plain = Arc::new(Shelf::default());
    let file = crate::answers::papers::doc_made(&mut held(&one.session), None, None, false)
        .unwrap()
        .id;
    one.writes(&file, OLDER);
    two.keeps_the_store_of(&one);
    one.knows(&two);
    two.knows(&one);
    one.round(&plain).unwrap();
    two.round(&plain).unwrap();
    one.writes(&file, LAST);
    one.round(&plain).unwrap();
    spoiled(&plain, &format!("sealed/docs/{file}.md"));
    let _ = two.round(&plain);

    two.writes(&file, OLDER);

    let print = tisty_core::docs::print_of_text(OLDER);
    assert_eq!(two.last(&file), Some(print));
}

#[test]
fn hanging_a_page_in_a_book_left_behind_never_makes_its_older_text_the_last_one() {
    let (one, two) = (machine(), machine());
    let plain = Arc::new(Shelf::default());
    let made = || {
        crate::answers::papers::doc_made(&mut held(&one.session), None, None, false)
            .unwrap()
            .id
    };
    let (book, page) = (made(), made());
    let older = format!("# El libro\n\n![Uno](tisty:doc/{page})\n");
    let later = format!("# El libro\n\nlo último\n\n![Uno](tisty:doc/{page})\n");
    one.writes(&book, &older);
    one.writes(&page, "# Uno\n");
    two.keeps_the_store_of(&one);
    one.knows(&two);
    two.knows(&one);
    one.round(&plain).unwrap();
    two.round(&plain).unwrap();
    one.writes(&book, &later);
    one.round(&plain).unwrap();
    spoiled(&plain, &format!("sealed/docs/{book}.md"));
    let _ = two.round(&plain);
    assert_eq!(two.body(&book), older);
    let last = one.last(&book);
    let id = |file: &str| {
        let session = held(&two.session);
        let mut docs = session.state.docs.values();
        docs.find(|one| one.file == file).unwrap().id
    };
    let (up, under) = (id(&book), id(&page));

    crate::answers::papers::hung_under(&mut held(&two.session), under, Some(up)).unwrap();

    assert_eq!(held(&two.session).state.docs[&under].page_of, Some(up));
    assert_eq!(two.last(&book), last);
}
