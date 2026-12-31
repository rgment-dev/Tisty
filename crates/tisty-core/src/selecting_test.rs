use super::*;
use crate::event::{DocAdd, FolderAdd, Said};
use crate::{Op, Paths, Store, docs};

const HERE: &str = "dev_here";

struct World {
    _tmp: tempfile::TempDir,
    paths: Paths,
    store: Store,
}

impl World {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("data"), tmp.path().join("config"));
        let store = Store::open(paths.store(), DeviceId(HERE.into())).unwrap();
        Self {
            _tmp: tmp,
            paths,
            store,
        }
    }

    fn folder(&mut self, name: &str, parent: Option<FolderId>, computer: Option<&str>) -> FolderId {
        let id = ulid::Ulid::generate();
        let d = FolderAdd {
            name: name.into(),
            order: "a0".into(),
            parent,
            icon: None,
            color: None,
            computer: computer.map(|one| DeviceId(one.into())),
        };
        // Only a computer itself says a folder is its own.
        let whose = DeviceId(computer.unwrap_or(HERE).into());
        Store::open(self.paths.store(), whose)
            .unwrap()
            .append(Op::FolderAdd { id, d })
            .unwrap();
        id
    }

    fn doc(&mut self, body: &str, folder: Option<FolderId>, page_of: Option<DocId>) -> DocId {
        self.said(body, Said::of(body), folder, page_of)
    }

    fn said(
        &mut self,
        body: &str,
        said: Said,
        folder: Option<FolderId>,
        page_of: Option<DocId>,
    ) -> DocId {
        let made = docs::create(&self.paths.docs(), self.store.device(), body).unwrap();
        let id = ulid::Ulid::generate();
        let d = DocAdd {
            file: made.id,
            order: "a0".into(),
            folder,
            page_of,
            said: Some(said),
            ..bare()
        };
        self.store.append(Op::DocAdd { id, d }).unwrap();
        id
    }

    fn state(&self) -> State {
        State::replay(&crate::store::read_all(self.paths.store()).unwrap())
    }

    fn cache(&self) -> Cache {
        Cache::open(self.paths.cache()).unwrap().unwrap()
    }

    fn file(&self, state: &State, id: DocId) -> std::path::PathBuf {
        docs::resolve(&self.paths.docs(), &state.docs[&id].file).unwrap()
    }
}

fn bare() -> DocAdd {
    DocAdd {
        step_of: None,
        wrote: None,
        guest: false,
        sown: false,
        made: None,
        by: None,
        said: None,
        file: String::new(),
        order: String::new(),
        folder: None,
        page_of: None,
        task_of: None,
        edited: None,
        born_open: false,
    }
}

fn asked(json: serde_json::Value) -> Selection {
    serde_json::from_value(json).unwrap()
}

struct Told {
    picked: BTreeSet<DocId>,
    heads: BTreeSet<DocId>,
    unread: BTreeSet<DocId>,
    strange: BTreeSet<DocId>,
    parts: BTreeMap<DocId, BTreeMap<String, String>>,
}

fn told(
    world: &World,
    state: &State,
    cache: Option<&Cache>,
    reaches: &dyn Fn(&Kept) -> bool,
    selection: &Selection,
) -> Told {
    let selected = selection.over(&Sight {
        state,
        root: &world.paths.docs(),
        cache,
        computer: &DeviceId(HERE.into()),
        plugin: "recipes",
        reaches,
    });
    Told {
        picked: selected.picked.iter().map(|one| one.kept.id).collect(),
        heads: selected
            .picked
            .iter()
            .filter(|one| one.head)
            .map(|one| one.kept.id)
            .collect(),
        unread: selected.unread.iter().map(|one| one.id).collect(),
        strange: selected.strange.iter().map(|one| one.id).collect(),
        parts: selected
            .picked
            .into_iter()
            .map(|one| (one.kept.id, one.parts))
            .collect(),
    }
}

fn picked(world: &World, json: serde_json::Value) -> BTreeSet<DocId> {
    told(world, &world.state(), None, &|_| true, &asked(json)).picked
}

fn set<const N: usize>(ids: [DocId; N]) -> BTreeSet<DocId> {
    BTreeSet::from(ids)
}

