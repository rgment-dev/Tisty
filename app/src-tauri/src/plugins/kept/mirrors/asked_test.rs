use serde_json::{Value, json};
use tisty_core::model::DocId;
use tisty_core::selecting::Computer;
use ulid::Ulid;

use super::*;

const DOC: &str = "2027-01-10-trip";

fn asks(one: Value) -> Result<Union, Fault> {
    let known = DocId::from(1u128);
    let names = Names {
        docs: &|id| (id == DOC).then_some(known),
        keeps: &|key| Ok(key == "entry"),
    };
    union_of(serde_json::from_value(one).unwrap(), &names)
}

fn plain() -> Value {
    json!({
        "from": { "every": { "kinds": ["note"], "fields": { "status": "{status}" } } },
        "to": [{ "place": "inbox", "path": "{status}/{title}.md" }],
        "way": "both",
    })
}

fn but(at: &str, value: Value) -> Result<Union, Fault> {
    let mut one = plain();
    let (over, name) = at.rsplit_once('/').unwrap();
    one.pointer_mut(over).unwrap()[name] = value;
    asks(one)
}

#[test]
fn a_filter_becomes_what_tisty_looks_for_word_by_word() {
    let folder = Ulid::generate();
    let every = json!({
        "folder": folder.to_string(), "parent": DOC, "kinds": ["note", "one/board"], "tags": ["home"],
        "computers": ["this", "everyone"], "marked": { "field": "lives", "as": "on-{computer}" }, "madeHere": true,
        "fields": { "status": ["{who}/a", "b/{who}"], "area": "house" },
        "beside": { "status": ["bom", "on-{computer}"], "area": [] },
    });
    let of = but("/from/every", every).unwrap().of;
    assert_eq!(
        (of.folder, of.parent),
        (Some(folder), Some(DocId::from(1u128)))
    );
    assert!(of.kinds.iter().eq(["note", "one/board"]));
    assert_eq!(of.tags.len(), 1);
    assert!(of.computers.contains(&Computer::This) && of.computers.contains(&Computer::Everyone));
    assert!(of.made_here);
    let marked = serde_json::to_value(&of.marked).unwrap();
    assert_eq!(marked, json!({ "field": "lives", "as": "on-{computer}" }));
    let fields = serde_json::to_value(&of.fields).unwrap();
    let said = json!({ "status": ["{who}/a", "b/{who}"], "area": "house" });
    assert_eq!(fields, said);
    let beside = serde_json::to_value(&of.beside).unwrap();
    let said = json!({ "status": ["bom", "on-{computer}"], "area": [] });
    assert_eq!(beside, said);
    let unread = json!({ "kinds": ["note"], "beside": { "status": ["on-{computer"] } });
    assert_eq!(
        but("/from/every", unread).unwrap_err().why,
        Refused::Invalid
    );
    for wrong in [
        json!({ "field": "lives", "as": "here" }),
        json!({ "field": "a:b", "as": "on-{computer}" }),
        json!({ "field": "lives", "as": "on-{computer" }),
    ] {
        let every = json!({ "kinds": ["note"], "computers": ["this"], "marked": wrong });
        let why = but("/from/every", every).unwrap_err().why;
        assert_eq!(why, Refused::Invalid, "{wrong}");
    }
}

#[test]
fn some_things_are_those_documents_or_one_whole_folder() {
    let things = |all: Value| but("/from", json!({ "things": all }));
    let of = things(json!([{ "doc": DOC }])).unwrap().of;
    assert!(of.docs.iter().eq([&DocId::from(1u128)]));
    let folder = Ulid::generate();
    let of = things(json!([{ "folder": folder.to_string() }]))
        .unwrap()
        .of;
    assert_eq!(of.folder, Some(folder));
    assert_eq!(
        things(json!([{ "doc": "another" }])).unwrap_err().why,
        Refused::Missing
    );
    assert_eq!(
        things(json!([{ "own": "another" }])).unwrap_err().why,
        Refused::Missing
    );
    assert_eq!(
        things(json!([{ "own": "entry" }])).unwrap_err().why,
        Refused::Invalid,
        "it takes nothing back"
    );
    let mut out = plain();
    out["way"] = json!("out");
    out["from"] = json!({ "things": [{ "own": "entry" }, { "doc": DOC }] });
    let both = asks(out).unwrap();
    assert!(both.own.iter().eq(["entry"]) && both.of.docs.len() == 1);
    assert_eq!(
        things(json!([])).unwrap_err().why,
        Refused::Invalid,
        "it would take all of them"
    );
}

