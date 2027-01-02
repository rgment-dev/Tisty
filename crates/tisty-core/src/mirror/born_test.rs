use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;
use crate::event::{DocAdd, Filed, FolderAdd, Op, OwnKept, Said, Way, Whence, Whose};
use crate::mirror::keys::any_seal;
use crate::mirror::keys::tests::{Brings, IN_A_LINK, Whole};
use crate::mirror::{
    Act, Desk, FILED, Grant, KeysSaid, Outside, Owned, Pause, Place, Side, Texts, due as all_due,
    foresee, round,
};
use crate::model::Kept;
use crate::veiled::{Hides, Seal, veiled};
use crate::{Paths, State, Store, docs};
use jiff::Timestamp;

const HERE: &str = "dev_here";
const THERE: &str = "dev_there";
const WORDS: &str = "# One\n\nWords\n";

fn whose() -> Whose {
    Whose {
        plugin: "one.example".into(),
        loose: false,
    }
}

fn union(folder: FolderId) -> Value {
    json!({
        "of": { "folder": folder, "fields": { "where": "work/{who}" } },
        "to": [{ "place": "out", "at": "{who}/{name}.md", "form": { "as": "body" } }],
        "ways": { "out": true, "back": true },
        "comes": true,
    })
}

fn whole(folder: FolderId) -> Value {
    json!({
        "of": { "folder": folder },
        "to": [{ "place": "out", "at": "{title}.md" }],
        "ways": { "out": true, "back": true },
        "comes": true,
    })
}

/// One computer of the person, with a folder outside that others may share.
struct World {
    _tmp: TempDir,
    paths: Paths,
    home: PathBuf,
    out: PathBuf,
    store: Store,
    book: Book,
    folder: FolderId,
    /// Whether the app here knows how to make the documents of such a union.
    bears: bool,
    /// One that whoever set the union may not take.
    locked: Option<DocId>,
    keys: KeysSaid,
}