#[test]
fn everything_asked_for_holds_at_once_and_what_is_left_out_asks_for_nothing() {
    let mut world = World::new();
    let clients = world.folder("Clients", None, None);
    let north = world.folder("North", Some(clients), None);
    let ana = world.doc(
        "---\nstatus: active\ntags: [vip]\n---\n# Ana\n",
        Some(clients),
        None,
    );
    let leo = world.doc(
        "---\nstatus: paused\ntags: [vip]\n---\n# Leo\n",
        Some(north),
        None,
    );
    let loose = world.doc("---\nstatus: active\n---\n# Loose\n", None, None);
    let page = world.doc("# January\n", None, Some(leo));

    let of = |json| picked(&world, json);
    assert_eq!(of(serde_json::json!({})), set([ana, leo, loose, page]));
    assert_eq!(
        of(serde_json::json!({ "folder": clients })),
        set([ana, leo, page])
    );
    assert_eq!(of(serde_json::json!({ "folder": north })), set([leo, page]));
    assert_eq!(of(serde_json::json!({ "parent": leo })), set([page]));
    assert_eq!(of(serde_json::json!({ "tags": ["vip"] })), set([ana, leo]));
    let active = serde_json::json!({ "fields": { "Status": "active" } });
    assert_eq!(of(active), set([ana, loose]));
    let both = serde_json::json!({ "folder": clients, "fields": { "status": "active" } });
    assert_eq!(of(both), set([ana]));
}

#[test]
fn a_type_is_told_by_its_mark_also_where_no_log_ever_said_it() {
    let mut world = World::new();
    let body = "---\nkind: recipes/dish\n---\n# Soup\n";
    let soup = world.doc(body, None, None);
    let unmarked = Said {
        kinds: None,
        ..Said::of(body)
    };
    let older = world.said(body, unmarked, None, None);
    let plain = world.doc("# Plain\n", None, None);
    let book = world.doc("---\ndiary: on\n---\n# 2026\n", None, None);
    let month = world.doc("# January\n", None, Some(book));

    let of = |kinds: &[&str]| picked(&world, serde_json::json!({ "kinds": kinds }));
    assert_eq!(of(&["recipes/dish"]), set([soup, older]));
    assert_eq!(of(&["doc"]), set([plain]));
    assert_eq!(
        of(&["diary", "recipes/dish"]),
        set([soup, older, book, month])
    );
}

#[test]
fn a_document_only_another_plugin_marks_is_a_doc_to_who_asks() {
    let mut world = World::new();
    let theirs = world.doc("---\nkind: garden/bed\n---\n# Roses\n", None, None);
    let near = world.doc("---\nkind: recipesplus/dish\n---\n# Stew\n", None, None);
    let both = "---\nkind: [garden/bed, recipes/dish]\n---\n# Herbs\n";
    let both = world.doc(both, None, None);
    let plain = world.doc("# Plain\n", None, None);

    let of = |kinds: &[&str]| picked(&world, serde_json::json!({ "kinds": kinds }));
    assert_eq!(of(&["doc"]), set([theirs, near, plain]));
    assert_eq!(of(&["garden/bed"]), set([theirs, both]));
    assert_eq!(of(&["recipes/dish"]), set([both]));
}

#[test]
fn what_is_for_another_computer_stays_out_unless_nobody_asks_whose_it_is() {
    let mut world = World::new();
    let shared = world.folder("Shared", None, None);
    let mine = world.folder("Desk", Some(shared), Some(HERE));
    let deep = world.folder("Deep", Some(mine), None);
    let theirs = world.folder("Laptop", Some(shared), Some("dev_other"));
    let all = world.doc("# All\n", Some(shared), None);
    let here = world.doc("# Here\n", Some(deep), None);
    let there = world.doc("# There\n", Some(theirs), None);

    let of = |whose: &[&str]| picked(&world, serde_json::json!({ "computers": whose }));
    assert_eq!(of(&["this"]), set([here]));
    assert_eq!(of(&["everyone"]), set([all]));
    assert_eq!(of(&["this", "everyone"]), set([all, here]));
    assert_eq!(of(&[]), set([all, here, there]));
}

