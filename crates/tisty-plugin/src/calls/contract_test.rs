use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::*;
use crate::bridge::{FREE, METHODS, PLUGIN_METHODS};
use crate::calls::docs::DRAWN_WITHIN_MS;
use crate::calls::{Ask, By, Lacks};

fn document() -> Value {
    openrpc().unwrap()
}

/// The calls that are out: those of the next minor are held to the tests of its families.
fn out(document: &Value) -> Vec<&Value> {
    let all = document["methods"].as_array().unwrap().iter();
    all.filter(|one| one["x-tisty-since"] == "1.0").collect()
}

fn method_of(document: &Value, name: &str) -> Value {
    document["methods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == name)
        .cloned()
        .unwrap()
}

const EITHER: &[(&str, &[&str])] = &[
    ("docs.openLink", &["docs.private"]),
    #[cfg(tisty_flag = "plugin_api_next")]
    ("ui.open", &["history.restore"]),
    (
        "linked.ask",
        &["linked.read", "linked.write", "linked.resolve"],
    ),
    (
        "linked.check",
        &["linked.read", "linked.write", "linked.resolve"],
    ),
    ("sheet.changed", &["ui.sheets-others"]),
    ("sheet.hold", &["ui.sheets-others"]),
];

const FAKE_TEXT: Text = Text {
    summary: "Does it.",
    description: "",
    who: Who::Tisty,
    since: "1.0",
    result: "nothing",
    refusals: &[(Refused::Denied, "Not allowed.")],
    limits: &[],
};

macro_rules! fake {
    ($name:ident, $text:expr, $examples:expr) => {
        #[derive(Debug, Deserialize, JsonSchema)]
        #[allow(dead_code)]
        struct $name {
            #[schemars(description = "A thing.")]
            thing: String,
        }

        impl Call for $name {
            const NAME: &'static str = "docs.get";
            type Value = String;
        }

        impl Described for $name {
            const TEXT: Text = $text;

            fn examples() -> Vec<Example<String>> {
                $examples
            }
        }
    };
}

fn good_example() -> Vec<Example<String>> {
    vec![Example {
        name: "One",
        args: json!({ "thing": "x" }),
        value: "y".to_owned(),
    }]
}

fake!(
    NoSummary,
    Text {
        summary: " ",
        ..FAKE_TEXT
    },
    good_example()
);
fake!(NoExample, FAKE_TEXT, Vec::new());
fake!(
    BadExample,
    FAKE_TEXT,
    vec![Example {
        name: "Bad",
        args: json!({ "thing": 7 }),
        value: "y".to_owned(),
    }]
);
fake!(
    NoRefusalText,
    Text {
        refusals: &[(Refused::Denied, "")],
        ..FAKE_TEXT
    },
    good_example()
);
fake!(Fine, FAKE_TEXT, good_example());

fn declared_names(document: &Value) -> BTreeSet<&str> {
    document["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect()
}

fn undeclared<'a>(served: &BTreeSet<&'a str>, declared: &BTreeSet<&str>) -> Vec<&'a str> {
    let left = served.iter().copied();
    left.filter(|name| !declared.contains(name)).collect()
}

fn served() -> BTreeSet<&'static str> {
    METHODS
        .iter()
        .map(|(name, _)| *name)
        .chain(WINDOW_METHODS.iter().map(|(name, _)| *name))
        .chain(PLUGIN_METHODS.iter().map(|(name, _)| *name))
        .chain(FREE.iter().copied())
        .collect()
}

#[test]
fn every_method_of_the_bridge_is_declared() {
    let document = document();
    let declared = declared_names(&document);
    let served = served();
    assert_eq!(undeclared(&served, &declared), Vec::<&str>::new());
}

#[test]
fn the_coverage_check_names_a_method_left_out() {
    let document = document();
    let mut declared = declared_names(&document);
    let served = served();
    declared.remove("tasks.addNote");
    assert_eq!(undeclared(&served, &declared), ["tasks.addNote"]);
}

#[test]
fn eight_methods_of_the_tasks_area_are_declared() {
    let document = document();
    let tasks: BTreeSet<&str> = out(&document)
        .into_iter()
        .map(|one| one["name"].as_str().unwrap())
        .filter(|name| name.starts_with("tasks."))
        .collect();
    let expected = BTreeSet::from([
        "tasks.addNote",
        "tasks.create",
        "tasks.get",
        "tasks.list",
        "tasks.listLists",
        "tasks.listNotes",
        "tasks.listRecords",
        "tasks.search",
    ]);
    assert_eq!(tasks, expected);
}