impl World {
    fn new(union: impl Fn(FolderId) -> Value) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
        let out = tmp.path().join("out");
        std::fs::create_dir_all(&out).unwrap();
        let mut world = Self::on(tmp, paths, out, HERE, ulid::Ulid::from_parts(1, 1));
        let folder = world.folder;
        let d = FolderAdd {
            name: "Notes".into(),
            order: "a0".into(),
            parent: None,
            icon: None,
            color: None,
            computer: None,
        };
        world.append(Op::FolderAdd { id: folder, d });
        world.sets(union(folder));
        world
    }

    fn sets(&mut self, union: Value) {
        let union: Union = serde_json::from_value(union).unwrap();
        let all = vec![("m".to_owned(), Some(union))];
        let by = self.store.device();
        let ops = self.state().mirroring(by, Timestamp::now(), &whose(), all);
        self.store.append_batch(ops.unwrap()).unwrap();
        self.agree();
    }

    fn on(tmp: TempDir, paths: Paths, out: PathBuf, by: &str, folder: FolderId) -> Self {
        let mut world = Self {
            home: paths.data().join(format!("mirrors-{by}")),
            store: Store::open(paths.store(), DeviceId(by.into())).unwrap(),
            book: Book::fresh(by),
            _tmp: tmp,
            paths,
            out,
            folder,
            bears: true,
            locked: None,
            keys: KeysSaid::default(),
        };
        let d = DeviceId(by.into());
        world.append(Op::DeviceJoin {
            d,
            k: None,
            p: None,
        });
        world
    }

    /// Another computer with the same folder outside, that has all the first one said by now.
    fn other(&self) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
        copied(self.paths.data(), paths.data());
        let mut other = Self::on(tmp, paths, self.out.clone(), THERE, self.folder);
        other.agree();
        other
    }

    /// What the other said arrives.
    fn hears(&self, other: &Self) {
        copied(&other.paths.store(), &self.paths.store());
        copied(&other.paths.docs(), &self.paths.docs());
    }

    /// Which file each document of the other went to arrives, and the documents do not.
    fn hears_of_files(&mut self, other: &Self) {
        let its = other.state().plugin_data.drawer(&whose(), FILED).cloned();
        for (slot, held) in its.unwrap() {
            let d = OwnKept {
                whose: whose(),
                drawer: FILED.into(),
                of: slot.of,
                key: slot.key,
                value: Some(held.value),
            };
            self.append(Op::OwnKept { d });
        }
    }

    fn append(&mut self, op: Op) {
        self.store.words_from(Some(Whence::by(Way::Typed)));
        self.store.append(op).unwrap();
        self.store.words_from(None);
    }

    fn agree(&mut self) {
        let state = self.state();
        for set in state.mirrors() {
            let grant = Grant {
                said: set.print(),
                hands: Default::default(),
                roots: BTreeMap::from([("out".to_owned(), self.out.clone())]),
                lands: None,
                asking: None,
            };
            self.book.grant(&set.name(), Some(grant));
        }
    }

    fn state(&self) -> State {
        State::replay(&crate::store::read_all(self.paths.store()).unwrap())
    }

    fn file(&self, name: &str, words: &str) {
        self.fresh(name, words);
        let file = std::fs::File::options()
            .write(true)
            .open(self.out.join(name));
        let before = SystemTime::now() - Duration::from_secs(60);
        file.unwrap().set_modified(before).unwrap();
    }

    fn fresh(&self, name: &str, words: &str) {
        let at = self.out.join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, words).unwrap();
    }

    fn files(&self) -> Vec<(String, String)> {
        let all = below(&self.out).into_iter().map(|at| {
            let name = at.strip_prefix(&self.out).unwrap().to_string_lossy();
            let words = std::fs::read_to_string(&at).unwrap();
            (name.replace('\\', "/"), words)
        });
        all.collect()
    }

    fn docs(&self) -> Vec<(DocId, String)> {
        let state = self.state();
        let all = state.docs.iter();
        let read = |kept: &Kept| docs::read(&self.paths.docs(), &kept.file).unwrap();
        all.map(|(id, kept)| (*id, read(kept))).collect()
    }

    fn only(&self) -> (DocId, String) {
        let mut all = self.docs();
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0)
    }

    /// A document the person makes in Tisty, whose id says nothing of any file.
    fn makes(&mut self, words: &str) -> DocId {
        let id = ulid::Ulid::generate();
        let made = docs::create(&self.paths.docs(), self.store.device(), words).unwrap();
        let d = DocAdd {
            file: made.id,
            order: "a0".into(),
            said: Some(Said::of(words)),
            folder: Some(self.folder),
            ..DocAdd::default()
        };
        self.append(Op::DocAdd { id, d });
        id
    }

    fn erases(&mut self, id: DocId) {
        self.append(Op::DocTrash { id, with: None });
        let thrown = self.state().trash[&id].at;
        self.append(Op::DocPurge { id, thrown });
        assert!(self.state().is_erased(id));
    }

    fn unfiles(&mut self, id: DocId) {
        let d = Filed {
            folder: Some(None),
            page_of: None,
            order: None,
        };
        self.append(Op::DocMove { id, d });
    }

    fn says(&mut self, id: DocId, body: &str) {
        let file = self.state().docs[&id].file.clone();
        docs::write(&self.paths.docs(), &file, body).unwrap();
        let d = Said::of(body);
        self.append(Op::DocSaid { id, d });
    }

    /// Takes one out of the union with its file as it is, or lets it back in.
    fn releases(&mut self, id: DocId, out: bool) {
        let what = [Pause {
            mirror: crate::mirror::named(&whose(), "m"),
            doc: Some(id.to_string()),
            place: None,
        }];
        let (state, by) = (self.state(), self.store.device());
        let ops = state.releasing(by, Timestamp::now(), &whose(), (&what, out));
        self.store.append_batch(ops.unwrap()).unwrap();
    }

    /// The person's, to the first that waits.
    fn yes(&mut self) {
        let laid = self.due();
        let seen = foresee(&self.home, &self.book, &[laid.due[0].thing()]).remove(0);
        let answer = crate::mirror::Answer {
            keep: Side::File,
            here: seen.here.unwrap(),
            there: seen.there,
            anew: false,
        };
        self.book.answer(laid.due[0].at(), answer);
    }

    /// How many files are told as not brought again.
    fn let_go(&self) -> usize {
        self.due().let_go.into_values().sum()
    }

    fn due(&self) -> Laid {
        let state = self.state();
        let here = Here {
            state: &state,
            root: &self.paths.docs(),
            cache: None,
            computer: self.store.device(),
            reaches: &|_, kept, _| Some(kept.id) != self.locked,
            owned: &|_, _| Ok(None::<Owned>),
            sees: &|_, folder, _| state.folders.contains_key(&folder),
            lets: &|_, _, _, _| Ok(()),
            may_call: &|_, _| Err(Why::Unagreed),
            calls: &|_, _, _| Err(Why::Unapproved),
            runs: &|_| false,
            places: &|_, _, _| {
                Ok(Place {
                    root: self.out.clone(),
                    plain: false,
                })
            },
            outside: &Disk(self.bears),
            keys: self.keys.clone(),
            earlier: Default::default(),
        };
        all_due(&here, &self.book)
    }

    /// What is done with each, and why each of the others waits.
    fn turn(&mut self) -> Vec<Act> {
        self.turn_with(true)
    }

    fn turn_with(&mut self, writes: bool) -> Vec<Act> {
        self.book.releases(self.state().released());
        let laid = self.due();
        let things: Vec<Thing> = laid.due.iter().map(Due::thing).collect();
        self.book.keep(&self.home).unwrap();
        let seen = foresee(&self.home, &self.book, &things);
        let mut desk = Table {
            paths: &self.paths,
            store: &mut self.store,
            folder: self.folder,
            from: String::new(),
            writes,
        };
        let told = round(&self.home, &mut self.book, &things, &mut desk);
        let (state, by) = (self.state(), self.store.device());
        let ops = state.filing(by, Timestamp::now(), &whose(), (&self.book, &laid));
        self.store.append_batch(ops.unwrap()).unwrap();
        if writes {
            crate::mirror::round::tests::same(&seen, &told);
        }
        let held = laid.held.iter().map(|one| Act::Wait(one.why));
        told.into_iter().map(|one| one.act).chain(held).collect()
    }
}

fn copied(from: &Path, to: &Path) {
    for at in below(from) {
        let into = to.join(at.strip_prefix(from).unwrap());
        let size = |at: &Path| std::fs::metadata(at).map_or(0, |told| told.len());
        // A log only grows, so the longer one is the later one.
        if size(&into) < size(&at) {
            std::fs::create_dir_all(into.parent().unwrap()).unwrap();
            std::fs::copy(at, into).unwrap();
        }
    }
}

fn below(folder: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for one in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            match one.path().is_dir() {
                true => folders.push(one.path()),
                false => all.push(one.path()),
            }
        }
    }
    all.sort();
    all
}

struct Disk(bool);