#[test]
fn a_header_that_names_a_computer_goes_only_where_its_folder_says_the_same() {
    let mut world = World::new();
    let shared = world.folder("Shared", None, None);
    let mine = world.folder("Desk", Some(shared), Some(HERE));
    let theirs = world.folder("Laptop", Some(shared), Some("dev_other"));
    let on = |whose: &str| format!("---\nplace: [a/b, on-{whose}]\n---\n");
    let loose = world.doc("# No field\n", Some(shared), None);
    let bare = world.doc("---\nplace: a/b\n---\n", Some(shared), None);
    world.doc(&on(HERE), Some(shared), None);
    world.doc(&on("dev_other"), Some(shared), None);
    let followed = world.doc("# No field\n", Some(mine), None);
    let both = world.doc(&on(HERE), Some(mine), None);
    world.doc("---\nplace: a/b\n---\n", Some(mine), None);
    world.doc(&on("dev_other"), Some(mine), None);
    world.doc(
        &format!("---\nplace: [on-{HERE}, on-dev_other]\n---\n"),
        Some(mine),
        None,
    );
    world.doc(&on("dev_other"), Some(theirs), None);
    world.doc(&on(HERE), Some(theirs), None);

    let of = |whose: &[&str]| {
        let mark = serde_json::json!({ "field": "place", "as": "on-{computer}" });
        picked(
            &world,
            serde_json::json!({ "computers": whose, "marked": mark }),
        )
    };
    assert_eq!(of(&["this"]), set([followed, both]));
    assert_eq!(of(&["everyone"]), set([loose, bare]));
    assert_eq!(
        of(&["this", "everyone"]),
        set([loose, bare, followed, both])
    );
}

#[test]
fn one_whose_mark_cannot_be_read_waits_unless_its_folder_is_of_another_computer() {
    let mut world = World::new();
    let mine = world.folder("Desk", None, Some(HERE));
    let theirs = world.folder("Laptop", None, Some("dev_other"));
    let lost = world.doc("# Lost\n", Some(mine), None);
    let away = world.doc("# Away\n", Some(theirs), None);
    let state = world.state();
    for id in [lost, away] {
        std::fs::remove_file(world.file(&state, id)).unwrap();
    }

    let selection = asked(serde_json::json!({
        "computers": ["this", "everyone"],
        "marked": { "field": "place", "as": "on-{computer}" },
    }));
    let told = told(&world, &state, None, &|_| true, &selection);
    assert_eq!(told.picked, set([]));
    assert_eq!(told.unread, set([lost]));
}

#[test]
fn a_header_past_the_limits_is_never_taken_for_one_that_names_no_computer() {
    let mut world = World::new();
    let shared = world.folder("Shared", None, None);
    let long = |lines: usize| {
        let more: String = (0..lines)
            .map(|at| format!("f{at}: some words\n"))
            .collect();
        format!("---\nplace: [a/b, on-dev_other]\n{more}---\n")
    };
    let past = world.doc(&long(front::KEYS_AT_MOST), Some(shared), None);
    let huge = world.doc(&long(front::OWN_BLOCK_AT_MOST / 10), Some(shared), None);
    let words = world.doc("---\nOnly words\n---\n", Some(shared), None);

    let mut asks = serde_json::json!({ "computers": ["everyone"] });
    assert_eq!(picked(&world, asks.clone()), set([past, huge, words]));
    asks["marked"] = serde_json::json!({ "field": "place", "as": "on-{computer}" });
    let told = told(&world, &world.state(), None, &|_| true, &asked(asks));
    assert_eq!(told.picked, set([words]));
    assert_eq!(told.unread, set([past, huge]));
}

#[test]
fn what_was_first_kept_on_another_computer_is_not_made_here() {
    let mut world = World::new();
    let shared = world.folder("Shared", None, None);
    let here = world.doc("# Here\n", Some(shared), None);
    let made = docs::create(
        &world.paths.docs(),
        &DeviceId("dev_other".into()),
        "# There\n",
    );
    let there = ulid::Ulid::generate();
    let d = DocAdd {
        file: made.unwrap().id,
        order: "a0".into(),
        folder: Some(shared),
        ..bare()
    };
    Store::open(world.paths.store(), DeviceId("dev_other".into()))
        .unwrap()
        .append(Op::DocAdd { id: there, d })
        .unwrap();

    let of = |only: bool| picked(&world, serde_json::json!({ "made_here": only }));
    assert_eq!(of(true), set([here]));
    assert_eq!(of(false), set([here, there]));
}

#[test]
fn what_an_assistant_of_this_computer_made_was_made_here() {
    let mut world = World::new();
    let one = world.doc("# By its assistant\n", None, None);
    let mut state = world.state();
    let assistant = DeviceId("dev_assistant".into());
    state.docs.get_mut(&one).unwrap().made_by = Some(assistant.clone());

    let selection = asked(serde_json::json!({ "made_here": true }));
    let of = |state: &State| {
        let told = told(&world, state, None, &|_| true, &selection);
        (told.picked, told.unread)
    };
    assert_eq!(of(&state), (set([]), set([])));
    state.assistants.insert(assistant.clone());
    assert_eq!(of(&state), (set([]), set([one])));
    state.hosts.insert(assistant.clone(), DeviceId(HERE.into()));
    assert_eq!(of(&state), (set([one]), set([])));
    state.hosts.insert(assistant, DeviceId("dev_other".into()));
    assert_eq!(of(&state), (set([]), set([])));
}