#[test]
fn only_these_calls_ask_for_two_permissions_at_once() {
    let document = document();
    for method in document["methods"].as_array().unwrap() {
        let name = method["name"].as_str().unwrap();
        let asked = &method["x-tisty-permissions"];
        let ids: Vec<&str> = asked["of"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["id"].as_str().unwrap())
            .collect();
        match name {
            "tasks.listNotes" | "tasks.listRecords" => {
                assert_eq!(ids, ["tasks.journal", "tasks.read"], "{name}");
                assert_eq!(asked["needs"], "all", "{name}");
            }
            "agents.listSessions" => {
                assert_eq!(ids, ["agents.sessions", "tasks.read"], "{name}");
                assert_eq!(asked["needs"], "all", "{name}");
            }
            "agents.openImport" => assert_eq!(ids, ["agents.import"]),
            _ if name.starts_with("agents.") => {
                assert_eq!(ids.len(), 2, "{name}");
                assert_eq!(ids[1], "docs.read", "{name}");
                assert_eq!(asked["needs"], "all", "{name}");
            }
            "card.copyPath" => {
                assert_eq!(ids, ["ui.cards", "ui.copy"], "{name}");
                assert_eq!(asked["needs"], "all", "{name}");
            }
            "places.changed" => {
                assert_eq!(ids, ["files.hear", "files.read"], "{name}");
                assert_eq!(asked["needs"], "all", "{name}");
            }
            _ => assert!(ids.len() <= 1 || asked["needs"] == "any", "{name}"),
        }
    }
}

#[test]
fn what_tisty_tells_a_plugin_is_open_to_more_fields_and_what_a_plugin_sends_is_not() {
    let document = document();
    let schemas = document["components"]["schemas"].as_object().unwrap();
    for method in document["methods"].as_array().unwrap() {
        let args = method["x-tisty-args"]["$ref"].as_str().unwrap();
        let one = &schemas[args.rsplit('/').next().unwrap()];
        let told = method["x-implemented-by"][0] == "plugin";
        let closed = serde_json::to_string(one)
            .unwrap()
            .contains("\"additionalProperties\":false");
        assert!(!(told && closed), "{}", method["name"]);
        if !told {
            assert!(closed, "{}", method["name"]);
        }
    }
    for name in ["Hues", "Theme"] {
        assert_eq!(schemas[name].get("additionalProperties"), None, "{name}");
    }
}

#[test]
fn what_reads_a_document_one_way_or_another_asks_for_a_second_permission_too() {
    let document = document();
    let methods = document["methods"].as_array().unwrap();
    let ids = |of: &Value| -> Vec<String> {
        let all = of.as_array().unwrap().iter();
        all.map(|one| one["id"].as_str().unwrap().to_owned())
            .collect()
    };
    for method in methods {
        let asked = &method["x-tisty-permissions"];
        let second = match method["name"].as_str().unwrap() {
            "docs.listBlocks" => Some("ui.blocks"),
            "docs.openLink" => Some("ui.open"),
            _ => None,
        };
        if let Some(second) = second {
            assert_eq!(asked["needs"], "any");
            assert_eq!(ids(&asked["of"]), ["docs.read", "docs.private"]);
            assert_eq!(ids(&asked["also"]), [second]);
        } else {
            assert_eq!(asked.get("also"), None, "{}", method["name"]);
        }
    }
}

#[test]
fn every_declared_method_is_known_to_the_bridge() {
    let document = document();
    let names = declared_names(&document);
    assert!(!names.is_empty());
    for name in names {
        let known = bridged(name).is_some()
            || WINDOW_METHODS.iter().any(|(one, _)| *one == name)
            || PLUGIN_METHODS.iter().any(|(one, _)| *one == name)
            || FREE.contains(&name);
        assert!(known, "{name}");
    }
}

#[test]
fn the_permission_and_risk_told_match_the_bridge_and_the_table() {
    let document = document();
    for method in document["methods"].as_array().unwrap() {
        let name = method["name"].as_str().unwrap();
        let told = &method["x-tisty-permissions"];
        let asked = match bridged(name) {
            Some(known) if known.is_free() => None,
            Some(known) => Some(known.permission()),
            None => {
                WINDOW_METHODS
                    .iter()
                    .map(|(one, id)| (*one, Some(*id)))
                    .chain(PLUGIN_METHODS.iter().copied())
                    .chain(FREE.iter().map(|one| (*one, None)))
                    .find(|(one, _)| *one == name)
                    .unwrap()
                    .1
            }
        };
        let Some(id) = asked else {
            assert_eq!(told["of"], json!([]), "{name}");
            continue;
        };
        let rule = rule_of(id).unwrap();
        let beside = bridged(name).map_or(&[][..], Method::beside);
        let either = EITHER.iter().find(|(one, _)| *one == name);
        let others: Vec<&str> = either
            .map_or(&[][..], |(_, others)| others)
            .iter()
            .chain(beside)
            .copied()
            .collect();
        assert_eq!(
            told["needs"],
            if others.is_empty() { "all" } else { "any" },
            "{name}"
        );
        for (at, other) in others.iter().enumerate() {
            assert_eq!(told["of"][at + 1]["id"], *other, "{name}");
        }
        assert_eq!(told["of"][0]["id"], id);
        assert_eq!(told["of"][0]["risk"], rule.class.name());
    }
}