impl Outside for Disk {
    fn texts(&self, _: &Whose, _: &str, root: &Path, inside: &str) -> Result<Texts, Why> {
        let folder = root.join(inside);
        match folder.is_dir() {
            true => Ok(Texts {
                files: below(&folder),
                more: false,
            }),
            false => Err(Why::NoPlace),
        }
    }

    fn takes(&self, _: &Whose, lands: Lands) -> bool {
        lands.folder.is_some()
    }

    fn keeps(&self, _: &Whose, _: &Kept) -> bool {
        true
    }

    fn bears(&self) -> bool {
        self.0
    }

    fn seal(&self, about: String) -> Option<Seal> {
        Some(Seal::new([7; 32], &about))
    }
}

/// It writes documents as the app does: one that is not there yet is made, by the mirror, in the folder.
struct Table<'a> {
    paths: &'a Paths,
    store: &'a mut Store,
    folder: FolderId,
    from: String,
    /// Whether the word that the document is there gets back before all stops.
    writes: bool,
}

impl Desk for Table<'_> {
    fn stands(&mut self, from: &str, _: &str, _: &Path) -> Result<(), Why> {
        from.clone_into(&mut self.from);
        Ok(())
    }

    fn bring(&mut self, doc: &str, was: &str, words: &str) -> Result<(), Why> {
        if crate::agents::claimed(words) {
            return Err(Why::Barred);
        }
        let id: DocId = doc.parse().unwrap();
        let state = State::replay(&crate::store::read_all(self.paths.store()).unwrap());
        let root = self.paths.docs();
        let op = match state.docs.get(&id) {
            Some(kept) if docs::read(&root, &kept.file).unwrap() != was => {
                return Err(Why::Moving);
            }
            Some(kept) => {
                docs::write(&root, &kept.file, words).unwrap();
                let d = Said::of(words);
                Op::DocSaid { id, d }
            }
            None => {
                let made = docs::create(&root, self.store.device(), words).unwrap();
                let d = DocAdd {
                    file: made.id,
                    order: "a0".into(),
                    said: Some(Said::of(words)),
                    folder: Some(self.folder),
                    ..DocAdd::default()
                };
                Op::DocAdd { id, d }
            }
        };
        let way = Way::Mirror(self.from.clone());
        self.store.words_from(Some(Whence::by(way)));
        self.store.append(op).unwrap();
        self.store.words_from(None);
        self.writes.then_some(()).ok_or(Why::Failed)
    }
}

fn plan() -> String {
    format!("---\nwhere: work/ana\nname: Plan\n---\n{WORDS}")
}

fn said(name: &str, words: &str) -> (String, String) {
    (name.to_owned(), words.to_owned())
}

#[test]
fn what_is_born_leaves_its_file_as_it_was_in_that_round_and_the_next() {
    let mut world = World::new(union);
    world.file("ana/Plan.md", WORDS);
    assert_eq!(world.turn(), [Act::Bring]);
    let (_, words) = world.only();
    assert!(words.ends_with(WORDS), "{words}");
    let fields = front::fields(&words);
    let fields: Vec<_> = fields.iter().map(|one| one.key.as_str()).collect();
    assert_eq!(fields, ["where", "name"], "{words}");
    let row = world.book.rows().next().unwrap();
    assert!(!row.came, "both sides travel from now on");
    for _ in 0..2 {
        assert_eq!(world.turn(), [Act::Rest]);
        assert_eq!(world.files(), [said("ana/Plan.md", WORDS)]);
        assert_eq!(world.docs().len(), 1);
    }
}

#[test]
fn a_name_that_a_header_would_read_otherwise_still_goes_back_to_its_file() {
    let names = [
        "true",
        "007",
        "- a",
        "#one",
        "it's [so]",
        "a, b",
        " x",
        "ca\u{f1}a",
        "null",
        "@a",
    ];
    for at in ["{title}.md", "{name}.md"] {
        for name in names {
            let mut world = World::new(|folder| {
                let mut one = whole(folder);
                one["to"][0] = json!({ "place": "out", "at": at, "form": { "as": "body" } });
                one
            });
            let file = format!("{name}.md");
            world.file(&file, WORDS);
            // A header keeps no space around what it says, so this one would come back to another file.
            let (act, born) = match name.starts_with(' ') {
                true => (Act::Wait(Why::Astray), 0),
                false => (Act::Bring, 1),
            };
            assert_eq!(world.turn(), [act], "{at} {name}");
            world.turn();
            assert_eq!(world.files(), [said(&file, WORDS)], "{at} {name}");
            assert_eq!(world.docs().len(), born, "{name}");
        }
    }
}

#[test]
fn a_whole_file_is_its_document_as_it_is() {
    let mut world = World::new(whole);
    let words = "---\nkind: note\n---\n# One\n\nWords\n";
    world.file("One.md", words);
    assert_eq!(world.turn(), [Act::Bring]);
    assert_eq!(world.only().1, words);
    assert_eq!(world.turn(), [Act::Rest]);
    assert_eq!(world.files(), [said("One.md", words)]);
}

#[test]
fn a_file_of_code_is_born_inside_a_fence_and_stays_code() {
    let mut world = World::new(|folder| {
        let mut one = union(folder);
        one["to"][0]["at"] = "{who}/{name}.rs".into();
        one["to"][0]["form"] = json!({ "as": "code" });
        one
    });
    let code = "fn one() {}\n";
    world.file("ana/lib.rs", code);
    assert_eq!(world.turn(), [Act::Bring]);
    let (_, words) = world.only();
    assert!(words.contains("```rs\nfn one() {}\n```"), "{words}");
    assert_eq!(world.turn(), [Act::Rest]);
    assert_eq!(world.files(), [said("ana/lib.rs", code)]);
}

