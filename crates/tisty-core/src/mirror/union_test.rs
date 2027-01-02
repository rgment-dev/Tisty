use serde_json::json;

use super::*;
use crate::event::{DocAdd, Filed, FolderAdd, Said, Way, Whence};
use crate::mirror::{
    Act, Asking, Desk, Lands, Pause, Row, Stood, Texts, foresee, foresee_let_go, let_go, round,
};
use crate::model::FolderId;
use crate::selecting::{Computer, ComputerMark, Pattern};
use crate::veiled::Seal;
use crate::{Paths, Store, docs};

#[path = "calls_test.rs"]
mod calls;

const HERE: &str = "dev_here";
const NOTES: &str = "---\nkind: note\nwhere: home/plans\n---\n# One\n";

struct World {
    _tmp: tempfile::TempDir,
    paths: Paths,
    out: PathBuf,
    store: Store,
    book: Book,
    /// The folder whoever set the union does not see.
    unseen: Option<FolderId>,
    owned: BTreeMap<String, Owned>,
    /// The line of each script the person approved on this computer.
    approved: BTreeMap<String, String>,
    earlier: EarlierHere,
}

fn whose() -> Whose {
    Whose {
        plugin: "one.example".into(),
        loose: false,
    }
}

fn read(value: serde_json::Value) -> Union {
    serde_json::from_value(value).unwrap()
}

fn plain() -> Union {
    read(json!({
        "of": { "fields": { "kind": "note", "where": "{who}/{name}" } },
        "to": [{ "place": "out", "at": "{who}/{name}.md" }],
        "ways": { "out": true, "back": true },
    }))
}

impl World {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
        let out = tmp.path().join("out");
        std::fs::create_dir_all(&out).unwrap();
        let store = Store::open(paths.store(), DeviceId(HERE.into())).unwrap();
        Self {
            _tmp: tmp,
            paths,
            out,
            store,
            book: Book::fresh("dev_here"),
            unseen: None,
            owned: BTreeMap::new(),
            approved: BTreeMap::new(),
            earlier: Default::default(),
        }
    }

    fn doc(&mut self, body: &str) -> DocId {
        self.doc_in(body, None)
    }

    fn doc_in(&mut self, body: &str, folder: Option<FolderId>) -> DocId {
        let made = docs::create(&self.paths.docs(), self.store.device(), body).unwrap();
        let id = ulid::Ulid::generate();
        let d = DocAdd {
            step_of: None,
            wrote: None,
            guest: false,
            sown: false,
            made: None,
            by: None,
            said: Some(Said::of(body)),
            file: made.id,
            order: "a0".into(),
            folder,
            page_of: None,
            task_of: None,
            edited: None,
            born_open: false,
        };
        self.append(Op::DocAdd { id, d }, Way::Typed);
        id
    }

    fn owns(&mut self, key: &str, value: serde_json::Value, by: Option<&str>) {
        let by = by.map(|by| DeviceId(by.into()));
        self.owned.insert(key.to_owned(), Owned { value, by });
    }

    fn append(&mut self, op: Op, way: Way) {
        self.store.words_from(Some(Whence::by(way)));
        self.store.append(op).unwrap();
        self.store.words_from(None);
    }

    fn says(&mut self, id: DocId, body: &str, way: Way) {
        let file = self.state().docs[&id].file.clone();
        docs::write(&self.paths.docs(), &file, body).unwrap();
        let d = Said::of(body);
        self.append(Op::DocSaid { id, d }, way);
    }

    fn state(&self) -> State {
        State::replay(&crate::store::read_all(self.paths.store()).unwrap())
    }

    fn set(&mut self, key: &str, union: &Union) -> Result<(), Unset> {
        let all = vec![(key.to_owned(), Some(union.clone()))];
        let ops = self
            .state()
            .mirroring(self.store.device(), Timestamp::now(), &whose(), all)?;
        self.store.append_batch(ops).unwrap();
        Ok(())
    }

    fn agree(&mut self, key: &str, hands: &[Hand]) {
        let state = self.state();
        let set = state.mirrors().find(|one| one.key == key).unwrap();
        let to = set.union.iter().flat_map(|union| &union.to);
        let grant = Grant {
            said: set.print(),
            hands: hands.iter().cloned().collect(),
            roots: to
                .map(|one| (one.place.clone(), self.out.join(&one.place)))
                .collect(),
            lands: None,
            asking: None,
        };
        self.book.grant(&named(&whose(), key), Some(grant));
    }

    fn with(&mut self, union: &Union) {
        self.set("m", union).unwrap();
        self.agree("m", &[]);
    }

    fn due_where(&self, reaches: &dyn Fn(&Whose, &Kept) -> bool) -> Laid {
        self.due_in(&self.state(), reaches)
    }

    fn due_in(&self, state: &State, reaches: &dyn Fn(&Whose, &Kept) -> bool) -> Laid {
        due(
            &Here {
                state,
                root: &self.paths.docs(),
                cache: None,
                computer: &DeviceId(HERE.into()),
                reaches: &|by, kept, _| reaches(by, kept),
                owned: &|by, key| match key {
                    "shut" => Err(Why::Failed),
                    _ if *by != whose() => Ok(None),
                    _ => Ok(self.owned.get(key).cloned()),
                },
                sees: &|_, folder, _| {
                    state.folders.contains_key(&folder) && Some(folder) != self.unseen
                },
                lets: &|_, _, at, _| match at.ends_with("shut.md") {
                    true => Err(Why::Barred),
                    false => Ok(()),
                },
                may_call: &|_, _| Ok(()),
                calls: &|by, _, one| match self.approved.get(&one.script) {
                    Some(line) if *by == whose() => Ok(Given::Text(line.clone())),
                    _ => Err(Why::Unapproved),
                },
                runs: &|at| at.ends_with("run.sh"),
                places: &|_, place, _| match place {
                    "away" => Err(Why::NoPlace),
                    "moved" => Err(Why::Moved),
                    _ => Ok(Place {
                        root: self.out.join(place),
                        plain: place == "plain",
                    }),
                },
                outside: &Closed,
                keys: Default::default(),
                earlier: self.earlier.clone(),
            },
            &self.book,
        )
    }

    fn turn(&mut self) -> Vec<Act> {
        std::fs::create_dir_all(self.out.join("out")).unwrap();
        let laid = self.due();
        let things: Vec<Thing> = laid.due.iter().map(Due::thing).collect();
        let home = self.paths.data().join("mirrors");
        self.book.keep(&home).unwrap();
        let seen = foresee(&home, &self.book, &things);
        let told = round(&home, &mut self.book, &things, &mut Nobody);
        crate::mirror::round::tests::same(&seen, &told);
        told.into_iter().map(|one| one.act).collect()
    }

    /// The person says how much the one it has asks from now on.
    fn chooses(&mut self, asking: Asking) {
        let state = self.state();
        let set = state.mirrors().next().unwrap();
        let mut grant = self
            .book
            .granted(&set.name(), &set.print())
            .unwrap()
            .clone();
        grant.asking = Some(asking);
        self.book.grant(&set.name(), Some(grant));
    }

    fn files(&self) -> Vec<String> {
        let mut all = Vec::new();
        let mut folders = vec![self.out.join("out")];
        while let Some(folder) = folders.pop() {
            for one in std::fs::read_dir(folder).unwrap().flatten() {
                match one.path().is_dir() {
                    true => folders.push(one.path()),
                    false => {
                        let at = one.path();
                        let at = at.strip_prefix(self.out.join("out")).unwrap();
                        all.push(at.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
        all.sort();
        all
    }

    fn due(&self) -> Laid {
        self.due_where(&|_, _| true)
    }

    fn others(&self) -> Vec<bool> {
        self.due().due.iter().map(|one| one.others).collect()
    }

    fn whys(&self) -> Vec<Why> {
        let laid = self.due();
        assert_eq!(laid.due, [], "nothing to look at");
        laid.held.iter().map(|one| one.why).collect()
    }
}

fn at(world: &World) -> Vec<String> {
    let said = |one: &Due| {
        let at = one.at.strip_prefix(&world.out).unwrap();
        at.to_string_lossy().replace('\\', "/")
    };
    world.due().due.iter().map(said).collect()
}

struct Closed;

impl Outside for Closed {
    fn texts(&self, _: &Whose, _: &str, _: &Path, _: &str) -> Result<Texts, Why> {
        Err(Why::Shut)
    }

    fn takes(&self, _: &Whose, _: Lands) -> bool {
        false
    }

    fn keeps(&self, _: &Whose, _: &Kept) -> bool {
        false
    }

    fn seal(&self, _: String) -> Option<Seal> {
        None
    }
}

struct Nobody;

impl Desk for Nobody {
    fn bring(&mut self, _: &str, _: &str, _: &str) -> Result<(), Why> {
        Err(Why::Failed)
    }
}

#[test]
fn a_document_goes_where_its_fields_say_and_to_every_target() {
    let mut world = World::new();
    world.doc(NOTES);
    world.doc("---\nkind: other\nwhere: a/b\n---\n");
    let mut union = plain();
    let more = json!({ "place": "two", "at": "{title}.txt", "form": { "as": "body" } });
    union.to.push(serde_json::from_value(more).unwrap());
    world.with(&union);
    assert_eq!(at(&world), ["out/home/plans.md", "two/One.txt"]);
    assert_eq!(world.others(), [false, false]);
    for place in ["out", "two"] {
        std::fs::create_dir_all(world.out.join(place)).unwrap();
    }
    let home = world.paths.data().join("mirrors");
    let laid = world.due();
    let things: Vec<Thing> = laid.due.iter().map(Due::thing).collect();
    world.book.keep(&home).unwrap();
    let stood = round(&home, &mut world.book, &things, &mut Nobody);
    assert!(stood.iter().all(|one| one.act == Act::Write));
    let said = |at: &str| std::fs::read_to_string(world.out.join(at)).unwrap();
    assert_eq!(said("out/home/plans.md"), NOTES);
    assert_eq!(said("two/One.txt"), "# One\n");
}

#[test]
fn a_changed_field_changes_the_file() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    world.with(&plain());
    world.says(id, &NOTES.replace("home/", "work/"), Way::Typed);
    assert_eq!(at(&world), ["out/work/plans.md"]);
}

#[test]
fn what_would_take_too_much_or_say_nothing_is_never_set() {
    let base = json!({
        "of": { "kinds": ["note"] },
        "to": [{ "place": "out", "at": "{title}.md" }],
        "ways": { "out": true, "back": false },
    });
    assert_eq!(read(base.clone()).fits(), Ok(()));
    let but = |at: &str, value: serde_json::Value| {
        let mut one = base.clone();
        *one.pointer_mut(at).unwrap() = value;
        read(one).fits().unwrap_err()
    };
    assert_eq!(but("/of", json!({})), Unset::Everything);
    let everywhere = json!({ "computers": ["this", "everyone"] });
    assert_eq!(but("/of", everywhere), Unset::Everything);
    let head = json!({ "kinds": ["note"], "head": { "a": "b" } });
    assert_eq!(but("/of", head), Unset::Head);
    let taken = json!({ "fields": { "a": "{title}" } });
    assert_eq!(but("/of", taken), Unset::Part("title".into()));
    assert_eq!(but("/ways/out", json!(false)), Unset::NoWay);
    assert_eq!(but("/to", json!([])), Unset::Targets);
    assert_eq!(but("/to/0/place", json!("")), Unset::Targets);
    let mut born = base.clone();
    born["born"] = json!({ "field": "how" });
    assert_eq!(read(born).fits(), Err(Unset::Born));
    let crlf = json!([{ "place": "o", "at": "{id}", "form": { "head": "---\r\n" } }]);
    assert_eq!(but("/to", crlf), Unset::Endings);
    let headed = |head: &str| json!([{ "place": "o", "at": "{id}.md", "form": { "head": head } }]);
    for head in [
        "---\nmcpServers:\n  x: {}\n---\n",
        "---\nname: x\nmcp-servers: [y]\n---\n",
        "---\nname: x\n----\n'hooks' : x\n---\n",
        "---\nx: { mcpServers: {} }\n---\n",
        "---\n\"m\\x63pServers\": {}\n---\n",
        "\n---\nhooks:\n  Stop: []\n---\n",
        "---\nHooks:\n",
        "---\n? \"ho\\\n  oks\"\n: x\n---\n",
        "---\nx: &a hooks\n*a : { Stop: [] }\n---\n",
        "---\n? !!str hooks # c\n: { Stop: [] }\n---\n",
        "---\n? ! hooks # c\n: x\n---\n",
        "---\n{ \"hooks\" # c\n : x }\n---\n",
        "--- { hooks: x }\n---\n",
        "---\nb: &b { hooks: x }\n<<: *b\n---\n",
        "---\n<<: { hooks: x }\n---\n",
        "---\na: \"x\n---\u{a0}\nb\"\nhooks: x\n---\n",
        "---\nname: x\nabout: hooks\n",
        "---\n{ \"a\": 1, \"a\": { \"h\\u006foks\": [] } }\n---\n",
        "{ \"hooks\": [], \"hooks\": 1 }\n",
        ";;;\n{ \"mcpServers\": {} }\n;;;\n",
        "+++\nhooks.Stop = []\n+++\n",
        "+++\nx = [{ hooks = {} }]\n+++\n",
        "+++\nx = 1\nx = \"hooks\"\n+++\n",
        "+++\n[hooks]\n+++\n",
        "+++\n[x]\n\"m\\u0063pServers\" = {}\n+++\n",
        "+++\nhooks = not said well\n+++\n",
        "---js\n{ a: 1 }\n---\n",
        "--- JavaScript \nmodule.exports = 1\n---\n",
        "---coffee\na: 1\n---\n",
        "Now: !`whoami`\n",
        "```!\nwhoami\n```\n",
    ] {
        assert_eq!(but("/to", headed(head)), Unset::Declares, "{head}");
    }
    for head in [
        "<!-- MCP servers and hooks, kept by Tisty -->\n",
        "---\nname: x\nalwaysApply: true\nglobs: \"*.rs\"\n---\n",
        "# Do not edit!\n",
        "--- Kept by Tisty ---\n",
        "---yaml\nname: x\n---\n",
        "---\ndescription: How we use React hooks and MCP\nglobs: \"*.tsx\"\n---\n",
        "---\nname: x\n---\nWhat follows is about hooks:\n",
        "+++\ndescription = \"How we use React hooks\"\n+++\nMCP:\n",
    ] {
        let mut one = base.clone();
        one["to"] = headed(head);
        assert_eq!(read(one).fits(), Ok(()), "{head}");
    }
    let twice = json!([{ "place": "o", "at": "{id}.md" }, { "place": "o", "at": "{ID}.md" }]);
    assert!(matches!(but("/to", twice), Unset::Twice | Unset::At(_)));
    let nobody = Unset::At(Astray::Without("a:b".into()));
    assert_eq!(but("/to/0/at", json!("{a:b}.md")), nobody);
    let mut parted = base.clone();
    parted["to"][0]["when"] = json!({ "status": "{who}" });
    assert_eq!(read(parted).fits(), Err(Unset::Part("who".into())));
    for bad in ["../{title}.md", "/a/{title}", "a:{title}", "{title", ""] {
        assert!(matches!(but("/to/0/at", json!(bad)), Unset::At(_)), "{bad}");
    }
}

#[test]
fn several_are_set_all_or_none_and_each_name_is_its_own() {
    let mut world = World::new();
    let set = |world: &World, all| {
        let now = Timestamp::now();
        let by = world.store.device();
        world.state().mirroring(by, now, &whose(), all)
    };
    let mut bad = plain();
    bad.to.clear();
    let all = vec![("a".into(), Some(plain())), ("b".into(), Some(bad))];
    assert_eq!(set(&world, all), Err(Unset::Targets));
    let twice = vec![("a".into(), Some(plain())), ("a".into(), None)];
    assert_eq!(set(&world, twice), Err(Unset::Twice));
    for key in ["", "a/b", "a b", &"a".repeat(65)] {
        let all = vec![(key.to_owned(), Some(plain()))];
        assert_eq!(set(&world, all), Err(Unset::Key), "{key:?}");
    }
    let many = (0..=MOST_AT_ONCE).map(|n| (n.to_string(), None)).collect();
    assert_eq!(set(&world, many), Err(Unset::TooMany));
    let mut big = plain();
    big.to[0].form.head = Some("a".repeat(17 * 1024));
    let refused = Err(Unset::Kept(Refused::TooBig));
    assert_eq!(set(&world, vec![("a".into(), Some(big))]), refused);

    world.set("a", &plain()).unwrap();
    let ops = set(&world, vec![("a".into(), None)]).unwrap();
    assert_eq!(world.state().mirrors().count(), 1);
    world.store.append_batch(ops).unwrap();
    assert_eq!(world.state().mirrors().count(), 0);

    let loose = Whose {
        loose: true,
        ..whose()
    };
    assert_ne!(named(&whose(), "a"), named(&loose, "a"));
}

#[test]
fn one_said_by_a_later_tisty_waits_whole() {
    let mut world = World::new();
    world.doc(NOTES);
    let mut later = serde_json::to_value(plain()).unwrap();
    later["to"][0]["form"]["zipped"] = json!(true);
    let everything = json!({ "of": {}, "to": [], "ways": { "out": true, "back": true } });
    for value in [later, everything, json!("words")] {
        let slot = Slot {
            of: None,
            key: "m".into(),
        };
        let ops = world.state().keeping(
            world.store.device(),
            Timestamp::now(),
            &whose(),
            DRAWER,
            vec![(slot, Some(value))],
        );
        world.store.append_batch(ops.unwrap()).unwrap();
        assert_eq!(world.whys(), [Why::Unread]);
    }
}

#[test]
fn nothing_moves_on_a_computer_that_has_not_said_yes_to_these_words() {
    let mut world = World::new();
    world.doc(NOTES);
    let union = plain();
    world.set("m", &union).unwrap();
    assert_eq!(world.whys(), [Why::Unagreed]);
    world.agree("m", &[]);
    assert_eq!(world.due().due.len(), 1);
    let mut changed = union;
    changed.to[0].place = "elsewhere".into();
    world.set("m", &changed).unwrap();
    assert_eq!(world.whys(), [Why::Unagreed], "changed on another computer");
}

#[test]
fn words_of_others_wait_until_the_person_lets_out_that_very_hand() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let union = plain();
    world.with(&union);
    let more = format!("{NOTES}more\n");
    world.says(id, &more, Way::Sheet("two.example".into()));
    assert_eq!(world.others(), [true]);
    world.agree("m", &[Hand::Sheet("three.example".into())]);
    assert_eq!(world.others(), [true]);
    world.agree("m", &[Hand::Sheet("two.example".into())]);
    assert_eq!(world.others(), [false]);
}

#[test]
fn words_from_a_place_go_back_there_and_wait_for_any_other() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let mut union = plain();
    union.to.push(Target {
        place: "two".into(),
        ..union.to[0].clone()
    });
    world.with(&union);
    let sign = signed(&named(&whose(), "m"), "out");
    world.says(id, &format!("{NOTES}more\n"), Way::Mirror(sign));
    assert_eq!(world.others(), [false, true]);
}

#[test]
fn words_the_log_never_told_wait() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    world.with(&plain());
    let file = world.state().docs[&id].file.clone();
    docs::write(&world.paths.docs(), &file, &format!("{NOTES}more\n")).unwrap();
    assert_eq!(world.others(), [true]);
}