#[test]
fn every_published_number_of_a_refusal_is_distinct() {
    let numbers: BTreeSet<i32> = Refused::ALL.iter().map(|one| one.number()).collect();
    assert_eq!(numbers.len(), Refused::ALL.len());
}

#[test]
fn every_published_word_of_a_refusal_is_distinct() {
    let words: BTreeSet<&str> = Refused::ALL.iter().map(|one| one.word()).collect();
    assert_eq!(words.len(), Refused::ALL.len());
}

#[test]
fn every_published_word_keeps_its_number() {
    let pinned = BTreeMap::from([
        ("unknown", -32601),
        ("invalid", -32602),
        ("failed", -32603),
        ("denied", 1),
        ("busy", 2),
        ("timeout", 3),
        ("stopped", 4),
        ("agents-off", 5),
        ("full", 6),
        ("unapproved", 7),
        ("missing", 8),
        ("too-big", 9),
        ("unfit", 10),
        ("changed", 11),
        ("unreadable", -32700),
        ("malformed", -32600),
        ("locked", 12),
        ("behind", 13),
        ("barred", 14),
        ("absent", 15),
        ("not-running", 16),
        #[cfg(tisty_flag = "plugin_api_next")]
        ("off", 17),
        #[cfg(tisty_flag = "plugin_api_next")]
        ("declined", 18),
    ]);
    let document = document();
    let published: BTreeMap<&str, i64> = document["components"]["errors"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(word, said)| (word.as_str(), said["code"].as_i64().unwrap()))
        .collect();
    assert_eq!(published, pinned);
}

#[test]
fn cancelled_is_never_published() {
    let document = document();
    assert!(Refused::ALL.iter().all(|one| one.word() != "cancelled"));
    let components = &document["components"];
    assert!(components["errors"].get("cancelled").is_none());
    let shapes = components["schemas"]["Refusal"]["oneOf"]
        .as_array()
        .unwrap();
    assert!(shapes.iter().all(|one| one["const"] != "cancelled"));
    assert!(document["x-tisty-errors"].get("cancelled").is_none());
    for method in document["methods"].as_array().unwrap() {
        assert!(method["x-tisty-errors"].get("cancelled").is_none());
        for one in method["errors"].as_array().unwrap() {
            assert_ne!(one["$ref"], "#/components/errors/cancelled");
        }
    }
}

