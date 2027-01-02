use super::*;

const PDF: &str = "---\nagent: claude/skill/pdf/SKILL.md\n---\n---\nname: pdf\ndescription: Reads PDF files\n---\nOpen it first.\n";
const MORE: &str = "---\nagent: claude/skill/pdf/more.md\n---\nMore.\n";

fn items(texts: &[&str]) -> Value {
    let each: Vec<Value> = texts.iter().map(|text| json!({ "text": text })).collect();
    json!({ "items": each })
}

fn named(name: &str) -> String {
    VOICE.replace("voice.md", name)
}

impl Lab {
    fn makes_all(&self, texts: &[&str]) -> Result<Value, Refused> {
        self.asks(Method::DocsCreate, items(texts))
    }

    fn many_docs(&self) -> usize {
        held(&self.lent.session).state.docs.len()
    }
}

#[test]
fn several_are_read_whole_each_and_one_yes_makes_them_in_their_order() {
    let mut room = rules_room();
    room.bring(&[CLAUDE]);
    let lab = adding(room);
    let (before, had) = (lab.all(), lab.many_docs());
    let asked = lab.makes_all(&[VOICE, PDF, MORE]).unwrap();
    assert_eq!(lab.all(), before);
    assert_eq!(
        (&asked["does"], &asked["title"], &asked["rule"]),
        (&json!("founds"), &Value::Null, &Value::Null)
    );
    let docs = asked["docs"].as_array().unwrap();
    assert_eq!(docs.len(), 3);
    for (one, says) in docs
        .iter()
        .zip(["Speak softly.", "Open it first.", "More."])
    {
        assert!(one["lines"].to_string().contains(says), "{one}");
        assert!(one["title"].is_string(), "{one}");
    }

    let done = lab.yes(&asked).unwrap();
    assert_eq!((done.id, done.print), (None, None));
    assert!(done.left.is_empty(), "{:?}", done.left);
    assert_eq!(lab.many_docs(), had + 3);
    let made: Vec<String> = done.docs.iter().map(|one| lab.body(one)).collect();
    assert_eq!(made, [VOICE, PDF, MORE]);
    for one in &done.docs {
        assert_eq!(lab.seen(one), Some(Seen::Admitted));
    }
    for one in asked["files"].as_array().unwrap() {
        assert!(Path::new(one["at"].as_str().unwrap()).exists(), "{one}");
    }
}

#[test]
fn someone_with_no_agents_gets_one_room_for_all_of_them() {
    let lab = Lab {
        record: adder(),
        lent: lend(room()),
    };
    let here = |name: &str| brought_here(&format!("rule/{name}.md"));
    let asked = lab
        .makes_all(&[&here("a"), &here("b"), &named("c.md")])
        .unwrap();
    let done = lab.yes(&asked).unwrap();
    assert_eq!(done.docs.len(), 3);
    let now = held(&lab.lent.session);
    let mut names: Vec<&str> = now
        .state
        .folders
        .values()
        .map(|one| one.name.as_str())
        .collect();
    let all = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all, "{names:?}");
}

fn brought_here(address: &str) -> String {
    format!("---\nagent: [claude/{address}, on-{{computer}}]\n---\nSpeak.\n")
}

#[test]
fn one_that_cannot_be_made_stops_them_all() {
    let mut room = rules_room();
    applied(&mut room, "held.md", "Spanish.\n");
    let lab = adding(room);
    let before = lab.all();
    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let secret = format!("{}{key}\n", named("key.md"));
    for (texts, why) in [
        ([VOICE, VOICE], "the same place twice"),
        ([VOICE, &named("held.md")], "a place another document has"),
        ([MORE, PDF], "a file of a skill before the skill"),
        ([VOICE, &secret], "a secret"),
        ([VOICE, "# Plain\n"], "one that is for no assistant"),
    ] {
        assert_eq!(lab.makes_all(&texts), Err(Refused::Unfit), "{why}");
    }
    assert_eq!(lab.all(), before);
}

#[test]
fn two_that_go_in_one_file_by_two_names_are_never_made_together() {
    let lab = adding(rules_room());
    let other = "---\nagent: claude/rule/rules/voice.md\n---\nSpeak loudly.\n";
    let before = lab.all();
    for leaves in [false, true] {
        let mut args = items(&[VOICE, other]);
        args["leaveTaken"] = json!(leaves);
        let asked = lab.asks(Method::DocsCreate, args);
        assert_eq!(asked, Err(Refused::Unfit), "{leaves}");
    }
    assert_eq!(lab.all(), before);
}

#[test]
fn what_is_odd_of_several_is_said_beside_each() {
    let lab = adding(room());
    let memory = brought_here("memory/projects/C--code/memory/MEMORY.md");
    let at = lab.at(".claude/projects/C--code/memory/MEMORY.md");
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, "Speak.\n").unwrap();
    let asked = lab
        .makes_all(&[&brought_here("rule/a.md"), &memory])
        .unwrap();
    assert_eq!(
        (
            &asked["odd"],
            &asked["docs"][0]["odd"],
            &asked["docs"][1]["odd"]
        ),
        (&Value::Null, &Value::Null, &json!(["memory"]))
    );
}

#[test]
fn a_list_of_one_is_asked_as_that_one_and_told_as_a_list() {
    let lab = adding(rules_room());
    let asked = lab.makes_all(&[VOICE]).unwrap();
    assert!(
        asked["rule"].is_object() && asked["title"].is_string(),
        "{asked}"
    );
    let done = lab.yes(&asked).unwrap();
    assert_eq!(done.docs, [done.id.unwrap()]);
}

#[test]
fn trying_several_tells_every_place_and_only_what_the_call_itself_says_twice() {
    let mut room = rules_room();
    applied(&mut room, "held.md", "Spanish.\n");
    let lab = adding(room);
    let tries = |texts: &[&str]| {
        let mut args = items(texts);
        args["try"] = json!(true);
        lab.tries_new(args)
    };
    let alone = tries(&[VOICE]).unwrap();
    let both = tries(&[VOICE, &named("held.md")]).unwrap();
    assert_eq!(both.len(), alone.len() * 2);
    assert!(alone.iter().all(|one| both.contains(one)));
    assert_eq!(tries(&[VOICE, VOICE]), Err(Refused::Unfit));
}