#[test]
fn what_the_person_took_away_is_not_born_again() {
    type Takes = fn(&mut World, DocId);
    let ways: [(&str, usize, Takes); 3] = [
        ("deleted", 1, |world, id| {
            world.append(Op::DocTrash { id, with: None })
        }),
        ("archived", 0, |world, id| {
            world.append(Op::DocArchive { id })
        }),
        ("filed elsewhere", 0, |world, id| {
            let d = Filed {
                folder: Some(None),
                page_of: None,
                order: None,
            };
            world.append(Op::DocMove { id, d });
        }),
    ];
    for (how, let_go, takes) in ways {
        let mut world = World::new(union);
        world.file("ana/Plan.md", WORDS);
        world.turn();
        let (id, _) = world.only();
        assert_eq!(world.let_go(), 0, "{how}");
        takes(&mut world, id);
        assert_eq!(world.let_go(), let_go, "{how}");
        for _ in 0..2 {
            assert!(!world.turn().contains(&Act::Bring), "{how}");
            assert!(world.docs().iter().all(|(one, _)| *one == id), "{how}");
        }
        world.file("ana/Plan.md", "Other words\n");
        assert!(!world.turn().contains(&Act::Bring), "{how}");
        assert!(world.docs().iter().all(|(one, _)| *one == id), "{how}");
        assert_eq!(world.files(), [said("ana/Plan.md", "Other words\n")]);
    }
}

#[test]
fn a_file_forgotten_by_the_book_is_not_born_again_once_deleted() {
    let mut world = World::new(union);
    world.file("ana/Plan.md", WORDS);
    world.turn();
    let (id, _) = world.only();
    world.append(Op::DocDelete { id });
    world.book = Book::fresh(HERE);
    world.agree();
    assert_eq!((world.turn(), world.let_go()), (vec![], 1));
    assert_eq!(world.docs(), []);
}

#[test]
fn two_computers_that_heard_each_other_have_one_document_of_one_file() {
    let mut one = World::new(union);
    let mut other = one.other();
    one.file("ana/Plan.md", WORDS);
    assert_eq!(one.turn(), [Act::Bring]);
    other.hears(&one);
    assert_eq!(other.turn(), [Act::Note]);
    assert_eq!(other.only(), one.only());
    assert_eq!(one.files(), [said("ana/Plan.md", WORDS)]);
}

#[test]
fn what_was_taken_away_on_one_computer_is_not_born_on_another() {
    for erased in [false, true] {
        let mut one = World::new(union);
        let mut other = one.other();
        one.file("ana/Plan.md", WORDS);
        one.turn();
        let (id, _) = one.only();
        one.append(Op::DocTrash { id, with: None });
        if erased {
            let thrown = one.state().trash[&id].at;
            one.append(Op::DocPurge { id, thrown });
            assert!(one.state().is_erased(id));
        }
        other.hears(&one);
        one.file("ana/Plan.md", "Other words\n");
        assert_eq!(other.turn(), [], "{erased}");
        assert_eq!(other.docs(), [], "{erased}");
    }
}

#[test]
fn a_document_put_away_before_this_computer_came_is_not_born_from_its_file() {
    for deleted in [false, true] {
        let mut one = World::new(union);
        let id = one.makes(&plan());
        assert_eq!(one.turn(), [Act::Write]);
        let mut other = one.other();
        one.append(match deleted {
            true => Op::DocTrash { id, with: None },
            false => Op::DocArchive { id },
        });
        other.hears(&one);
        one.file("ana/Plan.md", WORDS);
        let before = other.docs();
        assert_eq!(other.turn(), [], "{deleted}");
        assert_eq!(other.docs(), before, "{deleted}");
        assert_eq!(other.let_go(), usize::from(deleted));
    }
}

#[test]
fn a_document_of_tisty_deleted_for_good_or_filed_elsewhere_is_not_born_where_a_computer_begins() {
    for later in [false, true] {
        for erased in [false, true] {
            let how = format!("later {later}, erased {erased}");
            let mut one = World::new(union);
            let both = union(one.folder);
            if later {
                let mut old = both.clone();
                old["comes"] = false.into();
                one.sets(old);
            }
            let id = one.makes(&plan());
            assert_eq!(one.turn(), [Act::Write], "{how}");
            match erased {
                true => one.erases(id),
                false => one.unfiles(id),
            }
            let mut other = one.other();
            if later {
                other.sets(both);
            }
            let before = other.docs();
            for words in [WORDS, "Other words\n"] {
                one.file("ana/Plan.md", words);
                assert_eq!(other.let_go(), usize::from(erased), "{how}");
                let waits = match erased {
                    true => vec![],
                    false => vec![Act::Wait(Why::Alike)],
                };
                assert_eq!(other.turn(), waits, "{how}");
                assert_eq!(other.docs(), before, "{how}");
                assert_eq!(one.files(), [said("ana/Plan.md", words)], "{how}");
            }
        }
    }
}

#[test]
fn a_file_whose_document_is_still_to_arrive_waits_for_it() {
    let mut one = World::new(union);
    let mut other = one.other();
    one.makes(&plan());
    one.turn();
    let all = other.state().mirrors().count();
    other.hears_of_files(&one);
    let waits = vec![Act::Wait(Why::Arriving)];
    assert_eq!((other.turn(), other.docs()), (waits, vec![]));
    assert!(other.due().due.is_empty(), "there is nothing to say yes to");
    assert_eq!(other.state().mirrors().count(), all);
}