#[test]
fn each_way_and_each_question_go_on_their_own() {
    for (way, out, back) in [
        ("out", true, false),
        ("in", false, true),
        ("both", true, true),
    ] {
        let ways = but("/way", json!(way)).unwrap().ways;
        assert_eq!((ways.out, ways.back), (out, back));
        let needed: Vec<_> = needs(ways).collect();
        assert_eq!(needed.contains(&"mirror.out"), out);
        assert_eq!(needed.contains(&"mirror.in"), back);
    }
    let plain = asks(plain()).unwrap();
    assert_eq!((plain.asks, plain.elsewhere), (Ways::default(), false));
    let asked = but("/asks", json!({ "out": false, "in": true }))
        .unwrap()
        .asks;
    assert!(asked.back && !asked.out);
    assert!(but("/elsewhere", json!(true)).unwrap().elsewhere && !plain.first);
    assert!(but("/first", json!(true)).unwrap().first);
}

#[test]
fn a_target_says_what_it_takes_and_which_documents_go_there() {
    let to = json!([
        { "place": "a", "takes": "by-extension", "head": "<!-- kept -->\n", "when": { "status": "{x}", "done": true, "n": 3 } },
        { "place": "b", "takes": "code", "path": "{title}.sh" },
    ]);
    let all = but("/to", to).unwrap().to;
    assert_eq!(all[0].at, "{title}.md");
    assert_eq!(all[0].form.taken, Taken::ByExtension);
    assert_eq!(all[0].form.head.as_deref(), Some("<!-- kept -->\n"));
    let says = |body: &str| {
        all[0]
            .when
            .caught(&tisty_markdown::front::fields(body))
            .is_some()
    };
    assert!(says("---\nstatus: \"{x}\"\ndone: true\nn: 3\n---\n"));
    assert!(
        !says("---\nstatus: any\ndone: true\nn: 3\n---\n"),
        "a brace is only a brace"
    );
    assert_eq!(all[1].form.taken, Taken::Always(Part::Code));
    assert!(all[1].when.is_empty());
}

#[test]
fn what_tisty_does_not_do_yet_is_never_taken_in_part() {
    let of = |at: &str, value| but(at, value).unwrap_err().why;
    assert_eq!(of("/cut", json!({ "lines": true })), Refused::Invalid);
    for one in [
        json!({ "own": "entry", "version": "v" }),
        json!({ "place": "a", "version": "v" }),
        json!({ "doc": DOC, "version": "v" }),
    ] {
        let from = json!({ "things": [one] });
        assert_eq!(of("/from", from), Refused::Unfit);
    }
    let outside = json!({ "things": [{ "place": "a", "file": "b.md" }] });
    assert_eq!(of("/from", outside), Refused::Invalid);
    let mut nowhere = plain();
    nowhere.as_object_mut().unwrap().remove("to");
    assert_eq!(asks(nowhere).unwrap_err().why, Refused::Invalid);
}

fn piece_to(path: &str, kind: &str, at: &str) -> Value {
    let mut one = plain();
    one["way"] = json!("out");
    one["to"] = json!([{ "place": "a", "path": path, "part": { "kind": kind, "at": at } }]);
    one
}

#[test]
fn a_piece_is_taken_as_it_is_named_and_only_where_a_file_has_one() {
    for (path, kind) in [
        ("s.json", "key"),
        ("s.md", "line"),
        ("s.md", "section"),
        ("s.json", "item"),
    ] {
        let part = asks(piece_to(path, kind, "One")).unwrap().to.remove(0).part;
        let said = json!(part_of(&part.unwrap()));
        assert_eq!(said, json!({ "kind": kind, "at": "One" }));
    }
    for (path, kind, at) in [
        ("s.toml", "key", "one"),
        ("s.json", "section", "One"),
        ("s.json", "key", "mcpServers.one"),
    ] {
        let why = asks(piece_to(path, kind, at)).unwrap_err().why;
        assert_eq!(why, Refused::Unfit, "{path} {at}");
    }
    let why = |one: Value| format!("{:?}", asks(one).unwrap_err());
    let mut both = piece_to("s.json", "key", "one");
    both["way"] = json!("both");
    let mut headed = piece_to("s.md", "line", "one");
    headed["to"][0]["head"] = json!("Hello\n");
    for one in [both, headed, piece_to("s.json", "key", "a..b")] {
        assert!(why(one.clone()).contains("part"), "{one}");
    }
}