#[test]
fn words_marked_for_another_computer_since_they_were_picked_say_nothing() {
    let mut world = World::new();
    let id = world.doc("---\nplace: a/b\n---\n", None, None);
    let state = world.state();
    let selection = asked(serde_json::json!({
        "computers": ["everyone"],
        "marked": { "field": "place", "as": "on-{computer}" },
        "fields": { "place": "{who}/{name}" },
    }));
    let now = |body: &str| selection.parts(&state, &state.docs[&id], body).is_some();
    assert!(now("---\nplace: a/b\n---\n"));
    assert!(!now("---\nplace: [a/b, on-dev_other]\n---\n"));
    let long = "more: words\n".repeat(front::KEYS_AT_MOST);
    assert!(!now(&format!("---\nplace: a/b\n{long}---\n")));
}

#[test]
fn a_mark_that_does_not_say_the_computer_once_is_refused() {
    for says in ["on", "on-{who}", "{computer}/{who}", ""] {
        let mark = serde_json::json!({ "marked": { "field": "place", "as": says } });
        assert!(serde_json::from_value::<Selection>(mark).is_err(), "{says}");
    }
    for field in ["", " ", "place ", "place:", "#place"] {
        let mark = serde_json::json!({ "marked": { "field": field, "as": "on-{computer}" } });
        assert!(
            serde_json::from_value::<Selection>(mark).is_err(),
            "{field}"
        );
    }
}

#[test]
fn each_part_is_told_and_the_head_marks_one_without_leaving_the_others_out() {
    let mut world = World::new();
    let card = |at: &str| format!("---\nplace: {at}\n---\n# x\n");
    let main = world.doc(&card("ana/recipe/soup/MAIN.md"), None, None);
    let side = world.doc(&card("ana/recipe/soup/photos/one.md"), None, None);
    let selection = asked(serde_json::json!({
        "fields": { "place": "{who}/recipe/{name}/{file...}" },
        "head": { "place": "{who}/recipe/{name}/MAIN.md" },
    }));

    let told = told(&world, &world.state(), None, &|_| true, &selection);
    assert_eq!(told.picked, set([main, side]));
    assert_eq!(told.heads, set([main]));
    assert_eq!(told.parts[&side]["name"], "soup");
    assert_eq!(told.parts[&side]["file"], "photos/one.md");
}

#[test]
fn what_whoever_asks_may_not_read_is_neither_opened_nor_told_apart_from_nothing() {
    let mut world = World::new();
    let open = world.doc("---\nstatus: active\n---\n# Open\n", None, None);
    let shut = world.doc("---\nstatus: active\n---\n# Shut\n", None, None);
    let gone = world.doc("---\nstatus: active\n---\n# Gone\n", None, None);
    let page = world.doc("# Page\n", None, Some(shut));
    let state = world.state();
    std::fs::remove_file(world.file(&state, gone)).unwrap();
    let reaches = |kept: &Kept| kept.id != shut && kept.id != gone;
    let told = |json| told(&world, &state, None, &reaches, &asked(json));

    crate::counting::from_now();
    let active = told(serde_json::json!({ "fields": { "status": "active" } }));
    assert_eq!(active.picked, set([open]));
    assert_eq!(active.unread, set([]));
    assert_eq!(
        crate::counting::opens(),
        2,
        "only what may be read is opened"
    );

    let under = told(serde_json::json!({ "parent": shut }));
    let nobody = told(serde_json::json!({ "parent": ulid::Ulid::generate() }));
    assert_eq!((under.picked, under.unread), (nobody.picked, nobody.unread));
    assert!(told(serde_json::json!({})).picked.contains(&page));
}

#[test]
fn a_file_that_does_not_open_is_not_said_to_have_left() {
    let mut world = World::new();
    let ana = world.doc("---\nstatus: active\n---\n# Ana\n", None, None);
    let state = world.state();
    std::fs::remove_file(world.file(&state, ana)).unwrap();
    let told = |json| told(&world, &state, None, &|_| true, &asked(json));

    let judged = told(serde_json::json!({ "fields": { "status": "active" } }));
    assert_eq!((judged.picked, judged.unread), (set([]), set([ana])));
    // Known to be one of them with its file closed, it is still one: only whether it goes first is not known.
    let headed = told(serde_json::json!({ "head": { "status": "active" } }));
    assert_eq!((headed.picked, headed.heads), (set([ana]), set([])));
    assert_eq!(headed.unread, set([]));
}