#[test]
fn a_file_whose_document_the_plugin_may_not_take_is_not_offered_as_another() {
    let mut one = World::new(union);
    let id = one.makes(&plan());
    one.turn();
    let mut other = one.other();
    one.file("ana/Plan.md", WORDS);
    other.locked = Some(id);
    assert_eq!((other.turn(), other.docs().len()), (vec![], 1));
    other.unfiles(id);
    assert_eq!(
        other.turn(),
        [Act::Wait(Why::Alike)],
        "it is not in the union now"
    );
}

fn of_area(area: &str) -> String {
    format!("---\narea: {area}\n---\n# One\n")
}

/// Two unions with one folder outside, one for each area.
fn two_areas() -> World {
    let asks = |area: &'static str| {
        move |folder: FolderId| {
            let mut one = whole(folder);
            one["of"]["fields"] = json!({ "area": area });
            one
        }
    };
    let mut world = World::new(asks("work"));
    let home: Union = serde_json::from_value(asks("home")(world.folder)).unwrap();
    let all = vec![("n".to_owned(), Some(home))];
    let by = world.store.device();
    let ops = world.state().mirroring(by, Timestamp::now(), &whose(), all);
    world.store.append_batch(ops.unwrap()).unwrap();
    world.agree();
    world
}

#[test]
fn a_file_that_is_not_for_one_union_is_born_in_the_one_that_asks_for_it() {
    let mut world = two_areas();
    world.file("One.md", &of_area("home"));
    assert_eq!(world.turn(), [Act::Bring]);
    assert_eq!(world.turn(), [Act::Rest]);
    assert_eq!(world.only().1, of_area("home"));
}

#[test]
fn a_document_still_to_arrive_for_one_union_does_not_stop_a_file_of_another() {
    let mut one = two_areas();
    let mut other = one.other();
    one.makes(&of_area("work"));
    one.turn();
    other.hears_of_files(&one);
    assert_eq!(other.turn(), [Act::Wait(Why::Arriving)]);
    one.file("One.md", &of_area("home"));
    assert_eq!(other.turn(), [Act::Bring]);
    assert_eq!(other.only().1, of_area("home"));
}

#[test]
fn an_app_that_makes_no_such_documents_leaves_the_union_alone() {
    let mut world = World::new(union);
    world.bears = false;
    world.file("ana/Plan.md", WORDS);
    assert_eq!(world.turn(), [Act::Wait(Why::Unread)]);
    assert_eq!(world.docs(), []);
    assert_eq!(world.files(), [said("ana/Plan.md", WORDS)]);
}

#[test]
fn two_computers_that_had_not_heard_each_other_write_nothing() {
    let mut one = World::new(union);
    let mut other = one.other();
    one.file("ana/Plan.md", WORDS);
    assert_eq!(one.turn(), [Act::Bring]);
    assert_eq!(other.turn(), [Act::Bring]);
    one.hears(&other);
    other.hears(&one);
    for world in [&mut one, &mut other] {
        assert_eq!(world.docs().len(), 2);
        for _ in 0..2 {
            let told = world.turn();
            let still = |act: &Act| matches!(act, Act::Wait(Why::Two) | Act::Rest);
            assert!(told.iter().all(still), "{told:?}");
            assert!(told.contains(&Act::Wait(Why::Two)), "{told:?}");
        }
    }
    assert_eq!(one.files(), [said("ana/Plan.md", WORDS)]);
}

#[test]
fn an_empty_folder_or_no_folder_takes_no_document_away() {
    for whole in [false, true] {
        let mut world = World::new(union);
        world.file("ana/Plan.md", WORDS);
        world.turn();
        let before = world.docs();
        match whole {
            true => std::fs::remove_dir_all(&world.out).unwrap(),
            false => std::fs::remove_dir_all(world.out.join("ana")).unwrap(),
        }
        for _ in 0..2 {
            let told = world.turn();
            let waits = |act: &Act| matches!(act, Act::Wait(Why::Gone | Why::NoPlace));
            assert!(told.iter().all(waits) && !told.is_empty(), "{told:?}");
            assert_eq!(world.docs(), before);
            assert_eq!(world.files(), []);
        }
    }
}

#[test]
fn a_cut_after_the_document_was_made_does_not_make_another() {
    let mut world = World::new(union);
    world.file("ana/Plan.md", WORDS);
    world.turn_with(false);
    let before = world.only();
    assert_eq!(world.book.rows().count(), 0);
    assert_eq!(world.turn(), [Act::Note]);
    assert_eq!(world.turn(), [Act::Rest]);
    assert_eq!(world.only(), before);
    assert_eq!(world.files(), [said("ana/Plan.md", WORDS)]);
}

#[test]
fn once_born_each_side_carries_its_change_and_a_clash_waits() {
    let mut world = World::new(union);
    world.file("ana/Plan.md", WORDS);
    world.turn();
    let (id, words) = world.only();
    world.says(id, &words.replace("Words", "From Tisty"));
    assert_eq!(world.turn(), [Act::Write]);
    let there = WORDS.replace("Words", "From Tisty");
    assert_eq!(world.files(), [said("ana/Plan.md", &there)]);
    world.file("ana/Plan.md", &WORDS.replace("Words", "From outside"));
    assert_eq!(world.turn(), [Act::Bring]);
    let (_, now) = world.only();
    assert_eq!(now, words.replace("Words", "From outside"));

    world.says(id, &words.replace("Words", "Mine"));
    let theirs = WORDS.replace("Words", "Theirs");
    world.file("ana/Plan.md", &theirs);
    assert_eq!(world.turn(), [Act::Wait(Why::Both)]);
    assert_eq!(world.only().1, words.replace("Words", "Mine"));
    assert_eq!(world.files(), [said("ana/Plan.md", &theirs)]);
}

