use super::*;

const SKILL: &str = "pdf/SKILL.md";
const WORDS: &str =
    "---\nname: pdf\ndescription: Reads PDF files\nlicense: MIT\n---\nOpen it first.\n";

fn skill_that_says(words: &str) -> (Room, String) {
    let mut room = room();
    room.bring(&[CLAUDE]);
    let file = doc_here(&mut room, "claude", Kind::Skill, SKILL, words);
    round(&room);
    (room, file)
}

fn guard() -> (Room, String) {
    let was = Trigger {
        event: Event::BeforeTool,
        tools: Tools::Shell,
        timeout: 20,
        agents: vec!["claude-code".to_owned()],
    };
    let mut room = rules_room();
    let file = made(&mut room, "style.md", "Spanish.\n");
    let body = hook_doc("guard.sh", None, &was, "exit 2\n").unwrap();
    rewritten(&mut room.session, &file, &body).unwrap();
    (room, file)
}

impl Lab {
    fn header(&self, file: &str, mut asked: Value) -> Result<Value, Refused> {
        asked["id"] = json!(file);
        if asked["print"].is_null() {
            asked["print"] = json!(docs::print_of_text(&self.body(file)));
        }
        self.asks(Method::AgentsSetHeader, asked)
    }

    fn with_hooks(mut self) -> Self {
        let hooks = grant("agents.hooks", Reach::Everything);
        self.record.granted.push(hooks);
        self
    }
}

#[test]
fn a_skill_is_told_anew_with_the_yes_alone_in_its_document_and_its_files() {
    let (room, file) = skill_that_says(WORDS);
    let lab = lab("heads", room);
    let before = lab.all();
    let asked = lab
        .header(&file, json!({ "about": "Reads PDFs: all of them" }))
        .unwrap();
    assert_eq!(lab.all(), before);
    assert_eq!(asked["does"], "heads");
    assert_eq!(asked["title"], "pdf");
    let moved: Vec<&Value> = asked["rule"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line["side"] != "same")
        .map(|line| &line["text"])
        .collect();
    assert_eq!(
        moved,
        [
            "description: Reads PDF files",
            "description: 'Reads PDFs: all of them'"
        ]
    );
    assert_eq!(asked["files"].as_array().unwrap().len(), 1);

    let was = lab.body(&file);
    assert_eq!(lab.yes(&asked), Ok(Written::default()));
    let words = WORDS.replace("Reads PDF files", "'Reads PDFs: all of them'");
    assert_eq!(lab.body(&file), was.replace(WORDS, &words));
    let on_disk = std::fs::read_to_string(lab.at(".claude/skills/pdf/SKILL.md")).unwrap();
    assert_eq!(on_disk, words);
}

#[test]
fn a_skill_too_long_to_compare_still_shows_the_line_that_changes() {
    let words = format!("{WORDS}{}", "Another line of the skill.\n".repeat(12_000));
    let (room, file) = skill_that_says(&words);
    let lab = lab("long-header", room);
    let asked = lab.header(&file, json!({ "about": "Reads PDFs" })).unwrap();
    let rule = &asked["rule"];
    assert_eq!(rule["whole"], Value::Null);
    let lines = rule["lines"].as_array().unwrap();
    assert!(lines.contains(&json!({ "side": "file", "text": "description: Reads PDFs" })));
    assert!(!rule.to_string().contains("Another line"));
}

#[test]
fn a_broken_header_is_written_again_and_what_it_lacks_has_to_be_told() {
    let (room, file) = skill_that_says("Open it first.\n");
    let lab = lab("mends", room);
    assert_eq!(
        lab.header(&file, json!({ "name": "pdf" })),
        Err(Refused::Invalid)
    );
    let asked = lab
        .header(&file, json!({ "name": "pdf", "about": "Reads PDF files" }))
        .unwrap();
    lab.yes(&asked).unwrap();
    assert!(
        lab.body(&file)
            .ends_with("---\nname: pdf\ndescription: Reads PDF files\n---\nOpen it first.\n")
    );
}