#[test]
fn its_plugin_turns_the_files_and_says_where_a_long_one_is_cut() {
    let with = |cut: Value| {
        let mut said = plain();
        said["shaped"] = json!(true);
        if !cut.is_null() {
            said["cut"] = cut;
        }
        asks(said).map(|one| one.shaped)
    };
    assert_eq!(asks(plain()).unwrap().shaped, None);
    assert_eq!(with(Value::Null).unwrap(), Some(Cut::Nowhere));
    assert_eq!(with(json!({ "lines": true })).unwrap(), Some(Cut::Lines));
    let at = Some(Cut::At("---".into()));
    assert_eq!(with(json!({ "separator": "---" })).unwrap(), at);
    for odd in [json!({ "lines": false }), json!({ "separator": "a\nb" })] {
        assert_eq!(
            with(odd.clone()).unwrap_err().why,
            Refused::Invalid,
            "{odd}"
        );
    }
    let mut blank = plain();
    blank["shaped"] = json!(true);
    blank["cut"] = json!({ "separator": " " });
    assert!(serde_json::from_value::<MirrorAsked>(blank).is_err());
    let mut outside = json!({ "from": { "things": [{ "place": "chats" }] }, "way": "in" });
    outside["shaped"] = json!(true);
    outside["cut"] = json!({ "lines": true });
    let of = asks(outside).unwrap();
    assert!(of.comes && of.shaped == Some(Cut::Lines));
    for way in ["out", "in"] {
        let mut asking = plain();
        asking["shaped"] = json!(true);
        asking["asks"] = json!({ "out": way == "out", "in": way == "in" });
        assert_eq!(asks(asking).unwrap_err().why, Refused::Unfit);
    }
    let mut headed = plain();
    headed["shaped"] = json!(true);
    headed["to"] = json!([{ "place": "a", "head": "x\n" }]);
    assert_eq!(asks(headed).unwrap_err().why, Refused::Invalid);
}

#[test]
fn what_is_not_well_formed_is_told_by_its_name() {
    for (at, value, name) in [
        ("/from/every", json!({}), "from"),
        (
            "/from/every",
            json!({ "kinds": ["note"], "fields": { "a": "{" } }),
            "from",
        ),
        (
            "/from/every",
            json!({ "kinds": ["note"], "head": { "a": "b" } }),
            "from",
        ),
        ("/to", json!([]), "to"),
        ("/to", json!([{ "place": "a" }, { "place": "a" }]), "to"),
        ("/to", json!([{ "place": "a", "path": "{title" }]), "path"),
        ("/to", json!([{ "place": "a", "head": " \n" }]), "head"),
        ("/to", json!([{ "place": "a", "head": "a\r\n" }]), "head"),
        (
            "/to",
            json!([{ "place": "a", "head": "---\nhooks: x\n---\n" }]),
            "head",
        ),
        ("/born", json!({ "field": "how" }), "born"),
    ] {
        let why = but(at, value).unwrap_err();
        assert_eq!(why.why, Refused::Invalid, "{at}");
        assert_eq!(why.data, Fault::invalid(name).data, "{at}");
    }
}

fn brings(things: Value) -> Value {
    json!({ "from": { "things": things }, "way": "in" })
}

#[test]
fn a_place_or_a_folder_of_it_is_where_files_come_from() {
    let things = json!([{ "place": "inbox" }, { "place": "away", "file": "deep/er" }]);
    let union = asks(brings(things)).unwrap();
    let to: Vec<_> = (union.to.iter())
        .map(|one| (one.place.as_str(), one.at.as_str()))
        .collect();
    assert_eq!(to, [("inbox", ""), ("away", "deep/er")]);
    assert!(union.comes && union.of == Selection::default());
    assert_eq!((union.ways.out, union.ways.back), (false, true));
    let mut asked = brings(json!([{ "place": "inbox" }]));
    asked["asks"] = json!({ "out": false, "in": true });
    assert!(asks(asked).unwrap().asks.back);
}