#[test]
fn a_file_is_opened_once_and_again_only_when_it_changes() {
    let mut world = World::new();
    let ana = world.doc("---\nstatus: active\n---\n# Ana\n", None, None);
    world.doc("# No header\n", None, None);
    let (state, cache) = (world.state(), world.cache());
    let active = asked(serde_json::json!({ "fields": { "status": "active" } }));
    let ask = || {
        crate::counting::from_now();
        let picked = told(&world, &state, Some(&cache), &|_| true, &active).picked;
        (picked, crate::counting::opens() > 0)
    };

    assert_eq!(ask(), (set([ana]), true));
    assert_eq!(ask(), (set([ana]), false));
    std::fs::write(world.file(&state, ana), "---\nstatus: paused\n---\n# Ana\n").unwrap();
    assert_eq!(ask(), (set([]), true));
}

#[test]
fn a_header_goes_from_the_cache_with_its_document() {
    let mut world = World::new();
    let ana = world.doc("---\nstatus: active\n---\n# Ana\n", None, None);
    let (state, cache) = (world.state(), world.cache());
    let kept = &state.docs[&ana];
    let root = world.paths.docs();
    headers(&root, Some(&cache), &[kept]);
    let stamp = format!(
        "{} {}",
        docs::told_of(&root, &kept.file).unwrap(),
        kept.print.as_deref().unwrap()
    );
    assert!(cache.header(&kept.file, &stamp).is_some());

    std::fs::remove_file(world.file(&state, ana)).unwrap();
    docs::forget_stray_cards(&root, Some(&cache));
    assert_eq!(cache.header(&kept.file, &stamp), None);
}

#[test]
fn a_selection_travels_whole_and_one_that_asks_for_more_is_not_read_in_part() {
    let said = serde_json::json!({
        "computers": ["this", "everyone"],
        "marked": { "field": "place", "as": "on-{computer}" },
        "made_here": true,
        "fields": { "place": "{who}/recipe/{name}" },
    });
    let selection = asked(said.clone());
    assert_eq!(serde_json::to_value(&selection).unwrap(), said);

    let later = serde_json::json!({ "fields": { "status": "active" }, "since": "2027-01-01" });
    assert!(serde_json::from_value::<Selection>(later).is_err());
}

#[test]
fn what_is_picked_comes_by_id_however_the_log_told_it() {
    let mut world = World::new();
    let mut ids: Vec<DocId> = (0..6)
        .map(|n| world.doc(&format!("# {n}\n"), None, None))
        .collect();
    ids.sort();
    let (state, root) = (world.state(), world.paths.docs());
    let selected = Selection::default().over(&Sight {
        state: &state,
        root: &root,
        cache: None,
        computer: &DeviceId(HERE.into()),
        plugin: "recipes",
        reaches: &|_| true,
    });
    let picked: Vec<DocId> = selected.picked.iter().map(|one| one.kept.id).collect();
    assert_eq!(picked, ids);
}

#[test]
fn a_field_that_says_something_else_beside_what_is_asked_is_held_and_not_let_go() {
    let mut world = World::new();
    let card = |said: &str| format!("---\nplace: {said}\n---\n# x\n");
    let bare = world.doc(&card("ana/recipe/soup"), None, None);
    let known = world.doc(&card("[ana/recipe/bread, crlf, on-dev_x]"), None, None);
    let later = world.doc(&card("[ana/recipe/cake, crlf, sealed]"), None, None);
    let apart = world.doc(&card("[ana/tool/oven, sealed]"), None, None);
    let twice = world.doc(
        "---\nplace: ana/recipe/pie\nPlace: sealed\n---\n",
        None,
        None,
    );
    let more = "more: words\n".repeat(front::KEYS_AT_MOST);
    let long = world.doc(
        &format!("---\nplace: ana/recipe/tea\n{more}---\n"),
        None,
        None,
    );
    let state = world.state();
    let selection = asked(serde_json::json!({
        "fields": { "place": "{who}/recipe/{name}" },
        "beside": { "PLACE": ["crlf", "on-{computer}"] },
    }));

    let told = told(&world, &state, None, &|_| true, &selection);
    assert_eq!(told.picked, set([bare, known]));
    assert_eq!(told.strange, set([later, twice]));
    assert_eq!(told.unread, set([long]));
    assert!(!told.parts.contains_key(&apart));
    assert_eq!(
        told.parts[&known],
        BTreeMap::from([
            ("who".into(), "ana".into()),
            ("name".into(), "bread".into())
        ])
    );
    let now = |said: &str| selection.parts(&state, &state.docs[&bare], &card(said));
    assert!(now("[ana/recipe/soup, crlf]").is_some());
    assert!(now("[ana/recipe/soup, sealed]").is_none());
}