#[test]
fn the_refusal_schema_lists_every_published_word_with_a_description() {
    let document = document();
    let shapes = document["components"]["schemas"]["Refusal"]["oneOf"]
        .as_array()
        .unwrap();
    let words: BTreeSet<&str> = shapes
        .iter()
        .map(|one| one["const"].as_str().unwrap())
        .collect();
    let errors: BTreeSet<&str> = document["components"]["errors"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(words, errors);
    assert_eq!(words.len(), shapes.len());
    for one in shapes {
        let said = one["description"].as_str().unwrap();
        assert!(!said.trim().is_empty(), "{one}");
    }
}

#[derive(JsonSchema)]
#[allow(dead_code)]
#[schemars(description = "What came with the refusal.")]
struct Extra {
    #[schemars(description = "A thing.")]
    thing: String,
}

#[test]
fn every_refusal_says_itself_an_invalid_one_names_a_field_and_a_lacking_one_what_lacks() {
    let document = document();
    let data = document["x-tisty-error-data"].as_object().unwrap();
    let words: BTreeSet<&str> = data.keys().map(String::as_str).collect();
    assert_eq!(words, Refused::ALL.iter().map(|one| one.word()).collect());
    let named = |schema: &Value| {
        let reference = schema["$ref"].as_str().unwrap();
        let name = reference.strip_prefix("#/components/schemas/").unwrap();
        document["components"]["schemas"][name].clone()
    };
    let own = ["absent", "barred", "busy", "changed", "full", "invalid"];
    for (word, schema) in data {
        let said = match word.as_str() {
            "denied" => &schema["allOf"][1],
            "unfit" => &schema["anyOf"][0]["allOf"][1],
            word if own.contains(&word) => &schema["anyOf"][1],
            _ => schema,
        };
        assert_eq!(named(said)["properties"]["said"]["type"], "string");
        assert_eq!(named(said)["required"], json!(["said"]), "{word}");
    }
    let shape = |word: &str| named(&data[word]["anyOf"][0]["allOf"][0]);
    let theirs = |word: &str| named(&data[word]["anyOf"][0]);
    assert_eq!(
        named(&data["unfit"]["anyOf"][1])["required"],
        json!(["reason"])
    );
    assert_eq!(shape("unfit")["required"], json!(["cause"]));
    // A denial never comes without what it lacks.
    let denied = named(&data["denied"]["allOf"][0]);
    assert_eq!(denied["required"], json!(["lacks"]));
    assert!(denied["properties"]["lacks"].is_object());
    assert_eq!(shape("invalid")["properties"]["field"]["type"], "string");
    assert_eq!(shape("changed")["properties"]["print"]["type"], "string");
    assert!(shape("barred")["properties"]["lacks"].is_object());
    assert!(theirs("absent")["properties"]["lacks"].is_object());
}

#[test]
fn a_plugin_that_cannot_share_tells_which_limit_and_when_to_try_again() {
    let document = document();
    let data = document["x-tisty-error-data"].as_object().unwrap();
    let shape = |word: &str| {
        let reference = data[word]["anyOf"][0]["$ref"].as_str().unwrap();
        document["components"]["schemas"][reference.rsplit('/').next().unwrap()].clone()
    };
    assert_eq!(shape("full")["required"], json!(["kind"]));
    for word in ["absent", "busy", "full"] {
        assert!(shape(word)["properties"]["untilAt"].is_object(), "{word}");
    }
}

#[test]
fn sharing_is_answered_by_the_plugin_within_a_minute_and_under_one_permission() {
    let document = document();
    for name in ["share.check", "share.create", "share.delete", "share.renew"] {
        let told = method_of(&document, name);
        assert_eq!(told["x-implemented-by"], json!(["plugin"]), "{name}");
        assert_eq!(
            told["x-tisty-permissions"]["of"][0]["id"], "share.provider",
            "{name}"
        );
        assert_eq!(told["x-tisty-limits"]["timeoutMs"], 60_000, "{name}");
        assert!(told["x-tisty-errors"]["absent"].is_string(), "{name}");
    }
}

#[test]
fn events_changed_is_declared_as_answered_by_the_plugin() {
    let told = method_of(&document(), "events.changed");
    assert_eq!(told["x-implemented-by"], json!(["plugin"]));
    assert_eq!(told["x-tisty-permissions"]["of"][0]["id"], "events.hear");
}

fn carried_under(why: Refused, word: &str) {
    let mut made = Made::new(CALLS);
    made.data(why, |generator| generator.subschema_for::<Extra>());
    let document = made.whole().unwrap();
    let data = document["x-tisty-error-data"].as_object().unwrap();
    assert_eq!(data.keys().collect::<Vec<_>>(), [word]);
    let reference = data[word]["$ref"].as_str().unwrap();
    let name = reference.strip_prefix("#/components/schemas/").unwrap();
    assert!(document["components"]["schemas"].get(name).is_some());
}

#[test]
fn data_of_a_refusal_is_published_under_its_word_with_its_schema() {
    carried_under(Refused::Denied, "denied");
}

#[test]
fn data_of_a_cancelled_call_is_published_under_timeout() {
    carried_under(Refused::Cancelled, "timeout");
}

#[test]
fn the_standard_refusals_keep_their_json_rpc_numbers() {
    assert_eq!(Refused::Unknown.number(), -32601);
    assert_eq!(Refused::Invalid.number(), -32602);
    assert_eq!(Refused::Failed.number(), -32603);
}

#[test]
fn a_permission_the_person_did_not_give_is_told_as_denied() {
    let lacks = Lacks {
        by: By::Person,
        permission: "tasks.read",
        ask: Ask::Settings,
    };
    let why = Refused::Lacks(lacks);
    assert_eq!(
        (why.word(), why.number()),
        ("denied", Refused::Denied.number())
    );
}

#[test]
fn the_errors_published_are_the_told_ones_with_their_numbers() {
    let document = document();
    let errors = document["components"]["errors"].as_object().unwrap();
    assert_eq!(errors.len(), Refused::ALL.len());
    for one in Refused::ALL {
        assert_eq!(errors[one.word()]["code"], one.number());
        assert_eq!(errors[one.word()]["message"], one.word());
    }
    for word in document["x-tisty-errors"].as_object().unwrap().keys() {
        assert!(errors.contains_key(word), "{word}");
    }
    for method in document["methods"].as_array().unwrap() {
        for one in method["errors"].as_array().unwrap() {
            let reference = one["$ref"].as_str().unwrap();
            let word = reference.strip_prefix("#/components/errors/").unwrap();
            assert!(errors.contains_key(word), "{word}");
        }
    }
}

#[test]
fn every_param_has_a_description_and_the_required_ones_come_first() {
    let bare = [
        "agents.addLead",
        "agents.check",
        "agents.getReaders",
        "agents.getWaiting",
        "agents.listDrafts",
        "agents.runSync",
        "block.get",
        "clock.list",
        "docs.listFolders",
        "linked.list",
        "permissions.changed",
        "ping",
        "places.list",
        "platform.listWsl",
        "settings.changed",
        "settings.get",
        "store.list",
        "sync.check",
        "sync.run",
        "talks.check",
        "tasks.listLists",
        "ui.leave",
    ];
    let document = document();
    for method in document["methods"].as_array().unwrap() {
        let params = method["params"].as_array().unwrap();
        let name = method["name"].as_str().unwrap();
        let grown = crate::api::NEXT && name == "store.list";
        assert_eq!(params.is_empty(), bare.contains(&name) && !grown, "{name}");
        let mut optional_seen = false;
        for param in params {
            let said = param["description"].as_str().unwrap();
            assert!(!said.trim().is_empty());
            let required = param["required"].as_bool().unwrap();
            assert!(!(optional_seen && required), "{}", method["name"]);
            optional_seen |= !required;
        }
    }
}

#[test]
fn the_title_of_a_task_is_required_and_listed_first() {
    let task = method_of(&document(), "tasks.create");
    assert_eq!(task["params"][0]["name"], "title");
    assert_eq!(task["params"][0]["required"], true);
    assert_eq!(task["params"][1]["required"], false);
}

#[test]
fn opening_is_told_with_its_kind_required_and_named_the_same_for_all() {
    let document = document();
    let mut params: Vec<(String, bool)> = method_of(&document, "ui.open")["params"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["name"].as_str().unwrap().to_owned(),
                one["required"].as_bool().unwrap(),
            )
        })
        .collect();
    // Their order is that of serde_json's maps, which another crate built along may change.
    params.sort();
    let told = |name: &str, required| (name.to_owned(), required);

    assert_eq!(
        params,
        [
            #[cfg(tisty_flag = "plugin_api_next")]
            told("beside", false),
            told("id", false),
            told("inFolder", false),
            told("kind", true),
            told("section", false),
        ]
    );
}