#[test]
fn a_hook_runs_at_another_moment_and_no_file_changes() {
    let (room, file) = guard();
    let lab = lab("retimes", room).with_hooks();
    let was = lab.body(&file);
    let home = lab.home();
    let asked = lab
        .header(
            &file,
            json!({ "event": "stop", "timeoutSeconds": 30, "agents": ["claude-code", "codex"] }),
        )
        .unwrap();
    assert_eq!(asked["does"], "retimes");
    assert_eq!(asked["files"], json!([]));
    assert!(!asked.to_string().contains("exit 2"));

    lab.yes(&asked).unwrap();
    assert_eq!(lab.home(), home);
    let now = lab.body(&file);
    let trigger = Card::of(&now).unwrap().trigger.unwrap();
    assert_eq!(trigger.event, Event::Stop);
    assert_eq!(trigger.tools, Tools::Any);
    assert_eq!(trigger.timeout, 30);
    assert_eq!(trigger.agents, ["claude-code", "codex"]);
    assert!(was.ends_with("exit 2\n```\n") && now.ends_with("exit 2\n```\n"));
}

#[test]
fn when_a_hook_runs_needs_the_permission_over_hooks_until_the_yes() {
    let (room, file) = guard();
    let lab = lab("no-hooks", room);
    assert_eq!(
        lab.header(&file, json!({ "event": "stop" })),
        Err(Refused::Denied)
    );

    let mut lab = lab.with_hooks();
    let asked = lab.header(&file, json!({ "event": "stop" })).unwrap();
    lab.record.granted.retain(|one| one.id != "agents.hooks");
    assert!(lab.yes(&asked).is_err());
    assert!(lab.body(&file).contains("hook-event: before-tool"));
}

#[test]
fn what_does_not_fit_the_document_is_refused() {
    let (room, file) = skill_that_says(WORDS);
    let of_a_skill = lab("unfit-skill", room).with_hooks();
    let long = "a".repeat(2_001);
    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    for (asked, why) in [
        (json!({}), Refused::Invalid),
        (json!({ "event": "stop" }), Refused::Invalid),
        (json!({ "name": "PDF" }), Refused::Invalid),
        (json!({ "about": " " }), Refused::Invalid),
        (json!({ "about": long }), Refused::Invalid),
        (json!({ "name": "tisty-pdf" }), Refused::Unfit),
        (json!({ "name": "other", "print": "old" }), Refused::Changed),
        (json!({ "about": format!("API_KEY={key}") }), Refused::Unfit),
    ] {
        assert_eq!(of_a_skill.header(&file, asked.clone()), Err(why), "{asked}");
    }
    let same = json!({ "name": "pdf", "about": "Reads PDF files" });
    assert_eq!(
        of_a_skill.header(&file, same).unwrap(),
        json!({ "kind": "settled" })
    );
    unapproved_in(&held(&of_a_skill.lent.session), &file);
    assert_eq!(
        of_a_skill.header(&file, json!({ "name": "other" })),
        Err(Refused::Unfit)
    );

    let (room, file) = guard();
    let of_a_hook = lab("unfit-hook", room).with_hooks();
    for asked in [
        json!({ "name": "guard" }),
        json!({ "event": "stop", "tools": "shell" }),
        json!({ "timeoutSeconds": 0 }),
        json!({ "agents": [] }),
        json!({ "agents": ["nobody"] }),
    ] {
        assert_eq!(
            of_a_hook.header(&file, asked.clone()),
            Err(Refused::Invalid),
            "{asked}"
        );
    }

    let mut room = rules_room();
    let file = made(&mut room, "style.md", "Spanish.\n");
    assert_eq!(
        lab("unfit-rule", room).header(&file, json!({ "name": "style" })),
        Err(Refused::Unfit)
    );
}

#[test]
fn a_locked_document_keeps_its_header() {
    let (mut room, file) = skill_that_says(WORDS);
    let id = doc_of_file(&room, &file);
    room.session.commit(Op::DocLock { id }).unwrap();
    let mut lab = lab("locked-header", room);
    let locked = grant("docs.locked", Reach::Everything);
    lab.record.granted.push(locked);
    assert_eq!(
        lab.header(&file, json!({ "name": "other" })),
        Err(Refused::Locked)
    );
}