#[test]
fn a_field_that_says_twice_what_is_asked_or_whose_computer_it_is_for_is_held() {
    let mut world = World::new();
    let here = world.folder("Here", None, Some(HERE));
    let card = |said: &str| format!("---\nplace: {said}\n---\n");
    let mut doc = |said: &str| world.doc(&card(said), Some(here), None);
    let one = doc("[ana/recipe/soup, on-dev_here]");
    let same = doc("[ana/recipe/bread, ana/recipe/bread, on-dev_here]");
    let places = doc("[ana/recipe/cake, ana/recipe/pie, on-dev_here]");
    let computers = doc("[ana/recipe/tea, on-dev_here, on-dev_x]");
    doc("[ana/tool/oven, on-dev_here, on-dev_x]");
    doc("[ana/recipe/stew, on-dev_x, on-dev_y]");
    doc("[ana/recipe/rice, ana/recipe/corn, on-dev_x]");
    let state = world.state();
    let mut said = serde_json::json!({
        "fields": { "place": "{who}/recipe/{name}" },
        "computers": ["this"],
        "marked": { "field": "place", "as": "on-{computer}" },
        "beside": { "place": ["on-{computer}"] },
    });
    let held = told(&world, &state, None, &|_| true, &asked(said.clone()));
    assert_eq!(held.strange, set([places, computers]));
    assert_eq!(held.picked, set([one, same]));

    said.as_object_mut().unwrap().remove("beside");
    let free = told(&world, &state, None, &|_| true, &asked(said));
    assert!(free.strange.is_empty());
    assert_eq!(free.picked, set([one, same]));
}

#[test]
fn a_field_may_be_kept_to_some_words_without_being_asked_for() {
    let mut world = World::new();
    let without = world.doc("# x\n", None, None);
    let ready = world.doc("---\nstatus: ready\n---\n", None, None);
    let other = world.doc("---\nstatus: later\n---\n", None, None);
    let selection = asked(serde_json::json!({ "beside": { "status": ["ready"] } }));
    let told = told(&world, &world.state(), None, &|_| true, &selection);
    assert_eq!(told.picked, set([without, ready]));
    assert_eq!(told.strange, set([other]));
}

#[test]
fn what_a_field_may_say_beside_is_bounded_and_named_once() {
    let many: Vec<&str> = vec!["x"; 21];
    for beside in [
        serde_json::json!({ "status": many }),
        serde_json::json!({ "status": ["a"], "Status": ["b"] }),
        serde_json::json!({ "status": ["{"] }),
    ] {
        let one = serde_json::json!({ "beside": beside });
        assert!(serde_json::from_value::<Selection>(one).is_err());
    }
    let kept = asked(serde_json::json!({ "beside": { "status": ["a", "on-{computer}"] } }));
    let said = serde_json::to_value(&kept).unwrap();
    assert_eq!(asked(said), kept);
}

#[test]
fn selections_answered_together_look_at_each_file_once() {
    let mut world = World::new();
    let id = world.doc("---\nstatus: ready\n---\n", None, None);
    let state = world.state();
    let sight = Sight {
        state: &state,
        root: &world.paths.docs(),
        cache: None,
        computer: &DeviceId(HERE.into()),
        plugin: "recipes",
        reaches: &|_| true,
    };
    let ready = Pattern::read("ready").unwrap();
    let fields = BTreeMap::from([("status".to_owned(), Ways::One(ready))]);
    let selection = Selection {
        fields: Wanted::try_from(fields).unwrap(),
        ..Selection::default()
    };
    let mut headers = Headers::default();
    assert_eq!(selection.over_read(&sight, &mut headers).picked.len(), 1);
    std::fs::remove_file(world.file(&state, id)).unwrap();
    assert_eq!(selection.over_read(&sight, &mut headers).picked.len(), 1);
    assert_eq!(selection.over(&sight).unread.len(), 1);
}