#[test]
fn copying_is_told_with_four_params_none_required_under_its_permission_and_limit() {
    let document = document();
    let copy = method_of(&document, "ui.copy");
    let params = copy["params"].as_array().unwrap();
    let names: Vec<&str> = params
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();

    assert_eq!(names, ["task", "doc", "text", "png"]);
    assert!(params.iter().all(|one| one["required"] == false));
    assert_eq!(params[2]["schema"]["maxLength"], 900_000);
    assert_eq!(params[3]["schema"]["maxLength"], 900_000);
    assert_eq!(copy["x-tisty-permissions"]["of"][0]["id"], "ui.copy");
    assert_eq!(copy["x-tisty-permissions"]["of"][0]["risk"], "medium");
    assert_eq!(copy["x-tisty-limits"]["textCharacters"], 900_000);
    assert!(copy["x-tisty-limits"].get("runningAtOnce").is_none());
}

#[test]
fn saving_a_file_is_told_with_its_kind_required_and_its_name_optional() {
    let document = document();
    let save = method_of(&document, "ui.save");
    let params: Vec<(&str, bool)> = save["params"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["name"].as_str().unwrap(),
                one["required"].as_bool().unwrap(),
            )
        })
        .collect();

    #[cfg(not(tisty_flag = "plugin_api_next"))]
    assert_eq!(params, [("kind", true), ("text", true), ("name", false)]);
    #[cfg(tisty_flag = "plugin_api_next")]
    {
        assert_eq!(
            BTreeMap::from_iter(params),
            BTreeMap::from([
                ("bytes", false),
                ("kind", true),
                ("name", false),
                ("table", false),
                ("text", false),
            ])
        );
        assert_eq!(save["x-tisty-limits"]["bytesCharacters"], 900_000);
        assert_eq!(save["x-tisty-limits"]["tableCharacters"], 900_000);
    }
    assert_eq!(save["x-tisty-permissions"]["of"][0]["id"], "ui.save");
    assert_eq!(save["x-tisty-permissions"]["of"][0]["risk"], "medium");
    assert_eq!(save["x-tisty-limits"]["textCharacters"], 900_000);
    assert!(save["x-tisty-limits"].get("runningAtOnce").is_none());
}