#[test]
fn what_a_plugin_made_there_goes_once_it_is_let_out_until_it_moves_it() {
    let mut world = World::new();
    let plugin = Some(crate::agent::through_plugin("two.example"));
    let folder = |name: &str, parent| FolderAdd {
        name: name.into(),
        order: "a0".into(),
        parent,
        icon: None,
        color: None,
        computer: None,
    };
    let [out, under] = [(); 2].map(|()| ulid::Ulid::generate());
    let d = folder("Out", None);
    world.append(Op::FolderAdd { id: out, d }, Way::Typed);
    let mut union = plain();
    union.of.folder = Some(out);
    world.with(&union);
    world.store.speaks_through(plugin.clone());
    let d = folder("Inside", Some(out));
    world.append(Op::FolderAdd { id: under, d }, Way::Typed);
    let id = world.doc_in(NOTES, Some(under));
    world.store.speaks_through(None);
    assert_eq!(world.others(), [true]);
    world.agree("m", &[Hand::Plugin("three.example".into())]);
    assert_eq!(world.others(), [true]);
    world.agree("m", &[Hand::Plugin("two.example".into())]);
    assert_eq!(world.others(), [false]);

    let d = Filed {
        folder: Some(Some(out)),
        page_of: None,
        order: None,
    };
    world.store.speaks_through(plugin);
    world.append(Op::DocMove { id, d }, Way::Typed);
    world.store.speaks_through(None);
    assert_eq!(world.others(), [true]);
}

#[test]
fn a_document_somebody_else_put_there_waits() {
    let mut world = World::new();
    let folder = ulid::Ulid::generate();
    let d = FolderAdd {
        name: "Out".into(),
        order: "a0".into(),
        parent: None,
        icon: None,
        color: None,
        computer: None,
    };
    world.append(Op::FolderAdd { id: folder, d }, Way::Typed);
    let mut union = plain();
    union.of.folder = Some(folder);
    world.with(&union);
    let id = world.doc(NOTES);
    assert_eq!(world.others(), [false; 0]);
    let d = Filed {
        folder: Some(Some(folder)),
        page_of: None,
        order: None,
    };
    let plugin = crate::agent::through_plugin("two.example");
    world.store.speaks_through(Some(plugin));
    world.store.append(Op::DocMove { id, d }).unwrap();
    world.store.speaks_through(None);
    assert_eq!(world.others(), [true]);
    world.agree("m", &[Hand::Plugin("two.example".into())]);
    assert_eq!(
        world.others(),
        [true],
        "let out, it still takes nothing out"
    );
    world.doc_in(NOTES, Some(folder));
    assert_eq!(world.others().iter().filter(|one| !**one).count(), 1);
}