#[test]
fn what_comes_from_outside_goes_one_way_and_where_the_person_says() {
    let with = |name: &str, value: Value| {
        let mut one = brings(json!([{ "place": "inbox" }]));
        one[name] = value;
        asks(one).unwrap_err()
    };
    let invalid = |why: Fault, what: &str| {
        assert_eq!(why, Fault::invalid(what));
    };
    invalid(with("way", json!("both")), "way");
    invalid(with("way", json!("out")), "way");
    invalid(with("to", json!([{ "place": "inbox" }])), "to");
    invalid(with("cut", json!({ "lines": true })), "cut");
    let mut shaped = brings(json!([{ "place": "inbox" }]));
    shaped["shaped"] = json!(true);
    let shaped = asks(shaped).unwrap();
    assert!(shaped.comes && !shaped.ways.out && shaped.shaped == Some(Cut::Nowhere));
    let why = asks(brings(json!([{ "place": "inbox" }, { "place": "inbox" }])));
    invalid(why.unwrap_err(), "from");
    let mixed = asks(brings(json!([{ "place": "inbox" }, { "doc": DOC }])));
    assert_eq!(mixed.unwrap_err().why, Refused::Unfit);
    let version = asks(brings(json!([{ "place": "inbox", "version": "v1" }])));
    assert_eq!(version.unwrap_err().why, Refused::Unfit);
    let mut without = plain();
    without.as_object_mut().unwrap().remove("to");
    invalid(asks(without).unwrap_err(), "to");
}

#[test]
fn new_files_are_taken_only_to_one_folder_kept_both_ways_with_one_place() {
    let folder = Ulid::generate().to_string();
    let good = json!({
        "from": { "things": [{ "folder": folder }] }, "way": "both", "new": true,
        "to": [{ "place": "inbox", "path": "{title}.md" }],
    });
    let union = asks(good.clone()).unwrap();
    assert!(union.bears() && union.of.folder.is_some());
    let with = |at: &str, value: Value| {
        let mut one = good.clone();
        one[at] = value;
        asks(one)
    };
    let every = with("from", json!({ "every": { "folder": folder } })).unwrap();
    assert!(every.bears());
    let plain = with("new", json!(false)).unwrap();
    let mut unsaid = good.clone();
    unsaid.as_object_mut().unwrap().remove("new");
    assert_eq!(plain, asks(unsaid).unwrap());
    assert!(!plain.comes);
    let to = json!({ "place": "inbox", "path": "{title}.md" });
    let away = json!({ "place": "away", "path": "{title}.md" });
    for (at, value, what) in [
        ("way", json!("out"), "way"),
        ("way", json!("in"), "way"),
        ("from", json!({ "things": [{ "doc": DOC }] }), "from"),
        ("from", json!({ "every": { "kinds": ["note"] } }), "from"),
        (
            "from",
            json!({ "every": { "folder": folder, "tags": ["home"] } }),
            "from",
        ),
        ("to", json!([to, away]), "to"),
        ("shaped", json!(true), "shaped"),
    ] {
        let why = with(at, value.clone()).unwrap_err();
        assert_eq!(why, Fault::invalid(what), "{at} {value}");
    }
    let mut brings = brings(json!([{ "place": "inbox" }]));
    brings["new"] = json!(true);
    assert_eq!(asks(brings.clone()).unwrap_err(), Fault::invalid("way"));
    brings["way"] = json!("both");
    assert_eq!(asks(brings).unwrap_err(), Fault::invalid("from"));
}

#[test]
fn a_half_of_a_line_is_for_no_shell_and_has_nothing_around_it() {
    let call = |more: Value| {
        let mut one = json!({ "instead": "{x}", "script": "a.sh" });
        one.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        serde_json::from_value(one).map(called).unwrap()
    };
    let half = |more| call(more).map(|one| one.gives);
    assert_eq!(half(json!({ "gives": "program" })), Ok(Some(Half::Program)));
    assert_eq!(half(json!({ "gives": "args" })), Ok(Some(Half::Args)));
    let among = call(json!({ "within": true, "windows": "powershell" })).unwrap();
    assert!(among.within && among.windows == Shell::Powershell);
    for wrong in [
        json!({ "gives": "args", "windows": "sh" }),
        json!({ "gives": "program", "windows": "cmd" }),
        json!({ "gives": "program", "within": true }),
    ] {
        assert_eq!(half(wrong.clone()), Err(Fault::invalid("calls")), "{wrong}");
    }
}