#[test]
fn an_optional_argument_is_not_nullable_but_a_nullable_answer_field_is() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    let list = &schemas["TasksCreateArgs"]["properties"]["list"];
    assert!(!list.to_string().contains("null"), "{list}");
    assert!(list.get("default").is_none());
    let title = &schemas["DocCard"]["properties"]["title"];
    assert!(title.to_string().contains("null"), "{title}");
}

#[test]
fn what_asks_the_person_tells_no_wait_and_says_so() {
    let document = document();
    let asks: Vec<Value> = out(&document)
        .into_iter()
        .filter(|one| one["x-tisty-asks-the-person"] == true)
        .inspect(|one| assert!(one["x-tisty-limits"].get("timeoutMs").is_none(), "{one}"))
        .map(|one| one["name"].clone())
        .collect();
    assert_eq!(
        asks,
        [
            "agents.addLead",
            "agents.copyRule",
            "agents.createHook",
            "agents.createRule",
            "agents.createSkill",
            "agents.keep",
            "agents.moveSkill",
            "agents.resolveShort",
            "agents.openImport",
            "agents.resolveDraft",
            "agents.resolveChange",
            "agents.runHook",
            "agents.runSync",
            "agents.setHere",
            "agents.setHeader",
            "agents.setHook",
            "agents.setHookEntry",
            "agents.setMeterMark",
            "agents.setSync",
            "docs.deleteEntry",
            "linked.ask",
            "linked.propose",
            "linked.resolve",
            "permissions.ask",
            "processes.run",
            "ui.save",
        ]
    );
}

#[test]
fn a_method_with_an_empty_text_is_an_error() {
    assert!(Made::new(CALLS).method::<NoSummary>().is_err());
    assert!(Made::new(CALLS).method::<NoRefusalText>().is_err());
}

#[test]
fn a_method_without_an_example_is_an_error() {
    let why = Made::new(CALLS).method::<NoExample>().unwrap_err();
    assert!(why.contains("no example"), "{why}");
}

#[test]
fn a_method_whose_example_its_own_arguments_refuse_is_an_error() {
    let why = Made::new(CALLS).method::<BadExample>().unwrap_err();
    assert!(why.contains("refuses its example"), "{why}");
}

#[test]
fn a_well_told_fake_method_is_accepted() {
    let mut made = Made::new(CALLS);
    made.method::<Fine>().unwrap();
    assert_eq!(made.methods.len(), 1);
}

#[test]
fn the_limits_name_the_wait_and_the_concurrency_of_a_tisty_method_only() {
    let document = document();
    for (name, waits) in [
        ("docs.get", json!(LONGEST_WAIT_MS)),
        ("tasks.create", json!(null)),
        ("docs.draw", json!(DRAWN_WITHIN_MS)),
        #[cfg(tisty_flag = "plugin_api_next")]
        ("texts.draw", json!(DRAWN_WITHIN_MS)),
    ] {
        let limits = &method_of(&document, name)["x-tisty-limits"];
        assert_eq!(limits["timeoutMs"], waits, "{name}");
        assert_eq!(limits["runningAtOnce"], MOST_RUNNING_EACH);
    }
    let window = &method_of(&document, "ui.open")["x-tisty-limits"];
    assert_eq!(window["timeoutMs"], LONGEST_WAIT_MS);
    assert!(window.get("runningAtOnce").is_none());
}

#[test]
fn each_method_of_a_block_is_declared_under_its_permission() {
    let document = document();
    for (name, permission) in [
        ("block.changed", "ui.blocks"),
        ("block.decided", "ui.blocks"),
        ("block.draw", "ui.blocks"),
        ("block.get", "ui.blocks"),
        ("block.hold", "ui.blocks"),
        ("block.open", "ui.blocks"),
        ("block.propose", "ui.blocks"),
        ("block.resize", "ui.blocks"),
        ("block.setDrawing", "ui.blocks"),
        ("block.update", "blocks.write"),
    ] {
        let told = method_of(&document, name);
        assert_eq!(
            told["x-tisty-permissions"]["of"][0]["id"], permission,
            "{name}"
        );
    }
}