#[test]
fn a_document_that_does_not_open_waits_and_is_never_taken_for_empty() {
    let mut world = World::new();
    let id = world.doc("# One\n");
    let mut union = plain();
    union.of = serde_json::from_value(json!({ "kinds": ["doc"] })).unwrap();
    union.to[0].at = "{title}.md".into();
    world.with(&union);
    assert_eq!(world.due().due.len(), 1);
    let file = docs::resolve(&world.paths.docs(), &world.state().docs[&id].file).unwrap();
    std::fs::remove_file(&file).unwrap();
    let laid = world.due();
    assert_eq!((laid.due.len(), laid.held.len()), (0, 1));
    assert_eq!(laid.held[0].doc, Some(id.into()));
}

#[test]
fn a_place_that_is_not_here_holds_only_itself() {
    let mut world = World::new();
    world.doc(NOTES);
    let mut union = plain();
    for place in ["away", "moved"] {
        union.to.push(Target {
            place: place.into(),
            ..union.to[0].clone()
        });
    }
    world.with(&union);
    let laid = world.due();
    assert_eq!(laid.due.len(), 1);
    let whys: Vec<_> = laid.held.iter().map(|one| one.why).collect();
    assert_eq!(whys, [Why::NoPlace, Why::Moved]);
}

#[test]
fn the_person_is_asked_as_much_as_they_chose_whatever_the_union_asks_for() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let mut union = plain();
    (union.asks.out, union.asks.back) = (true, true);
    world.with(&union);
    assert_eq!(world.turn(), [Act::Wait(Why::Asks)]);
    world.chooses(Asking::First);
    assert_eq!(world.turn(), [Act::Wait(Why::First)]);
    world.chooses(Asking::Free);
    assert_eq!(world.turn(), [Act::Write]);

    let more = NOTES.replace("# One", "# Two");
    world.says(id, &more, Way::Typed);
    world.chooses(Asking::Each);
    assert_eq!(world.turn(), [Act::Wait(Why::Asks)]);
    world.chooses(Asking::First);
    assert_eq!(world.turn(), [Act::Write], "it went out before");
    world.says(
        id,
        &format!("{more}more\n"),
        Way::Sheet("two.example".into()),
    );
    for one in [Asking::Tells, Asking::Free] {
        world.chooses(one);
        assert_eq!(
            world.turn(),
            [Act::Wait(Why::Others)],
            "words of others are apart"
        );
    }
}

#[test]
fn asked_nothing_the_person_still_sees_what_another_program_runs() {
    let mut world = World::new();
    world.doc(NOTES);
    let mut union = plain();
    union.to[0].at = "{who}/run.sh".into();
    world.with(&union);
    world.chooses(Asking::Free);
    let due = world.due().due;
    assert_eq!((due[0].asks.out, due[0].asks.back), (true, false));
}

#[test]
fn a_file_another_program_runs_asks_each_time_though_nobody_asked_for_it() {
    for (at, back, asks) in [
        ("run.sh", false, true),
        ("run.sh", true, true),
        ("one.md", false, false),
    ] {
        let mut world = World::new();
        world.doc("# One\n");
        let mut union = plain();
        union.of = serde_json::from_value(json!({ "kinds": ["doc"] })).unwrap();
        union.to[0].at = at.into();
        union.ways.back = back;
        world.with(&union);
        let due = world.due().due;
        assert_eq!((due[0].asks.out, due[0].asks.back), (asks, false), "{at}");
    }
}

#[test]
fn a_title_becomes_a_name_every_system_takes() {
    let said = [
        ("Plan: a/b?", "Plan- a-b-"),
        ("⚠️ Risks", "⚠️ Risks"),
        ("One\u{202e}two. ", "Onetwo"),
    ];
    for (title, name) in said {
        assert_eq!(as_a_name(title), name);
    }
    let mut world = World::new();
    world.doc("# CON\n");
    let mut union = plain();
    union.of = serde_json::from_value(json!({ "kinds": ["doc"] })).unwrap();
    union.to[0].at = "{title}.md".into();
    world.with(&union);
    assert_eq!(world.whys(), [Why::Astray]);
}

#[test]
fn a_file_that_connects_a_program_to_an_agent_is_held_by_its_name() {
    for (at, why) in [
        ("mcp.json", Some(Why::Connects)),
        (".mcp.json", Some(Why::Connects)),
        (".continue/mcpServers/one.yaml", Some(Why::Connects)),
        (".vscode/mCp.json", Some(Why::Connects)),
        (".mCp.json", Some(Why::Connects)),
        ("streamCpu.json", None),
        ("mcp-builder/scripts/connections.py", None),
        ("scripts/mcp_client.py", None),
        ("mcpServers/one.js", Some(Why::Connects)),
        ("my-mcp-server/settings.json", None),
        ("settings.json", None),
        ("mcp.md", None),
    ] {
        let mut world = World::new();
        world.doc("# One\n");
        let mut union = plain();
        union.of = serde_json::from_value(json!({ "kinds": ["doc"] })).unwrap();
        union.to[0].at = at.into();
        world.with(&union);
        let held: Vec<_> = world.due().held.iter().map(|one| one.why).collect();
        assert_eq!(held, Vec::from_iter(why), "{at}");
    }
}

#[test]
fn what_the_plugin_may_not_read_now_is_not_even_counted() {
    let mut world = World::new();
    world.doc(NOTES);
    world.with(&plain());
    let laid = world.due_where(&|_, _| false);
    assert_eq!((laid.due, laid.held), (Vec::new(), Vec::new()));
}

#[test]
fn a_pause_reaches_the_document_and_the_place_it_names() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    world.with(&plain());
    let pause = |doc: Option<String>, place: &str| Pause {
        mirror: named(&whose(), "m"),
        doc,
        place: Some(place.into()),
    };
    world.book.pause(pause(None, "elsewhere"), true);
    assert!(!world.due().due[0].paused);
    world.book.pause(pause(Some(id.to_string()), "out"), true);
    assert!(world.due().due[0].paused);
}

#[test]
fn two_unions_on_one_file_are_seen_together_and_never_take_turns() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let first = plain();
    let mut second = plain();
    second.to[0].form.head = Some("<!-- two -->\n".into());
    for (key, union) in [("a", &first), ("b", &second)] {
        world.set(key, union).unwrap();
        world.agree(key, &[]);
    }
    std::fs::create_dir_all(world.out.join("out")).unwrap();
    let home = world.paths.data().join("mirrors");
    let laid = world.due();
    let things: Vec<Thing> = laid.due.iter().map(Due::thing).collect();
    let turn = |book: &mut Book| {
        book.keep(&home).unwrap();
        let told = round(&home, book, &things, &mut Nobody);
        told.into_iter().map(|one| one.act).collect::<Vec<_>>()
    };
    let two = Act::Wait(Why::Two);
    assert_eq!(turn(&mut world.book), [two, two]);
    world.book.choose(&things[0].at, &id.to_string(), []);
    assert_eq!(turn(&mut world.book), [Act::Write, two]);
    assert_eq!(turn(&mut world.book), [Act::Rest, two]);
}

#[test]
fn every_computer_makes_the_same_of_the_same_log() {
    let mut world = World::new();
    for n in 0..5 {
        world.doc(&NOTES.replace("plans", &format!("plan-{n}")));
    }
    let union = plain();
    for key in ["b", "a"] {
        world.set(key, &union).unwrap();
        world.agree(key, &[]);
    }
    let here = world.due();
    assert_eq!(here.due.len(), 10);
    assert_eq!(here, world.due());
    let mut kept = Book::fresh("dev_here");
    std::mem::swap(&mut kept, &mut world.book);
    let home = world.paths.data().join("mirrors");
    kept.keep(&home).unwrap();
    world.book = Book::open(&home, "dev_here").unwrap();
    assert_eq!(here, world.due(), "the yes is kept");
}

#[test]
fn one_taken_away_and_set_again_is_asked_again() {
    let mut world = World::new();
    world.doc(NOTES);
    let union = plain();
    world.with(&union);
    world.set("m", &union).unwrap();
    assert_eq!(
        world.due().due.len(),
        1,
        "set again as it was, nothing changed"
    );
    let gone = vec![("m".to_owned(), None)];
    let by = world.store.device().clone();
    let ops = world
        .state()
        .mirroring(&by, Timestamp::now(), &whose(), gone);
    world.store.append_batch(ops.unwrap()).unwrap();
    world.set("m", &union).unwrap();
    assert_eq!(world.whys(), [Why::Unagreed]);
}

#[test]
fn a_document_out_of_sight_keeps_its_file() {
    let mut world = World::new();
    let mut union = plain();
    union.of = serde_json::from_value(json!({ "kinds": ["doc"] })).unwrap();
    union.to[0].at = "{title}.md".into();
    world.with(&union);
    let first = world.doc("# Plan\n\none\n");
    std::fs::create_dir_all(world.out.join("out")).unwrap();
    let home = world.paths.data().join("mirrors");
    let laid = world.due();
    let things: Vec<Thing> = laid.due.iter().map(Due::thing).collect();
    world.book.keep(&home).unwrap();
    round(&home, &mut world.book, &things, &mut Nobody);
    let second = world.doc("# Plan\n\ntwo\n");
    assert_eq!(world.due().due.len(), 2);

    let file = docs::resolve(&world.paths.docs(), &world.state().docs[&first].file).unwrap();
    let kept = file.with_extension("kept");
    std::fs::rename(&file, &kept).unwrap();
    let whys = world.whys();
    assert!(whys.contains(&Why::Two) && whys.len() == 2, "{whys:?}");
    let both = [first.to_string(), second.to_string()];
    let both = || both.iter().map(String::as_str);
    world
        .book
        .choose(&things[0].at, &second.to_string(), both());
    assert_eq!(world.due().due.len(), 1, "unless the person chose this one");
    world.book.choose(&things[0].at, &first.to_string(), both());
    assert_eq!(world.due().due.len(), 0);
    std::fs::rename(&kept, &file).unwrap();
    world.says(first, "# Other\n\none\n", Way::Typed);
    assert_eq!(
        world.due().due.len(),
        2,
        "it went to another file, so this one is free"
    );
}

#[test]
fn a_long_title_is_cut_whole_letters_at_a_time() {
    let name = as_a_name(&"ñ".repeat(300));
    assert_eq!(name, "ñ".repeat(LONGEST_TITLE / 2));
    assert_eq!(
        as_a_name(&format!("{} b", "a".repeat(159))),
        "a".repeat(159)
    );
}

#[test]
fn the_file_left_behind_goes_with_a_copy_kept() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    world.with(&plain());
    assert_eq!(world.turn(), [Act::Write]);
    world.says(id, &NOTES.replace("home/", "work/"), Way::Typed);
    assert_eq!(world.turn(), [Act::Write, Act::Leave]);
    assert_eq!(world.files(), ["work/plans.md"]);
    assert_eq!(world.book.rows().count(), 1);
    let home = world.paths.data().join("mirrors");
    let old = world.out.join("out").join("home").join("plans.md");
    assert_eq!(crate::linked::kept(&home, &old).len(), 1);
    assert_eq!(world.turn(), [Act::Rest]);
}