#[test]
fn a_file_with_a_password_is_born_covered_and_stays_as_it_is_though_its_document_goes_by_another_name()
 {
    let mut world = World::new(union);
    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let words = format!("# One\n\ntoken = {key}\n");
    world.keys = KeysSaid(Some(std::rc::Rc::new(Brings(Ok(false)))));
    world.file("ana/Plan.md", &words);
    let files = [said("ana/Plan.md", &words)];
    assert_eq!(world.turn(), [Act::Bring]);
    let (id, came) = world.only();
    assert!(came.contains("token = ") && !came.contains(&key), "{came}");
    assert_eq!(world.turn(), [Act::Rest]);
    world.says(id, &plan());
    assert_eq!(world.turn(), [Act::Wait(Why::OnlyBack)]);
    world.says(id, &plan().replace("name: Plan", "name: Other"));
    assert_eq!(world.turn(), [Act::Wait(Why::OnlyBack)]);
    assert_eq!(world.files(), files);
    world.file("ana/Plan.md", "# One\n");
    assert_eq!(world.turn(), [Act::Write], "its password is there no more");
}

#[test]
fn a_folder_that_only_comes_in_asks_of_its_passwords_and_brings_them_as_the_person_said() {
    let mut world = World::new(|_| {
        json!({
            "of": {}, "to": [{ "place": "out", "at": "" }],
            "ways": { "out": false, "back": true }, "comes": true,
        })
    });
    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let words = format!("# One\n\ntoken = {key}\n");
    let hid = |world: &World| world.book.rows().next().unwrap().hid;
    let says = |world: &mut World, said| {
        world.keys = KeysSaid(Some(std::rc::Rc::new(Brings(said))));
        world.turn()
    };
    world.file("One.md", &words);
    for why in [Why::Keys, Why::Secret] {
        assert_eq!(says(&mut world, Err(why)), [Act::Wait(why)]);
        assert_eq!(world.docs(), []);
    }
    assert_eq!(says(&mut world, Ok(false)), [Act::Bring]);
    assert!(!world.only().1.contains(&key));
    assert_eq!((world.turn(), hid(&world)), (vec![Act::Rest], 1));
    assert_eq!(says(&mut world, Ok(true)), [Act::Bring]);
    assert_eq!((world.only().1, hid(&world)), (words, 0));
    assert_eq!(world.turn(), [Act::Rest]);
}

#[test]
fn a_new_file_that_cannot_come_covered_says_why_and_comes_as_it_is_once_the_person_says_so() {
    let marked = veiled(
        concat!("token ghp_", "FAKEsecretTOKEN1234567890abcdefgh\n"),
        Hides::Known,
        &any_seal(),
    );
    let only_in = |_| {
        json!({
            "of": {}, "to": [{ "place": "out", "at": "" }],
            "ways": { "out": false, "back": true }, "comes": true,
        })
    };
    for (mut world, words, why) in [
        (World::new(whole), marked.text, Why::Marked),
        (World::new(whole), IN_A_LINK.to_owned(), Why::Showing),
        (World::new(only_in), IN_A_LINK.to_owned(), Why::Showing),
    ] {
        let says = |world: &mut World, said| {
            world.keys = KeysSaid(Some(std::rc::Rc::new(Whole(said))));
            world.turn()
        };
        let words = format!("# One\n\n{words}");
        world.file("One.md", &words);
        assert_eq!(says(&mut world, None), [Act::Wait(why)]);
        let left_out = Some(Err(Why::Secret));
        assert_eq!(says(&mut world, left_out), [Act::Wait(Why::Secret)]);
        assert_eq!(world.docs(), []);
        assert_eq!(says(&mut world, Some(Ok(()))), [Act::Bring]);
        assert_eq!(world.only().1, words);
        assert_eq!(world.files(), [said("One.md", &words)]);
        assert_eq!(world.turn(), [Act::Rest]);
    }
}

#[test]
fn what_may_not_come_in_waits_with_nothing_written() {
    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let big = "a\n".repeat(BODY_AT_MOST as usize / 2 + 1);
    let cases = [
        ("a key", format!("token = {key}\n"), Why::Secret),
        ("no words", "\n \n".to_owned(), Why::Emptied),
        ("too long", big, Why::TooBig),
    ];
    let asking = |folder| {
        let mut one = union(folder);
        one["asks"] = json!({ "out": false, "back": true });
        one
    };
    for (what, words, why) in cases {
        for mut world in [World::new(union), World::new(asking)] {
            world.file("ana/Plan.md", &words);
            for _ in 0..2 {
                assert_eq!(world.turn(), [Act::Wait(why)], "{what}");
                assert_eq!(world.docs(), [], "{what}");
                assert_eq!(world.files(), [said("ana/Plan.md", &words)], "{what}");
            }
        }
    }
}