#[test]
fn the_arguments_of_a_block_say_which_are_needed_and_what_they_take() {
    let document = document();
    for (name, param) in [
        ("block.setDrawing", "svg"),
        ("block.hold", "source"),
        ("block.update", "source"),
        ("block.propose", "source"),
    ] {
        let told = method_of(&document, name);
        assert_eq!(told["params"][0]["name"], param, "{name}");
        assert_eq!(told["params"][0]["required"], true, "{name}");
    }
    let clicks = &method_of(&document, "block.open")["params"][0];
    assert_eq!(clicks["name"], "clicks");
    assert_eq!(clicks["required"], false);
    assert_eq!(clicks["schema"]["minimum"], 1);
    assert_eq!(clicks["schema"]["maximum"], 2);
    assert!(
        method_of(&document, "block.get")["params"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn whatever_opens_the_files_outside_opens_asking_for_them_and_looking_at_them() {
    let document = document();
    let opens: BTreeSet<&str> = crate::bridge::LINKED.iter().copied().collect();
    for name in ["linked.ask", "linked.check"] {
        let told = method_of(&document, name);
        let of = told["x-tisty-permissions"]["of"].as_array().unwrap();
        let ids: BTreeSet<&str> = of.iter().map(|one| one["id"].as_str().unwrap()).collect();
        assert_eq!(ids, opens, "{name}");
    }
}

#[test]
fn a_sheet_is_told_every_field_even_one_that_is_null() {
    let document = document();
    let told = &document["components"]["schemas"]["SheetChangedArgs"];
    let required: BTreeSet<&str> = told["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one.as_str().unwrap())
        .collect();

    assert_eq!(
        required,
        BTreeSet::from(["doc", "pageOfTitle", "title", "today", "writable"])
    );
    for name in ["pageOfTitle", "title"] {
        let one = told["properties"][name].to_string();
        assert!(one.contains("null"), "{name}: {one}");
    }
}

#[test]
fn asking_for_a_permission_takes_none_and_says_what_still_lacks() {
    let document = document();
    for name in ["permissions.ask", "permissions.check"] {
        let told = method_of(&document, name);
        assert_eq!(told["x-tisty-permissions"]["of"], json!([]), "{name}");
        assert!(told["x-tisty-errors"]["unknown"].is_string(), "{name}");
    }
    let lacks = &document["components"]["schemas"]["Lacking"]["properties"]["lacks"];
    assert!(lacks.to_string().contains("null"), "{lacks}");
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn whether_assistants_are_let_in_says_which_permissions_tell_it() {
    use crate::bridge::KNOWS_OF_ASSISTANTS;
    let document = document();
    let told = &document["components"]["schemas"]["Lacking"]["properties"]["assistants"];
    let said = told["description"].as_str().unwrap();
    for one in KNOWS_OF_ASSISTANTS {
        assert!(crate::permission::rule_of(one).is_some(), "{one}");
        assert!(said.contains(one), "{one}: {said}");
    }
    assert_eq!(told["x-tisty-since"], "1.1");
}

#[test]
fn the_contract_publishes_the_limits_the_window_reads() {
    assert_eq!(
        document()["x-tisty-limits"],
        json!({"messageCharacters": 1_000_000, "messagesASecond": 200, "callsAtOnce": 32})
    );
}

#[test]
fn the_greeting_is_declared_with_every_page_a_plugin_has() {
    let document = document();
    assert_eq!(
        document["x-tisty-hello"]["$ref"],
        "#/components/schemas/Hello"
    );
    let schemas = &document["components"]["schemas"];
    assert_eq!(
        schemas["Hello"]["required"],
        json!(["kind", "api", "page", "permissions", "look"])
    );
    let pages: Vec<&str> = schemas["PageKind"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["const"].as_str().unwrap())
        .collect();
    assert_eq!(
        pages,
        [
            "main",
            "view",
            "block",
            "block-window",
            "block-picture",
            "sheet",
            "card",
            "folder"
        ]
    );
}

#[test]
fn the_contract_says_an_answer_may_grow() {
    let document = document();
    let said = document["info"]["description"].as_str().unwrap();
    assert!(
        said.contains("may bring more in a later version of the same major number"),
        "{said}"
    );
    assert!(said.contains("Read what you know and leave the rest."));
}

const GONE: &[Going] = &[Going {
    name: "docs.list",
    since: "1.1",
    instead: "docs.search",
}];

#[test]
fn a_call_that_goes_away_says_since_when_and_what_to_use() {
    let document = made(GONE).unwrap();

    let gone = method_of(&document, "docs.list");
    assert_eq!(gone["deprecated"], true);
    assert_eq!(
        gone["x-tisty-deprecated"],
        json!({ "since": "1.1", "instead": "docs.search" })
    );
    assert!(method_of(&document, "docs.get").get("deprecated").is_none());
    assert_eq!(way_out("it", &document), Ok(()));
}

#[test]
fn what_goes_away_with_nothing_to_use_instead_stops_the_contract() {
    for said in [
        json!({ "properties": { "folder": { "type": "string", "deprecated": true } } }),
        json!([{ "deprecated": true, "x-tisty-deprecated": { "since": "1.1" } }]),
    ] {
        assert!(way_out("it", &said).is_err(), "{said}");
    }
}

#[test]
fn every_call_said_to_go_away_is_a_call_and_so_is_none_twice() {
    let document = document();
    let mut seen = BTreeSet::new();
    for one in CALLS {
        method_of(&document, one.name);
        assert!(seen.insert(one.name), "{}", one.name);
    }
}

#[test]
fn a_limit_on_how_often_is_told_as_calls_in_a_while_and_how_long_that_is() {
    let document = document();
    let text = document.to_string();

    assert!(!text.contains("callsEvery10Seconds") && !text.contains("callsASecond"));
    for one in document["methods"].as_array().unwrap() {
        let limits = &one["x-tisty-limits"];
        assert_eq!(
            limits.get("callsInAWhile").is_some(),
            limits.get("whileMs").is_some(),
            "{}",
            one["name"]
        );
    }
}

#[test]
fn what_a_card_points_at_is_needed_and_rows_above_it_may_be_left_out() {
    let document = document();
    let needed = |schema: &str| {
        document["components"]["schemas"][schema]["required"]
            .as_array()
            .unwrap()
            .clone()
    };

    for args in ["CardOpenMenuArgs", "CardCopyPathArgs"] {
        assert!(needed(args).contains(&json!("kind")), "{args}");
    }
    assert!(!needed("CardChangedArgs").contains(&json!("rowsAbove")));
}

#[test]
fn the_contract_says_the_newest_version_tisty_serves() {
    let said = document()["info"]["version"].as_str().unwrap().to_owned();
    assert_eq!(crate::api::served(&said), Ok(crate::api::newest()));
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_call_that_only_reads_never_says_it_may_be_busy() {
    use crate::family::{Does, door};
    let document = document();
    let methods = document["methods"].as_array().unwrap().iter();
    let reads = |name: &str| {
        door(name).is_some_and(|one| one.does == Does::Reads)
            || crate::watching::may_be_watched(name)
    };
    let busy = json!({ "$ref": "#/components/errors/busy" });
    let (mut read, mut told) = (0, Vec::new());
    for one in methods {
        let name = one["name"].as_str().unwrap();
        if reads(name) {
            read += 1;
            if one["errors"].as_array().unwrap().contains(&busy) {
                told.push(name);
            }
        }
    }
    assert!(read > 0);
    assert!(told.is_empty(), "{told:?}");
}

/// Where one of several is asked for and some of them look like a thing, and why it is not one.
#[cfg(tisty_flag = "plugin_api_next")]
const NOT_A_THING: &[(&str, &str)] = &[
    (
        "DraftFor",
        "The document an entry goes to, beside the thing itself under of.",
    ),
    (
        "UiCopyArgs",
        "It came with 1.0, before there was one type for a thing.",
    ),
];

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn whatever_takes_one_of_several_kinds_of_thing_takes_the_same_type() {
    fn keys(of: &Value) -> BTreeSet<&str> {
        let all = of["properties"].as_object();
        all.map(|all| all.keys().map(String::as_str).collect())
            .unwrap_or_default()
    }
    fn needed(of: &Value) -> BTreeSet<&str> {
        let all = of["required"].as_array();
        all.map(|all| all.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    }
    fn any_like(of: &Value, things: &[Value]) -> bool {
        let like = |one: &Value| {
            let mut things = things.iter();
            things.any(|it| needed(it).is_subset(&needed(one)) && keys(one).is_subset(&keys(it)))
        };
        let either = ["anyOf", "oneOf"]
            .iter()
            .filter_map(|key| of[*key].as_array());
        let inside: Vec<&Value> = match of {
            Value::Object(all) => all.values().collect(),
            Value::Array(all) => all.iter().collect(),
            _ => Vec::new(),
        };
        either.flatten().any(like) || inside.into_iter().any(|one| any_like(one, things))
    }
    let document = document();
    let schemas = document["components"]["schemas"].as_object().unwrap();
    let things = schemas["Thing"]["anyOf"].as_array().unwrap();
    let others = schemas.iter().filter(|(name, _)| *name != "Thing");
    let found: Vec<&str> = others
        .filter(|(_, one)| any_like(one, things))
        .map(|(name, _)| name.as_str())
        .collect();
    let known: Vec<&str> = NOT_A_THING.iter().map(|(name, _)| *name).collect();
    assert_eq!(found, known);
}