#[test]
fn one_somebody_wrote_in_since_stays_and_is_told() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    world.with(&plain());
    world.turn();
    std::fs::write(world.out.join("out/home/plans.md"), "theirs\n").unwrap();
    world.says(id, &NOTES.replace("home/", "work/"), Way::Typed);
    assert_eq!(world.turn(), [Act::Write, Act::Wait(Why::Behind)]);
    assert_eq!(world.turn(), [Act::Rest, Act::Wait(Why::Behind)]);
    assert_eq!(world.files(), ["home/plans.md", "work/plans.md"]);
}

#[test]
fn the_old_file_stays_while_the_new_one_waits() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let mut union = plain();
    world.with(&union);
    world.turn();
    let moved = NOTES.replace("home/", "work/");
    world.says(id, &moved, Way::Sheet("two.example".into()));
    assert_eq!(world.turn(), [Act::Wait(Why::Others)]);
    assert_eq!(world.files(), ["home/plans.md"]);
    union.ways.out = false;
    world.with(&union);
    assert_eq!(world.turn(), [Act::Wait(Why::OnlyBack)]);
    assert_eq!(world.files(), ["home/plans.md"]);
}

#[test]
fn two_documents_that_swap_names_swap_files_and_lose_none() {
    let mut world = World::new();
    let one = world.doc(NOTES);
    let other = NOTES.replace("plans", "ideas");
    let two = world.doc(&other);
    world.with(&plain());
    world.turn();
    world.says(one, &format!("{other}was plans\n"), Way::Typed);
    world.says(two, &format!("{NOTES}was ideas\n"), Way::Typed);
    world.turn();
    assert_eq!(world.files(), ["home/ideas.md", "home/plans.md"]);
    let said = |name: &str| std::fs::read_to_string(world.out.join("out/home").join(name)).unwrap();
    assert!(said("ideas.md").ends_with("was plans\n"));
    assert!(said("plans.md").ends_with("was ideas\n"));
}

#[test]
fn what_leaves_the_union_keeps_its_file_and_is_told() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let stays = world.doc(&NOTES.replace("plans", "ideas"));
    world.with(&plain());
    world.turn();
    assert_eq!(world.due().left(&world.book).len(), 0);
    let file = docs::resolve(&world.paths.docs(), &world.state().docs[&stays].file).unwrap();
    std::fs::remove_file(file).unwrap();
    assert_eq!(
        world.due().left(&world.book).len(),
        0,
        "out of sight is not gone"
    );
    world.says(id, "# No fields\n", Way::Typed);
    world.turn();
    let laid = world.due();
    let left = laid.left(&world.book);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].doc, id.to_string());
    assert_eq!(world.files().len(), 2);
}

#[test]
fn a_file_another_union_keeps_is_not_taken_with_this_one() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let mut fixed = plain();
    fixed.of = serde_json::from_value(json!({ "fields": { "kind": "note" } })).unwrap();
    fixed.to[0].at = "{id}.md".into();
    for (key, union) in [("a", &fixed), ("b", &plain())] {
        world.set(key, union).unwrap();
        world.agree(key, &[]);
    }
    world.turn();
    world.book.grant(&named(&whose(), "a"), None);
    world.says(id, &NOTES.replace("home/", "work/"), Way::Typed);
    assert_eq!(world.turn(), [Act::Write, Act::Leave]);
    assert_eq!(world.files(), [format!("{id}.md"), "work/plans.md".into()]);
}

#[test]
fn nothing_is_taken_away_while_another_file_of_the_document_has_no_name() {
    let mut world = World::new();
    let id = world.doc("# Plan\n");
    let mut union = plain();
    union.of = serde_json::from_value(json!({ "kinds": ["doc"] })).unwrap();
    union.to = ["{title}.txt", "all/{id}.md"]
        .map(|at| Target {
            at: at.into(),
            ..union.to[0].clone()
        })
        .into();
    world.with(&union);
    world.turn();
    world.says(id, "# CON\n", Way::Typed);
    assert_eq!(world.turn(), [Act::Write]);
    assert_eq!(
        world.files(),
        ["Plan.txt".to_owned(), format!("all/{id}.md")]
    );
    world.says(id, "# New\n", Way::Typed);
    assert_eq!(world.turn(), [Act::Write, Act::Write, Act::Leave]);
    assert_eq!(
        world.files(),
        ["New.txt".to_owned(), format!("all/{id}.md")]
    );
}

#[test]
fn files_of_the_folder_a_place_led_to_before_are_told() {
    let mut world = World::new();
    world.doc(NOTES);
    world.with(&plain());
    world.turn();
    let was = world.out.clone();
    world.out = was.with_file_name("elsewhere");
    assert_eq!(world.turn(), [], "the yes was for where it led");
    world.agree("m", &[]);
    assert_eq!(world.turn(), [Act::Write]);
    let laid = world.due();
    let left = laid.left(&world.book);
    assert_eq!(left.len(), 1);
    assert!(left[0].at.starts_with(&was) && left[0].at.exists());
}

#[test]
fn what_the_union_says_of_its_files_reaches_each_of_them() {
    let mut world = World::new();
    world.doc(&NOTES.replace("kind: note", "kind: note\nhow: [win]"));
    let mut union = plain();
    union.asks = Ways {
        out: false,
        back: true,
    };
    union.born = Some(serde_json::from_value(json!({ "field": "how", "crlf": "win" })).unwrap());
    union.to[0].at = "{name}.sh".into();
    union.to[0].form = serde_json::from_value(json!({ "as": "by-extension" })).unwrap();
    union.to.push(Target {
        place: "plain".into(),
        at: "{name}.md".into(),
        ..union.to[0].clone()
    });
    world.with(&union);
    let laid = world.due();
    let [script, note] = laid.due.as_slice() else {
        panic!("{laid:?}");
    };
    use crate::mirror::{Endings, Part};
    assert_eq!((script.form.part, note.form.part), (Part::Code, Part::Body));
    assert_eq!(script.born.endings, Endings::Crlf);
    assert_eq!((script.plain, note.plain), (false, true));
    assert_eq!(script.asks, union.asks);
}

// Another computer of the person's, which writes in the same log.
fn elsewhere() -> DeviceId {
    DeviceId("dev_other".into())
}

fn away_by(world: &World, id: DocId, body: &str, by: DeviceId, via: Option<String>) {
    let file = world.state().docs[&id].file.clone();
    docs::write(&world.paths.docs(), &file, body).unwrap();
    let mut other = Store::open(world.paths.store(), by)
        .unwrap()
        .speaking_through(via);
    other.words_from(Some(Whence::by(Way::Typed)));
    let d = Said::of(body);
    other.append(Op::DocSaid { id, d }).unwrap();
}

fn away(world: &World, id: DocId, body: &str) {
    away_by(world, id, body, elsewhere(), None);
}

fn asks_elsewhere() -> Union {
    Union {
        elsewhere: true,
        ..plain()
    }
}

#[test]
fn what_was_let_out_here_once_goes_on_when_another_computer_changes_it() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    world.with(&asks_elsewhere());
    assert_eq!(world.turn(), [Act::Write]);
    for more in ["two\n", "three\n"] {
        away(&world, id, &format!("{NOTES}{more}"));
        assert_eq!(world.turn(), [Act::Write], "{more}");
    }
}

#[test]
fn a_yes_here_to_what_another_computer_wrote_is_given_once() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let first = format!("{NOTES}two\n");
    away(&world, id, &first);
    world.with(&asks_elsewhere());
    let waits = Act::Wait(Why::Elsewhere);
    assert_eq!(world.turn(), [waits]);
    let at = world.due().due[0].at.clone();
    let yes = crate::mirror::Answer {
        keep: crate::mirror::Side::Doc,
        here: printed(first.as_bytes()),
        there: None,
        anew: false,
    };
    world.book.answer(&at, yes);
    assert_eq!(world.turn(), [Act::Write]);
    away(&world, id, &format!("{NOTES}three\n"));
    assert_eq!(world.turn(), [Act::Write]);
}

#[test]
fn a_file_that_said_the_same_already_is_no_yes_to_another_computer() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let first = format!("{NOTES}two\n");
    away(&world, id, &first);
    world.with(&asks_elsewhere());
    let at = world.due().due[0].at.clone();
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, &first).unwrap();
    assert_eq!(world.turn(), [Act::Note]);
    assert_eq!(world.turn(), [Act::Rest]);
    away(&world, id, &format!("{NOTES}three\n"));
    assert_eq!(world.turn(), [Act::Wait(Why::Elsewhere)]);
    assert_eq!(std::fs::read_to_string(&at).unwrap(), first);
}

#[test]
fn a_file_whose_lines_only_end_another_way_is_no_yes_to_another_computer() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let first = format!("{NOTES}two\n");
    away(&world, id, &first);
    let mut union = asks_elsewhere();
    union.to[0].place = "plain".into();
    world.with(&union);
    let at = world.due().due[0].at.clone();
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, first.replace('\n', "\r\n")).unwrap();
    assert_eq!(world.turn(), [Act::Write]);
    assert_eq!(std::fs::read_to_string(&at).unwrap(), first);
    away(&world, id, &format!("{NOTES}three\n"));
    assert_eq!(world.turn(), [Act::Wait(Why::Elsewhere)]);
}

#[test]
fn what_a_program_changed_on_another_computer_waits_here_though_it_was_let_out() {
    let agent = DeviceId("dev_agent".into());
    let plugin = crate::agent::through_plugin("one.example");
    for (by, via) in [(agent.clone(), None), (elsewhere(), Some(plugin))] {
        let mut world = World::new();
        let id = world.doc(NOTES);
        world.with(&asks_elsewhere());
        assert_eq!(world.turn(), [Act::Write]);
        let mut joins = Store::open(world.paths.store(), agent.clone()).unwrap();
        let d = agent.clone();
        let k = Some(crate::event::DeviceKind::Agent);
        joins.append(Op::DeviceJoin { d, k, p: None }).unwrap();
        away_by(&world, id, &format!("{NOTES}two\n"), by, via);
        assert_eq!(world.turn(), [Act::Wait(Why::Others)]);
    }
}

#[test]
fn what_is_for_one_computer_waits_each_time_another_changes_it() {
    let mut world = World::new();
    let folder = ulid::Ulid::generate();
    let d = FolderAdd {
        name: "Here".into(),
        order: "a0".into(),
        parent: None,
        icon: None,
        color: None,
        computer: Some(DeviceId(HERE.into())),
    };
    world.append(Op::FolderAdd { id: folder, d }, Way::Typed);
    let body = format!("---\nkind: note\nwhere: home/here\nlives: on-{HERE}\n---\n# One\n");
    let id = world.doc_in(&body, Some(folder));
    let mut union = asks_elsewhere();
    union.of.computers = [Computer::This].into();
    let says = Pattern::read("on-{computer}").unwrap();
    union.of.marked = Some(ComputerMark::new("Lives".into(), says).unwrap());
    world.with(&union);
    assert_eq!(world.turn(), [Act::Write]);
    for more in ["two\n", "three\n"] {
        away(&world, id, &format!("{body}{more}"));
        assert_eq!(world.turn(), [Act::Wait(Why::Elsewhere)], "{more}");
    }
}