#[test]
fn one_of_an_agent_is_not_born_where_the_document_would_be_its_own() {
    let mut world = World::new(whole);
    let words = "---\nagent: x\n---\n# One\n";
    world.file("One.md", words);
    assert_eq!(world.turn(), [Act::Wait(Why::Barred)]);
    assert_eq!(world.docs(), []);
    assert_eq!(world.book.rows().count(), 0);
    assert_eq!(world.files(), [said("One.md", words)]);
}

#[test]
fn a_connection_of_an_agent_is_not_born() {
    let mut world = World::new(|folder| {
        let mut one = union(folder);
        one["to"][0]["at"] = "{who}/{name}.json".into();
        one["to"][0]["form"] = json!({ "as": "code" });
        one
    });
    let words = "{ \"mcpServers\": { \"x\": { \"command\": \"y\" } } }\n";
    world.file("ana/.mcp.json", words);
    assert_eq!(world.turn(), [Act::Wait(Why::Connects)]);
    assert_eq!(world.docs(), []);
    assert_eq!(world.files(), [said("ana/.mcp.json", words)]);
}

#[test]
fn a_document_that_would_go_to_another_file_is_not_made() {
    let mut world = World::new(whole);
    world.file("Other.md", WORDS);
    assert_eq!(world.turn(), [Act::Wait(Why::Astray)]);
    assert_eq!(world.docs(), []);
    assert_eq!(world.files(), [said("Other.md", WORDS)]);
}

#[test]
fn one_somebody_is_writing_waits_until_it_is_still() {
    let mut world = World::new(union);
    world.fresh("ana/Plan.md", WORDS);
    assert_eq!(world.turn(), [Act::Wait(Why::Moving)]);
    assert_eq!(world.docs(), []);
    world.file("ana/Plan.md", WORDS);
    assert_eq!(world.turn(), [Act::Bring]);
}

#[test]
fn a_file_with_another_name_waits_beside_the_one_that_is_gone() {
    let mut world = World::new(union);
    world.file("ana/Plan.md", WORDS);
    world.turn();
    let before = world.docs();
    let (from, to) = ("ana/Plan.md", "ana/Later.md");
    std::fs::rename(world.out.join(from), world.out.join(to)).unwrap();
    for _ in 0..2 {
        assert_eq!(world.turn(), [Act::Wait(Why::Gone); 2]);
        assert_eq!(world.docs(), before);
        assert_eq!(world.files(), [said(to, WORDS)]);
    }
}

#[test]
fn each_new_one_waits_for_the_person_when_asked() {
    let mut world = World::new(|folder| {
        let mut one = union(folder);
        one["asks"] = json!({ "out": false, "back": true });
        one
    });
    world.file("ana/Plan.md", WORDS);
    assert_eq!(world.turn(), [Act::Wait(Why::Asks)]);
    assert_eq!(world.docs(), []);
    world.yes();
    assert_eq!(world.turn(), [Act::Bring]);
    assert!(world.only().1.ends_with(WORDS));
}

#[test]
fn one_with_the_name_of_an_earlier_one_is_another_document_and_only_with_a_yes() {
    let mut one = World::new(union);
    one.file("ana/Plan.md", WORDS);
    assert_eq!(one.turn(), [Act::Bring]);
    let mut earlier = vec![one.only()];
    for again in ["Second\n", "Third\n"] {
        one.unfiles(earlier.last().unwrap().0);
        let at = one.out.join("ana/Plan.md");
        std::fs::remove_file(&at).unwrap();
        one.book.forget(&*at);
        one.file("ana/Plan.md", again);
        assert_eq!(one.turn(), [Act::Wait(Why::Alike)]);
        assert_eq!(one.docs().len(), earlier.len());

        one.yes();
        one.file("ana/Plan.md", &format!("{again}More\n"));
        assert_eq!(
            one.turn(),
            [Act::Wait(Why::Alike)],
            "it was for other words"
        );
        one.file("ana/Plan.md", again);
        one.yes();
        assert_eq!(one.turn(), [Act::Bring]);
        assert_eq!(one.turn(), [Act::Rest]);
        let docs = one.docs();
        assert!(
            earlier.iter().all(|one| docs.contains(one)),
            "left as it was"
        );
        let new = docs.into_iter().find(|one| !earlier.contains(one)).unwrap();
        assert!(new.1.ends_with(again));
        earlier.push(new);
    }

    let mut other = one.other();
    assert_eq!(other.turn(), [Act::Note], "it is that document there too");
    assert_eq!(other.docs().len(), 3);
    other.append(Op::DocTrash {
        id: earlier[2].0,
        with: None,
    });
    assert_eq!(
        (other.turn(), other.let_go()),
        (vec![], 1),
        "deleted, it stays out"
    );
}