#[test]
fn what_was_paused_or_let_go_here_stays_so_when_another_computer_changes_it() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    world.with(&asks_elsewhere());
    assert_eq!(world.turn(), [Act::Write]);
    let at = world.due().due[0].at.clone();
    let what = Pause {
        mirror: named(&whose(), "m"),
        doc: Some(id.to_string()),
        place: None,
    };
    world.book.pause(what, true);
    away(&world, id, &format!("{NOTES}two\n"));
    assert_eq!(world.turn(), [Act::Wait(Why::Paused)]);
    assert_eq!(std::fs::read_to_string(&at).unwrap(), NOTES);
    std::fs::remove_file(&at).unwrap();
    away(&world, id, &format!("{NOTES}three\n"));
    assert_eq!(world.turn(), [Act::Wait(Why::Paused)]);
    assert!(!at.exists());
}

#[test]
fn words_approved_on_another_computer_wait_here_where_the_union_says_so() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let mut union = plain();
    union.elsewhere = true;
    world.with(&union);
    let elsewhere = |world: &World| world.due().due[0].elsewhere;
    assert!(!elsewhere(&world));
    let body = format!("{NOTES}more\n");
    let file = world.state().docs[&id].file.clone();
    docs::write(&world.paths.docs(), &file, &body).unwrap();
    let mut other = Store::open(world.paths.store(), DeviceId("dev_other".into())).unwrap();
    other.words_from(Some(Whence::by(Way::Typed)));
    let d = Said::of(&body);
    other.append(Op::DocSaid { id, d }).unwrap();
    assert!(elsewhere(&world));
    assert_eq!(world.others(), [false], "it is the person's all the same");
    world.says(id, NOTES, Way::Typed);
    assert!(!elsewhere(&world));
    union.elsewhere = false;
    world.with(&union);
    assert!(!elsewhere(&world));
}

// Each writes in a store of its own until they meet; then both read the lines of both.
fn meet(one: &World, other: &World) -> State {
    let mut all = crate::store::read_all(one.paths.store()).unwrap();
    all.extend(crate::store::read_all(other.paths.store()).unwrap());
    all.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
    State::replay(&all)
}

fn agreed(world: &World, state: &State) -> bool {
    let set = state.mirrors().next().unwrap();
    world.book.granted(&set.name(), &set.print()).is_some()
}

#[test]
fn two_computers_that_set_the_same_before_they_meet_both_go_on() {
    let (mut one, mut other) = (World::new(), World::new());
    other.store = Store::open(other.paths.store(), DeviceId("dev_other".into())).unwrap();
    let union = plain();
    for world in [&mut one, &mut other] {
        world.with(&union);
        assert!(agreed(world, &world.state()));
    }
    let both = meet(&one, &other);
    assert_eq!(both.mirrors().count(), 1);
    assert!(agreed(&one, &both) && agreed(&other, &both));

    let gone = vec![("m".to_owned(), None)];
    let by = other.store.device().clone();
    let ops = both
        .mirroring(&by, Timestamp::now(), &whose(), gone)
        .unwrap();
    other.store.append_batch(ops).unwrap();
    assert_eq!(meet(&one, &other).mirrors().count(), 0);
    let set = vec![("m".to_owned(), Some(union.clone()))];
    let ops = meet(&one, &other).mirroring(&by, Timestamp::now(), &whose(), set);
    other.store.append_batch(ops.unwrap()).unwrap();
    let both = meet(&one, &other);
    assert_eq!(both.mirrors().count(), 1);
    assert!(
        !agreed(&one, &both),
        "taken away on one, it is asked again on both"
    );
    assert!(!agreed(&other, &both));
}

#[test]
fn two_computers_that_set_it_differently_ask_where_it_is_not_what_was_agreed() {
    let (mut one, mut other) = (World::new(), World::new());
    other.store = Store::open(other.paths.store(), DeviceId("dev_other".into())).unwrap();
    one.with(&plain());
    let mut second = plain();
    second.to[0].place = "elsewhere".into();
    other.with(&second);
    let both = meet(&one, &other);
    assert!(!agreed(&one, &both));
    assert!(agreed(&other, &both), "the last one set stands");
}

// As an earlier Tisty leaves it: the person's yes, and nothing on where the words came from.
fn approved_earlier(world: &mut World, id: DocId, knows: bool) {
    let body = docs::read(&world.paths.docs(), &world.state().docs[&id].file).unwrap();
    let mut d = Said::of(&body).agreed();
    d.knows_computers = knows;
    world.store.append(Op::DocSaid { id, d }).unwrap();
}

fn read_back_as_earlier(world: &World) -> State {
    let mut all = crate::store::read_all(world.paths.store()).unwrap();
    for one in &mut all {
        if matches!(&one.op, Op::DocSaid { d, .. } if d.agreed) {
            one.whence = None;
        }
    }
    State::replay(&all)
}

#[test]
fn an_earlier_yes_unaware_of_computers_waits_only_for_words_that_would_say_so() {
    for (tells, knows) in [(true, false), (true, true), (false, false)] {
        let mut world = World::new();
        let folder = ulid::Ulid::generate();
        let d = FolderAdd {
            name: "Here".into(),
            order: "a0".into(),
            parent: None,
            icon: None,
            color: None,
            computer: Some(DeviceId(HERE.into())),
        };
        world.append(Op::FolderAdd { id: folder, d }, Way::Typed);
        let marked = |name: &str| {
            let agent = match tells {
                true => "agent: claude/rule/rules/one.md\n",
                false => "",
            };
            format!("---\nkind: note\nwhere: home/{name}\nlives: on-{HERE}\n{agent}---\n# One\n")
        };
        let here = world.doc_in(&marked("here"), Some(folder));
        let common = world.doc(&marked("common"));
        let bare = world.doc_in(NOTES, Some(folder));
        for id in [here, common, bare] {
            approved_earlier(&mut world, id, knows && id != bare);
        }
        let mut union = plain();
        union.of.computers = [Computer::This, Computer::Everyone].into();
        let says = Pattern::read("on-{computer}").unwrap();
        union.of.marked = Some(ComputerMark::new("Lives".into(), says).unwrap());
        world.with(&union);

        let state = read_back_as_earlier(&world);
        assert!(state.docs[&here].hands.contains(&Hand::Earlier));
        let laid = world.due_in(&state, &|_, _| true);
        let others = |id| {
            let one = laid.due.iter().find(|one| one.id == id);
            one.map(|one| one.others)
        };
        assert_eq!(others(here), Some(tells && !knows));
        assert_eq!(others(bare), Some(false));
        assert_eq!(others(common), None, "its folder is for every computer");
    }
}

#[test]
fn a_file_is_named_by_any_field_of_its_document_and_waits_where_it_has_none() {
    let mut world = World::new();
    let one = |status: &str| format!("---\nkind: note\n{status}---\n# One\n");
    let said = world.doc(&one("Status: draft/new\n"));
    let without = world.doc(&one(""));
    let twice = world.doc(&one("status: [a, b]\n"));
    world.with(&read(json!({
        "of": { "kinds": [], "fields": { "kind": "note" } },
        "to": [{ "place": "out", "at": "{status...}/{id}.md" }],
        "ways": { "out": true, "back": false },
    })));
    let laid = world.due();
    assert_eq!(laid.due.len(), 1);
    let file = format!("out/draft/new/{said}.md");
    assert!(laid.due[0].at.ends_with(file), "{:?}", laid.due[0].at);
    let mut held: Vec<_> = laid
        .held
        .iter()
        .map(|one| (one.doc.clone().unwrap(), one.why))
        .collect();
    held.sort_by_key(|one| one.0.clone());
    let mut waits = [without, twice].map(|id| (Of::Doc(id), Why::Astray));
    waits.sort_by_key(|one| one.0.clone());
    assert_eq!(held, waits);
}

#[test]
fn a_document_goes_to_the_targets_its_fields_say_and_moves_when_they_change() {
    let mut world = World::new();
    let body = |status: &str| format!("---\nkind: note\nstatus: {status}\n---\n# One\n");
    let id = world.doc(&body("draft"));
    world.with(&read(json!({
        "of": { "docs": [id] },
        "to": [
            { "place": "out", "at": "drafts/{title}.md", "when": { "status": "draft" } },
            { "place": "out", "at": "done/{title}.md", "when": { "status": ["done", "kept"] } },
        ],
        "ways": { "out": true, "back": true },
    })));
    world.doc(&body("draft"));
    world.turn();
    assert_eq!(
        world.files(),
        ["drafts/One.md"],
        "the other document was not named"
    );
    world.says(id, &body("kept"), Way::Typed);
    assert_eq!(world.turn(), [Act::Write, Act::Leave]);
    assert_eq!(world.files(), ["done/One.md"]);
    world.says(id, &body("other"), Way::Typed);
    assert!(world.turn().is_empty());
    assert_eq!(
        world.files(),
        ["done/One.md"],
        "one that goes nowhere stays until the person says"
    );
}

#[test]
fn a_document_waits_its_first_time_once_for_every_place_and_then_goes_on() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let mut union = plain();
    union.first = true;
    let to = union.to[0].clone();
    union.to.push(Target {
        place: "other".into(),
        ..to
    });
    std::fs::create_dir_all(world.out.join("other")).unwrap();
    world.with(&union);
    let first = Act::Wait(Why::First);
    assert_eq!(world.turn(), [first, first]);
    let at = world.due().due[0].at.clone();
    let yes = |body: &str| crate::mirror::Answer {
        keep: crate::mirror::Side::Doc,
        here: printed(body.as_bytes()),
        there: None,
        anew: false,
    };
    world.book.answer(&at, yes(NOTES));
    assert_eq!(world.turn(), [Act::Write, first], "looked at before it");
    assert_eq!(world.turn(), [Act::Rest, Act::Write]);
    let more = NOTES.replace("# One", "# Two");
    world.says(id, &more, Way::Typed);
    assert_eq!(world.turn(), [Act::Write, Act::Write]);
    let moved = more.replace("plans", "ideas");
    world.says(id, &moved, Way::Typed);
    let leaves = [Act::Write, Act::Write, Act::Leave, Act::Leave];
    assert_eq!(world.turn(), leaves);

    let next = world.doc(NOTES);
    let new_one = |world: &mut World| -> Vec<Act> {
        let acts = world.turn().into_iter();
        acts.filter(|act| *act != Act::Rest).collect()
    };
    assert_eq!(new_one(&mut world), [first, first]);
    let mirror = world.due().due[0].mirror.clone();
    world
        .book
        .let_out(&format!("{mirror}er"), &next.to_string());
    assert_eq!(new_one(&mut world), [first, first], "it is another union");
    world.book.let_out(&mirror, &next.to_string());
    assert_eq!(new_one(&mut world), [Act::Write, Act::Write]);
    let far = plain();
    assert!(!far.first && !serde_json::to_string(&far).unwrap().contains("first"));
}

#[test]
fn a_file_another_union_kept_waits_and_one_approved_goes_on_after_a_backup() {
    let mut world = World::new();
    world.doc(NOTES);
    world.with(&plain());
    assert_eq!(world.turn(), [Act::Write]);
    let gone = vec![("m".to_owned(), None)];
    let by = world.store.device().clone();
    let ops = world
        .state()
        .mirroring(&by, Timestamp::now(), &whose(), gone);
    world.store.append_batch(ops.unwrap()).unwrap();
    let mut union = plain();
    union.first = true;
    world.set("n", &union).unwrap();
    world.agree("n", &[]);
    assert_eq!(world.turn(), [Act::Wait(Why::First)]);
    assert_eq!(world.turn(), [Act::Wait(Why::First)], "resting is no yes");
    let at = world.due().due[0].at.clone();
    let print = printed(NOTES.as_bytes());
    let yes = crate::mirror::Answer {
        keep: crate::mirror::Side::Doc,
        here: print.clone(),
        there: Some(print),
        anew: false,
    };
    world.book.answer(&at, yes);
    assert_eq!(world.turn(), [Act::Rest]);
    world.book.forget_bases();
    assert_eq!(world.turn(), [Act::Note], "they said yes to it once");
}

#[test]
fn a_document_that_says_what_this_tisty_does_not_know_waits_with_its_file_as_it_was() {
    let mut world = World::new();
    let body = |status: &str| format!("---\nstatus: {status}\n---\n# One\n");
    let id = world.doc(&body("[done, bom]"));
    world.with(&read(json!({
        "of": { "fields": { "status": "done" }, "beside": { "status": ["bom"] } },
        "to": [{ "place": "out", "at": "{title}.md" }],
        "ways": { "out": true, "back": true },
    })));
    world.turn();
    assert_eq!(world.files(), ["One.md"]);
    world.says(
        id,
        &format!("{}More\n", body("[done, bom, sealed]")),
        Way::Typed,
    );
    assert!(world.turn().is_empty());
    let laid = world.due();
    let held: Vec<_> = laid
        .held
        .iter()
        .map(|one| (one.doc.clone(), one.why))
        .collect();
    assert_eq!(held, [(Some(Of::Doc(id)), Why::Unread)]);
    assert!(laid.left(&world.book).is_empty());
    let file = std::fs::read_to_string(world.out.join("out/One.md")).unwrap();
    assert!(!file.contains("More"));
}

#[test]
fn a_file_left_behind_stays_when_the_mirror_is_taken_back_first() {
    struct Shut(usize);
    impl Desk for Shut {
        fn bring(&mut self, _: &str, _: &str, _: &str) -> Result<(), Why> {
            Err(Why::Failed)
        }

        fn stands(&mut self, _: &str, _: &str, _: &Path) -> Result<(), Why> {
            self.0 += 1;
            match self.0 {
                1 => Ok(()),
                _ => Err(Why::Unagreed),
            }
        }
    }
    let mut world = World::new();
    let id = world.doc(NOTES);
    world.with(&plain());
    assert_eq!(world.turn(), [Act::Write]);
    world.says(id, &NOTES.replace("plans", "ideas"), Way::Typed);
    let laid = world.due();
    let things: Vec<Thing> = laid.due.iter().map(Due::thing).collect();
    let home = world.paths.data().join("mirrors");
    let told = round(&home, &mut world.book, &things, &mut Shut(0));
    let told: Vec<Act> = told.into_iter().map(|one| one.act).collect();
    assert_eq!(told, [Act::Write, Act::Wait(Why::Unagreed)]);
    assert_eq!(world.files().len(), 2);
    assert_eq!(world.turn(), [Act::Rest, Act::Leave]);
}

#[test]
fn bringing_a_file_is_no_yes_to_letting_its_document_out() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let at = world.out.join("out/home");
    std::fs::create_dir_all(&at).unwrap();
    std::fs::write(at.join("plans.md"), NOTES).unwrap();
    let mut union = plain();
    union.first = true;
    union.ways.out = false;
    world.with(&union);
    assert_eq!(world.turn(), [Act::Note]);

    union.ways.out = true;
    world.with(&union);
    world.says(id, &NOTES.replace("# One", "# Two"), Way::Typed);
    assert_eq!(world.turn(), [Act::Wait(Why::First)]);
    assert!(!world.book.been(&named(&whose(), "m"), &id.to_string()));
}

#[test]
fn a_union_that_waits_never_stops_another_that_already_takes_the_same_document() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    world.set("b", &plain()).unwrap();
    world.agree("b", &[]);
    assert_eq!(world.turn(), [Act::Write]);
    let mut waits = plain();
    waits.first = true;
    world.set("a", &waits).unwrap();
    world.agree("a", &[]);
    world.says(id, &NOTES.replace("# One", "# Two"), Way::Typed);
    let acts = world.turn();
    assert!(acts.contains(&Act::Write), "{acts:?}");
}

#[test]
fn what_the_person_puts_away_moves_no_file_until_they_take_it_out() {
    let mut world = World::new();
    let folder = ulid::Ulid::generate();
    let d = FolderAdd {
        name: "Old".into(),
        order: "a0".into(),
        parent: None,
        icon: None,
        color: None,
        computer: None,
    };
    world.append(Op::FolderAdd { id: folder, d }, Way::Typed);
    let one = world.doc(NOTES);
    let other = world.doc_in(&NOTES.replace("plans", "ideas"), Some(folder));
    world.with(&plain());
    assert_eq!(world.turn(), [Act::Write, Act::Write]);
    let never = world.doc(&NOTES.replace("plans", "never"));
    let ats: Vec<PathBuf> = world.due().due.iter().map(|due| due.at.clone()).collect();

    for id in [one, never] {
        world.append(Op::DocArchive { id }, Way::Typed);
    }
    world.append(Op::FolderArchive { id: folder }, Way::Typed);
    let more = NOTES.replace("# One", "# Two");
    world.says(one, &more, Way::Typed);
    assert!(world.turn().is_empty());
    assert_eq!(world.files().len(), 2);
    assert!(ats.iter().filter(|at| at.exists()).count() == 2);
    let laid = world.due();
    let mut held: Vec<_> = laid
        .held
        .iter()
        .map(|one| (one.doc.clone(), one.why))
        .collect();
    held.sort_by_key(|one| one.0.clone());
    let mut away = [one, other].map(|id| (Some(Of::Doc(id)), Why::Archived));
    away.sort_by_key(|one| one.0.clone());
    assert_eq!(held, away, "one that has no file is not told");
    assert!(laid.left(&world.book).is_empty());

    world.append(Op::DocUnarchive { id: one }, Way::Typed);
    assert_eq!(world.turn(), [Act::Write]);
}

#[test]
fn a_file_changed_while_its_document_was_away_is_not_written_over_once_it_is_back() {
    let theirs = NOTES.replace("# One", "# Theirs");
    for (back, moved, act) in [
        (false, false, Act::Wait(Why::OnlyOut)),
        (false, true, Act::Wait(Why::Both)),
        (true, true, Act::Wait(Why::Both)),
    ] {
        let mut world = World::new();
        let id = world.doc(NOTES);
        let mut union = plain();
        union.ways.back = back;
        world.with(&union);
        assert_eq!(world.turn(), [Act::Write]);
        let at = world.due().due[0].at.clone();
        world.append(Op::DocArchive { id }, Way::Typed);
        std::fs::write(&at, &theirs).unwrap();
        if moved {
            world.says(id, &NOTES.replace("# One", "# Mine"), Way::Typed);
        }
        assert!(world.turn().is_empty());
        world.append(Op::DocUnarchive { id }, Way::Typed);
        assert_eq!(world.turn(), [act], "back: {back}, moved: {moved}");
        assert_eq!(std::fs::read_to_string(&at).unwrap(), theirs);
    }
}

#[test]
fn a_file_whose_document_is_held_is_let_go_by_nobody() {
    let mut world = World::new();
    let body = |status: &str, title: &str| format!("---\nstatus: {status}\n---\n# {title}\n");
    let id = world.doc(&body("done", "One"));
    world.with(&read(json!({
        "of": { "fields": { "status": "done" }, "beside": { "status": ["bom"] } },
        "to": [{ "place": "out", "at": "one.md" }],
        "ways": { "out": true, "back": true },
    })));
    assert_eq!(world.turn(), [Act::Write]);
    let file = world.out.join("out/one.md");
    let was = std::fs::read_to_string(&file).unwrap();
    world.says(id, &body("[done, sealed]", "One"), Way::Typed);
    let whys = |world: &mut World| -> Vec<Why> {
        let laid = world.due();
        assert!(laid.left(&world.book).is_empty());
        laid.held.iter().map(|one| one.why).collect()
    };
    assert_eq!(whys(&mut world), [Why::Unread]);

    world.append(Op::DocArchive { id }, Way::Typed);
    assert_eq!(whys(&mut world), [Why::Unread]);
    world.append(Op::DocUnarchive { id }, Way::Typed);

    world.doc(&body("done", "Two"));
    assert_eq!(whys(&mut world), [Why::Unread, Why::Two]);
    assert!(world.turn().is_empty());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), was);
}

#[test]
fn a_place_added_to_a_mirror_waits_whatever_was_let_out_before() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let mut union = plain();
    union.first = true;
    world.with(&union);
    let mirror = named(&whose(), "m");
    world.book.let_out(&mirror, &id.to_string());
    assert_eq!(world.turn(), [Act::Write]);
    for change in ["place", "at"] {
        let mut more = union.clone();
        let mut to = more.to[0].clone();
        match change {
            "place" => to.place = "other".into(),
            _ => to.at = "copies/{name}.md".into(),
        }
        more.to.push(to);
        world.set("m", &more).unwrap();
        assert_eq!(world.whys(), [Why::Unagreed], "{change}");
        assert!(world.turn().is_empty());
    }
    assert_eq!(world.files().len(), 1);
}

#[test]
fn a_file_of_a_mirror_that_is_gone_is_still_of_its_document() {
    let mut world = World::new();
    let id = world.doc(NOTES);
    let other = world.doc(&NOTES.replace("# One", "# Other"));
    let of = |docs: &[DocId], first: bool| {
        read(json!({
            "of": { "docs": docs }, "first": first,
            "to": [{ "place": "out", "at": "one.md" }],
            "ways": { "out": true, "back": true },
        }))
    };
    world.with(&of(&[id], false));
    assert_eq!(world.turn(), [Act::Write]);
    let by = world.store.device().clone();
    let gone = vec![("m".to_owned(), None)];
    let ops = world
        .state()
        .mirroring(&by, Timestamp::now(), &whose(), gone);
    world.store.append_batch(ops.unwrap()).unwrap();

    world.set("n", &of(&[id, other], true)).unwrap();
    world.agree("n", &[]);
    world
        .book
        .let_out(&named(&whose(), "n"), &other.to_string());
    assert_eq!(world.turn(), [Act::Wait(Why::Two); 2]);
    let said = std::fs::read_to_string(world.out.join("out/one.md")).unwrap();
    assert_eq!(said, NOTES);
}