#[test]
fn only_a_folder_and_what_a_path_can_say_makes_one_that_goes_both_ways() {
    let folder = ulid::Ulid::from_parts(1, 1);
    let fits = |edit: &dyn Fn(&mut Value)| {
        let mut one = union(folder);
        edit(&mut one);
        serde_json::from_value::<Union>(one).unwrap().fits()
    };
    assert_eq!(fits(&|_| ()), Ok(()));
    assert_eq!(
        serde_json::from_value::<Union>(whole(folder))
            .unwrap()
            .fits(),
        Ok(())
    );
    let no_folder = fits(&|one| one["of"] = json!({ "fields": { "a": "b" } }));
    assert_eq!(no_folder, Err(Unset::Everything));
    for (part, value) in [
        ("kinds", json!(["note"])),
        ("tags", json!(["one"])),
        ("docs", json!([folder])),
        ("parent", json!(folder)),
        ("computers", json!(["this"])),
        ("made_here", json!(true)),
    ] {
        let why = fits(&|one| one["of"][part] = value.clone());
        assert_eq!(why, Err(Unset::Part(part.into())));
    }
    let missing = fits(&|one| one["to"][0]["at"] = "{name}.md".into());
    assert_eq!(missing, Err(Unset::Part("where".into())));
    let several = fits(&|one| one["of"]["fields"]["where"] = json!(["a/{who}", "b/{who}"]));
    assert_eq!(several, Err(Unset::Part("where".into())));
    let id = fits(&|one| one["to"][0]["at"] = "{who}/{id}.md".into());
    assert_eq!(id, Err(Unset::At(Astray::Without("id".into()))));
    let two = fits(&|one| {
        let more = json!({ "place": "two", "at": "{who}/{name}.md" });
        one["to"].as_array_mut().unwrap().push(more);
    });
    assert_eq!(two, Err(Unset::Targets));
    let piece = json!({ "kind": "key", "at": "a" });
    assert_eq!(
        fits(&|one| one["to"][0]["part"] = piece.clone()),
        Err(Unset::Alone)
    );
    let own = fits(&|one| one["own"] = json!(["mine"]));
    assert_eq!(own, Err(Unset::OnlyOut));
}

/// Two computers with a folder of their own each, where both wrote the same document.
fn two_with_one() -> (World, World, DocId) {
    let mut world = World::new(whole);
    let id = world.makes("# Trip\n\nWords\n");
    assert_eq!(world.turn(), [Act::Write]);
    let mut other = world.other();
    other.out = other.paths.data().join("out");
    other.file("Trip.md", "# Trip\n\nWords\n");
    other.agree();
    other.turn();
    other.hears(&world);
    world.hears(&other);
    (world, other, id)
}

#[test]
fn one_taken_out_on_a_computer_stands_still_on_the_other_and_is_not_born_from_its_file() {
    let (mut world, mut other, id) = two_with_one();
    world.releases(id, true);
    other.hears(&world);
    other.says(id, "# Trip\n\nMore\n");
    other.file("Trip.md", "# Trip\n\nMine\n");
    assert_eq!(other.turn(), [Act::Wait(Why::Paused)]);
    assert_eq!(other.only().1, "# Trip\n\nMore\n");
    let mine = [("Trip.md".to_owned(), "# Trip\n\nMine\n".to_owned())];
    assert_eq!(other.files(), mine);

    other.says(id, "# Journey\n\nMore\n");
    assert_eq!(other.turn(), [Act::Wait(Why::Paused)]);
    assert_eq!((other.files(), other.docs().len()), (mine.to_vec(), 1));
    // One that never wrote it knows by what the other said whose file it is.
    let mut third = other.other();
    third.file("Trip.md", "# Trip\n\nMine\n");
    assert_eq!(third.turn(), [Act::Wait(Why::Paused)]);
    assert_eq!((third.files(), third.docs().len()), (mine.to_vec(), 1));
}

#[test]
fn one_let_back_in_clashes_where_both_sides_differ_and_goes_on_where_they_do_not() {
    let (mut world, mut other, id) = two_with_one();
    world.releases(id, true);
    world.turn();
    world.says(id, "# Trip\n\nMore words\n");
    world.file("Trip.md", "# Trip\n\nMore words\n");
    world.releases(id, false);
    assert_eq!(world.turn(), [Act::Note]);

    // The other one hears at once that it was out and is back.
    other.hears(&world);
    assert_eq!(other.turn(), [Act::Wait(Why::Both)]);
    assert_eq!(other.files()[0].1, "# Trip\n\nWords\n");
    other.file("Trip.md", "# Trip\n\nMore words\n");
    assert_eq!(other.turn(), [Act::Note]);
    other.says(id, "# Trip\n\nLast\n");
    assert_eq!(other.turn(), [Act::Write]);
}

#[test]
fn one_let_back_in_goes_on_as_it_was_and_its_old_file_goes_when_it_has_another_name() {
    let (mut world, _, id) = two_with_one();
    world.releases(id, true);
    world.turn();
    world.releases(id, false);
    assert_eq!(world.turn(), [Act::Rest]);
    world.says(id, "# Trip\n\nMore words\n");
    assert_eq!(world.turn(), [Act::Write], "nothing of it is left apart");

    world.releases(id, true);
    world.turn();
    world.says(id, "# Journey\n\nMore words\n");
    world.turn();
    world.releases(id, false);
    world.turn();
    let now = [said("Journey.md", "# Journey\n\nMore words\n")];
    assert_eq!(world.files(), now);
}

#[test]
fn a_file_whose_document_was_taken_out_is_still_its_own_by_another_name() {
    let mut world = World::new(|_| {
        json!({
            "of": {},
            "to": [{ "place": "out", "at": "" }],
            "ways": { "out": false, "back": true },
            "comes": true,
        })
    });
    world.file("a.md", WORDS);
    assert_eq!(world.turn(), [Act::Bring]);
    let id = *world.state().docs.keys().next().unwrap();
    world.releases(id, true);
    world.turn();
    std::fs::rename(world.out.join("a.md"), world.out.join("b.md")).unwrap();
    assert_eq!(world.turn(), [Act::Wait(Why::Paused)]);
    world.releases(id, false);
    world.turn();
    world.turn();
    assert_eq!(world.docs().len(), 1);
    world.file("b.md", "# One\n\nOther words\n");
    assert_eq!(world.turn(), [Act::Bring]);
    assert!(world.only().1.contains("Other words"));
}