#[test]
fn one_thing_let_go_takes_its_files_away_and_is_not_written_again() {
    let mut world = World::new();
    let (one, other) = (
        world.doc(NOTES),
        world.doc(&NOTES.replace("plans", "ideas")),
    );
    world.with(&plain());
    assert_eq!(world.turn(), [Act::Write, Act::Write]);
    let home = world.paths.data().join("mirrors");
    let root = world.due().due[0].root.clone();
    let from = world.due().due[0].from.clone();
    let mirror = world.due().due[0].mirror.clone();
    let roots = [(from, root.clone())].into();
    let what = |doc: DocId, place: &str| Pause {
        mirror: mirror.clone(),
        doc: Some(doc.to_string()),
        place: Some(place.into()),
    };
    let file = |world: &World, id: DocId| {
        let laid = world.due();
        laid.due.iter().find(|due| due.id == id).unwrap().at.clone()
    };
    let (first, second) = (file(&world, one), file(&world, other));

    let none = let_go(
        &home,
        HERE,
        &[(what(one, "another"), true)],
        &roots,
        &|_| Ok(()),
    )
    .unwrap();
    assert!(none.is_empty() && first.exists(), "it is not of that place");

    let away = root.with_file_name("away");
    std::fs::rename(&root, &away).unwrap();
    std::fs::create_dir(&root).unwrap();
    let told = let_go(
        &home,
        HERE,
        &[(what(one, "out"), true)],
        &roots,
        &|_| Ok(()),
    )
    .unwrap();
    assert_eq!(told[0].act, Act::Wait(Why::NoPlace), "the disk is not here");
    std::fs::remove_dir(&root).unwrap();
    std::fs::rename(&away, &root).unwrap();

    let told = let_go(
        &home,
        HERE,
        &[(what(one, "out"), true)],
        &roots,
        &|_| Ok(()),
    )
    .unwrap();
    assert_eq!((told.len(), told[0].act), (1, Act::Leave));
    assert!(!first.exists() && second.exists());
    world.book = Book::open(&home, HERE).unwrap();
    let mut acts = world.turn();
    acts.sort_by_key(|act| *act != Act::Rest);
    assert_eq!(acts, [Act::Rest, Act::Wait(Why::Paused)]);
    assert!(!first.exists());

    std::fs::write(&second, "somebody's own\n").unwrap();
    let told = let_go(&home, HERE, &[(what(other, "out"), true)], &roots, &|_| {
        Ok(())
    })
    .unwrap();
    assert_eq!(told[0].act, Act::Wait(Why::Behind));
    assert!(second.exists(), "changed by hand, it stays");
}

#[test]
fn a_file_its_document_left_behind_can_be_taken_away_and_comes_back_with_it() {
    let mut world = World::new();
    let body = |status: &str| format!("---\nkind: note\nstatus: {status}\n---\n# One\n");
    let id = world.doc(&body("draft"));
    world.with(&read(json!({
        "of": { "docs": [id] },
        "to": [{ "place": "out", "at": "{title}.md", "when": { "status": "draft" } }],
        "ways": { "out": true, "back": true },
    })));
    assert_eq!(world.turn(), [Act::Write]);
    let home = world.paths.data().join("mirrors");
    let due = world.due().due.remove(0);
    let roots = [(due.from.clone(), due.root.clone())].into();
    world.says(id, &body("other"), Way::Typed);
    assert!(world.turn().is_empty() && due.at.exists());

    let what = Pause {
        mirror: due.mirror.clone(),
        doc: Some(id.to_string()),
        place: Some("out".into()),
    };
    let away = due.root.with_file_name("away");
    std::fs::rename(&due.root, &away).unwrap();
    std::fs::create_dir(&due.root).unwrap();
    let told = let_go(&home, HERE, &[(what.clone(), false)], &roots, &|_| Ok(())).unwrap();
    assert_eq!(told[0].act, Act::Wait(Why::Gone), "its disk may be away");
    std::fs::remove_dir(&due.root).unwrap();
    std::fs::rename(&away, &due.root).unwrap();

    let told = let_go(&home, HERE, &[(what.clone(), false)], &roots, &|_| Ok(())).unwrap();
    assert_eq!(told[0].act, Act::Leave);
    assert!(!due.at.exists());
    world.book = Book::open(&home, HERE).unwrap();
    world.says(id, &body("draft"), Way::Typed);
    assert_eq!(world.turn(), [Act::Write]);
}

#[test]
fn nothing_is_let_go_nor_another_round_begins_while_one_goes_on() {
    struct Meanwhile<'a> {
        home: &'a Path,
        what: &'a Pause,
        roots: &'a BTreeMap<String, PathBuf>,
        things: &'a [Thing<'a>],
    }
    impl Desk for Meanwhile<'_> {
        fn bring(&mut self, _: &str, _: &str, _: &str) -> Result<(), Why> {
            Err(Why::Failed)
        }

        fn stands(&mut self, _: &str, _: &str, _: &Path) -> Result<(), Why> {
            let told = let_go(
                self.home,
                HERE,
                &[(self.what.clone(), true)],
                self.roots,
                &|_| Ok(()),
            );
            assert_eq!(told, Err(crate::mirror::Unread::Busy.into()));
            let mut book = Book::open(self.home, HERE).unwrap();
            let told = round(self.home, &mut book, self.things, &mut Nobody);
            assert_eq!(told[0].act, Act::Wait(Why::Moving));
            Ok(())
        }
    }
    let mut world = World::new();
    world.doc(NOTES);
    world.with(&plain());
    let home = world.paths.data().join("mirrors");
    world.book.keep(&home).unwrap();
    let laid = world.due();
    let due = &laid.due[0];
    let things: Vec<Thing> = laid.due.iter().map(Due::thing).collect();
    let what = Pause {
        mirror: due.mirror.clone(),
        doc: Some(due.doc.clone()),
        place: None,
    };
    let roots = [(due.from.clone(), due.root.clone())].into();
    std::fs::create_dir_all(&due.root).unwrap();
    let mut desk = Meanwhile {
        home: &home,
        what: &what,
        roots: &roots,
        things: &things,
    };
    let told = round(&home, &mut world.book, &things, &mut desk);
    assert_eq!(told[0].act, Act::Write);
    let told = let_go(&home, HERE, &[(what.clone(), true)], &roots, &|_| Ok(())).unwrap();
    assert_eq!(told[0].act, Act::Leave);
}

#[test]
fn a_file_that_may_not_be_kept_where_it_ends_up_waits_alone() {
    let mut world = World::new();
    let plans = world.doc(NOTES);
    let shut = world.doc(&NOTES.replace("plans", "shut"));
    world.with(&plain());
    let laid = world.due();
    let due: Vec<&Of> = laid.due.iter().map(|one| &one.id).collect();
    assert_eq!(due, [&Of::Doc(plans)]);
    let held: Vec<_> = laid.held.iter().map(|one| (&one.doc, one.why)).collect();
    assert_eq!(held, [(&Some(Of::Doc(shut)), Why::Barred)]);
    assert_eq!(world.turn(), [Act::Write]);
}

#[test]
fn what_signs_a_file_says_again_who_set_it_its_union_and_its_place() {
    for loose in [false, true] {
        let by = Whose {
            plugin: "one.example".into(),
            loose,
        };
        let from = signed(&named(&by, "notes"), "codex@Ubuntu");
        assert_eq!(unsigned(&from), Some((by, "notes", "codex@Ubuntu")));
    }
    assert_eq!(unsigned("one.example/notes"), None);
}

fn pieces_to(to: serde_json::Value) -> Union {
    read(json!({
        "of": { "kinds": ["note"] },
        "to": to,
        "ways": { "out": true, "back": false },
    }))
}

fn one_piece(at: &str, kind: &str, way: &str) -> serde_json::Value {
    json!({ "place": "out", "at": at, "part": { "kind": kind, "at": way } })
}

#[test]
fn a_file_takes_several_pieces_and_never_the_same_twice_nor_whole_beside_them() {
    let theme = one_piece("s.json", "key", "theme");
    let whole = json!({ "place": "out", "at": "S.json" });
    let apart = json!([theme, one_piece("s.json", "key", "size")]);
    assert_eq!(pieces_to(apart).fits(), Ok(()));
    for twice in [
        json!([theme, theme]),
        json!([theme, one_piece("S.json", "key", "theme")]),
        json!([theme, whole]),
        json!([whole, theme]),
    ] {
        assert_eq!(
            pieces_to(twice.clone()).fits(),
            Err(Unset::Twice),
            "{twice}"
        );
    }
}

#[test]
fn a_piece_written_two_ways_is_the_same_piece() {
    let to = json!([
        one_piece("s.json", "key", "a.b"),
        one_piece("s.json", "key", "\"a\".b"),
    ]);
    assert_eq!(pieces_to(to).fits(), Err(Unset::Twice));
}

#[test]
fn a_piece_only_goes_out_with_nothing_above_it_to_a_file_that_takes_it() {
    let theme = one_piece("s.json", "key", "theme");
    let mut both = pieces_to(json!([theme]));
    both.ways.back = true;
    assert_eq!(both.fits(), Err(Unset::Alone));
    let mut headed = theme.clone();
    headed["form"] = json!({ "head": "---\n" });
    assert_eq!(pieces_to(json!([headed])).fits(), Err(Unset::Alone));
    for (at, kind, way, why) in [
        ("s.md", "key", "theme", Unfit::Format),
        ("s.md", "item", "list", Unfit::Format),
        ("s.json", "line", "export A", Unfit::Format),
        ("s.json", "key", "mcpServers.mine", Unfit::Connects),
        ("mcp.json", "item", "list", Unfit::Connects),
        ("s.json", "key", "a..b", Unfit::At),
    ] {
        let to = json!([one_piece(at, kind, way)]);
        assert_eq!(pieces_to(to).fits(), Err(Unset::Piece(why)), "{at} {way}");
    }
}

#[test]
fn a_union_with_no_piece_is_said_as_it_was_before_there_were_any() {
    let whole = serde_json::to_value(plain()).unwrap();
    assert!(!whole.to_string().contains("\"part\":"), "{whole}");
    let parted = pieces_to(json!([one_piece("s.json", "key", "theme")]));
    let said = serde_json::to_value(&parted).unwrap();
    assert_eq!(
        said["to"][0]["part"],
        json!({ "kind": "key", "at": "theme" })
    );
    assert_eq!(read(said), parted);
}

#[test]
fn a_place_is_where_it_led_its_own_plugin_and_not_another_with_that_name() {
    let of = |plugin: &str| Whose {
        plugin: plugin.into(),
        loose: false,
    };
    let led = |plugin: &str, at: &str| {
        let mirror = named(&of(plugin), "notes");
        (signed(&mirror, "claude"), PathBuf::from(at))
    };
    let laid = Laid {
        looked: [led("a.example", "other"), led("one.example", "mine")].into(),
        ..Laid::default()
    };
    assert_eq!(
        laid.led(&of("one.example"), "claude"),
        Some(Path::new("mine"))
    );
    assert_eq!(laid.led(&of("one.example"), "codex"), None);
    assert_eq!(laid.led(&of("b.example"), "claude"), None);
}

#[test]
fn what_a_plugin_makes_whole_takes_no_other_say_in_the_file() {
    let shaped = |said: serde_json::Value| Union {
        shaped: Some(serde_json::from_value(said).unwrap()),
        ..plain()
    };
    let lines = shaped(serde_json::json!("lines"));
    assert_eq!(lines.fits(), Ok(()));
    assert_eq!(read(serde_json::to_value(&lines).unwrap()), lines);
    let said = serde_json::to_string(&plain()).unwrap();
    assert!(
        !said.contains("shaped"),
        "the yes to the others still stands"
    );
    let mut headed = lines.clone();
    headed.to[0].form.head = Some("---\nx: y\n---\n".into());
    let mut part = lines.clone();
    part.to[0].form.taken = Taken::Always(Part::Body);
    for one in [headed, part] {
        assert_eq!(one.fits(), Err(Unset::Shaped));
    }

    let mut world = World::new();
    world.doc(NOTES);
    world.with(&lines);
    let laid = world.due();
    let shaped = laid.due[0].thing().shaped.unwrap();
    assert!(*shaped.cut == Cut::Lines && shaped.formed.is_none());
}

#[test]
fn nothing_is_taken_from_a_folder_that_is_not_seen_though_the_document_is() {
    let mut world = World::new();
    let folder = ulid::Ulid::generate();
    let d = FolderAdd {
        name: "Work".into(),
        order: "a0".into(),
        parent: None,
        icon: None,
        color: None,
        computer: None,
    };
    world.append(Op::FolderAdd { id: folder, d }, Way::Typed);
    world.doc_in(NOTES, Some(folder));
    let mut union = plain();
    union.of.folder = Some(folder);
    world.with(&union);
    assert_eq!(world.turn(), [Act::Write]);
    world.unseen = Some(folder);
    let laid = world.due();
    assert!(laid.due.is_empty() && laid.held.is_empty(), "{laid:?}");
    assert_eq!(world.turn(), [], "and what is there already stays");
    assert_eq!(world.files().len(), 1);
}

#[test]
fn a_place_that_leads_elsewhere_waits_for_another_yes_and_the_rest_goes_on() {
    let mut world = World::new();
    world.doc(NOTES);
    let mut union = plain();
    union.to.push(Target {
        place: "two".into(),
        ..union.to[0].clone()
    });
    world.with(&union);
    assert_eq!(world.due().due.len(), 2);

    let name = named(&whose(), "m");
    let state = world.state();
    let print = state.mirrors().next().unwrap().print();
    let mut grant = world.book.granted(&name, &print).unwrap().clone();
    grant.roots.insert("two".into(), world.out.join("before"));
    world.book.grant(&name, Some(grant));
    let laid = world.due();
    assert_eq!(laid.due.len(), 1);
    let held = &laid.held[0];
    assert_eq!(
        (held.place.as_deref(), held.why),
        (Some("two"), Why::Unagreed)
    );
    assert_eq!(laid.left(&world.book).len(), 0);
}

#[test]
fn what_letting_go_would_take_is_told_ahead_and_a_file_it_may_not_take_stays() {
    let mut world = World::new();
    let ids = ["plans", "ideas", "lists"].map(|one| world.doc(&NOTES.replace("plans", one)));
    world.with(&plain());
    assert_eq!(world.turn(), [Act::Write; 3]);
    let home = world.paths.data().join("mirrors");
    let laid = world.due();
    let due = &laid.due[0];
    let what = Pause {
        mirror: due.mirror.clone(),
        doc: None,
        place: None,
    };
    let roots = [(due.from.clone(), due.root.clone())].into();
    let at = |id: DocId| laid.due.iter().find(|due| due.id == id).unwrap().at.clone();
    let [goes, changed, shut] = ids.map(at);
    std::fs::write(&changed, "somebody's own\n").unwrap();
    let lets = |row: &Row| match row.at == shut {
        true => Err(Why::Unagreed),
        false if row.from == due.from => Ok(()),
        false => Err(Why::Unread),
    };

    let book = Book::open(&home, HERE).unwrap();
    let ahead = foresee_let_go(&home, &book, std::slice::from_ref(&what), &roots, &lets);
    assert!(goes.exists(), "nothing is taken yet");
    assert_eq!(Book::open(&home, HERE).unwrap(), book);
    let of = |all: &[Stood], at: &Path| all.iter().find(|one| one.at == at).unwrap().act;
    assert_eq!(of(&ahead, &goes), Act::Leave);
    assert_eq!(of(&ahead, &changed), Act::Wait(Why::Behind));
    assert_eq!(of(&ahead, &shut), Act::Wait(Why::Unagreed));

    let told = let_go(&home, HERE, &[(what.clone(), true)], &roots, &lets).unwrap();
    assert_eq!(told, ahead);
    assert_eq!(
        [goes, changed, shut].map(|at| at.exists()),
        [false, true, true]
    );
}

fn of_keys(keys: &[&str]) -> Union {
    read(json!({
        "of": {}, "own": keys,
        "to": [{ "place": "out", "at": "{title}.txt" }],
        "ways": { "out": true, "back": false },
    }))
}

#[test]
fn what_a_plugin_keeps_goes_out_only_with_a_yes_to_those_words() {
    let mut world = World::new();
    world.doc(NOTES);
    world.owns("entry one", json!("say hello\n"), None);
    world.owns("two", json!({ "b": [1], "a": true }), None);
    world.with(&of_keys(&["entry one", "two", "nothing"]));
    let others = Act::Wait(Why::Others);
    assert_eq!(world.turn(), [others, others], "and no document at all");

    let due = world.due().due.remove(0);
    assert_eq!(due.id, Of::own(&whose(), "entry one"));
    let yes = crate::mirror::Answer {
        keep: crate::mirror::Side::Doc,
        here: printed(b"say hello\n"),
        there: None,
        anew: false,
    };
    world.book.answer(&due.at, yes);
    assert_eq!(world.turn(), [Act::Write, others]);
    assert_eq!(world.files(), ["entry one.txt"]);
    world.owns("entry one", json!("say more\n"), None);
    assert_eq!(world.turn(), [others, others], "other words, another yes");

    world.agree("m", &[Hand::Plugin(whose().plugin)]);
    assert_eq!(world.turn(), [Act::Write, Act::Write]);
    let two = std::fs::read_to_string(world.out.join("out/two.txt")).unwrap();
    assert_eq!(two, "{\n  \"a\": true,\n  \"b\": [\n    1\n  ]\n}\n");
}

#[test]
fn a_file_of_what_a_plugin_keeps_stays_when_that_is_gone_or_cannot_be_read() {
    let mut world = World::new();
    world.owns("two", json!("words\n"), None);
    world.with(&of_keys(&["two", "shut"]));
    world.agree("m", &[Hand::Plugin(whose().plugin)]);
    assert_eq!(world.turn(), [Act::Write]);
    let held = &world.due().held[0];
    assert_eq!(held.doc, Some(Of::own(&whose(), "shut")));

    world.owned.clear();
    assert!(world.turn().is_empty());
    assert_eq!(world.files(), ["two.txt"]);
    let laid = world.due();
    let left = laid.left(&world.book);
    assert_eq!(left[0].doc, "own:one.example/two");
}

#[test]
fn a_file_kept_for_what_a_plugin_keeps_is_not_taken_by_a_document_meanwhile() {
    let mut world = World::new();
    let id = world.doc("# two\n");
    world.owns("two", json!("words\n"), None);
    world.with(&of_keys(&["two"]));
    world.agree("m", &[Hand::Plugin(whose().plugin)]);
    assert_eq!(world.turn(), [Act::Write]);
    let of_it = read(json!({
        "of": { "docs": [id] }, "to": [{ "place": "out", "at": "{title}.txt" }],
        "ways": { "out": true, "back": false },
    }));
    world.set("n", &of_it).unwrap();
    world.agree("n", &[]);
    world.book.grant(&named(&whose(), "m"), None);
    assert_eq!(world.whys(), [Why::Unagreed, Why::Two]);
    world.owned.clear();
    assert_eq!(world.turn(), [Act::Write], "nothing is kept there any more");
}

#[test]
fn what_a_plugin_keeps_on_another_computer_waits_where_it_was_asked_to() {
    let mut world = World::new();
    world.owns("two", json!("words\n"), Some("dev_other"));
    let mut union = of_keys(&["two"]);
    union.elsewhere = true;
    world.with(&union);
    world.agree("m", &[Hand::Plugin(whose().plugin)]);
    assert_eq!(world.turn(), [Act::Wait(Why::Elsewhere)]);
    world.owns("two", json!("words\n"), Some(HERE));
    assert_eq!(world.turn(), [Act::Write]);
}

#[test]
fn what_a_plugin_keeps_takes_nothing_back_and_opens_no_other_document() {
    let mut back = of_keys(&["two"]);
    back.ways.back = true;
    assert_eq!(back.fits(), Err(Unset::OnlyOut));
    assert_eq!(of_keys(&["a\nb"]).fits(), Err(Unset::Key));
    assert_eq!(of_keys(&[]).fits(), Err(Unset::Everything));
    let mut shaped = of_keys(&["two"]);
    shaped.shaped = Some(crate::shaping::Cut::Nowhere);
    assert_eq!(shaped.fits(), Err(Unset::Shaped));
    let mut wide = of_keys(&["two"]);
    wide.of.made_here = true;
    assert_eq!(wide.fits(), Err(Unset::Everything));
    assert!(!serde_json::to_string(&plain()).unwrap().contains("own"));
}

#[test]
fn a_value_a_plugin_keeps_goes_to_one_piece_of_a_file_and_leaves_it_as_it_was() {
    let mut world = World::new();
    world.owns("two", json!({ "on": true }), None);
    let mut union = of_keys(&["two"]);
    union.to = pieces_to(json!([one_piece("s.json", "key", "theme")])).to;
    world.with(&union);
    world.agree("m", &[Hand::Plugin(whose().plugin)]);
    std::fs::create_dir_all(world.out.join("out")).unwrap();
    let file = world.out.join("out/s.json");
    let was = "{\n  // mine\n  \"size\": 2\n}\n";
    std::fs::write(&file, was).unwrap();
    assert_eq!(world.turn(), [Act::Write]);
    let now = std::fs::read_to_string(&file).unwrap();
    assert!(
        now.contains("// mine") && now.contains("\"on\": true"),
        "{now}"
    );
    let row = world.book.rows().next().unwrap().clone();
    let what = Pause {
        mirror: named(&whose(), "m"),
        doc: None,
        place: None,
    };
    let home = world.paths.data().join("mirrors");
    let roots = [(row.from.clone(), world.out.join("out"))].into();
    let told = let_go(&home, HERE, &[(what.clone(), false)], &roots, &|_| Ok(())).unwrap();
    assert_eq!(told[0].act, Act::Leave);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), was);
}
