use super::super::worded::{OPENS, sides, told};
use super::*;
use crate::plugins::door::pass::let_in;
use crate::plugins::door::pass::testing::passing;
use tisty_core::api::documents::docs::print_of_text;
use tisty_core::event::FolderAdd;
use tisty_markdown::front;
use tisty_plugin::record::Installed;
use ulid::Ulid;

const SKILL: &str = "pdf/SKILL.md";
const WORDS: &str = "---\nname: pdf\ndescription: Reads PDF files\n---\nOpen it first.\n";

fn method() -> Method {
    Method::named("docs.setFields").unwrap()
}

fn organizer(reach: Reach) -> Installed {
    let mut record = holding(vec![grant(OPENS, reach)]);
    record.id = ulid::Ulid::generate().to_string();
    record.api = "1.1.0".to_owned();
    record
}

fn organizing(room: Room) -> Lab {
    Lab {
        record: organizer(Reach::Root(Root::Agents)),
        lent: lend(room),
    }
}

fn rule_applied() -> (Lab, String) {
    let mut room = rules_room();
    let file = applied(&mut room, "style.md", "Spanish.\n");
    (organizing(room), file)
}

fn skill() -> (Lab, String) {
    let mut room = room();
    room.bring(&[CLAUDE]);
    let file = doc_here(&mut room, "claude", Kind::Skill, SKILL, WORDS);
    round(&room);
    (organizing(room), file)
}

fn fields(file: &str, fields: Value) -> Value {
    json!({ "id": file, "fields": fields })
}

fn words(file: &str, said: Value) -> Value {
    json!({ "id": file, "header": "words", "fields": said })
}

impl Lab {
    fn sets(&self, items: &[Value]) -> Result<Value, Refused> {
        self.asks(method(), json!({ "items": items }))
    }

    /// The print whoever asks goes by, which is that of its words only when it reads them.
    fn goes_by(&self, file: &str) -> String {
        let body = self.body(file);
        let print = passing(&self.record)
            .prints(&held(&self.lent.session), file)
            .told(&body);
        let reads = self.record.granted.iter().any(|one| one.id == "docs.read");
        assert_eq!(print == print_of_text(&body), reads);
        print
    }

    fn plain_doc(&self, body: &str) -> String {
        let mut now = held(&self.lent.session);
        crate::answers::papers::made_with(&mut now, None, None, body)
            .unwrap()
            .id
    }

    fn refuses(&self, item: Value, why: &Refused) {
        let before = self.all();
        assert_eq!(
            self.sets(std::slice::from_ref(&item)).as_ref(),
            Err(why),
            "{item}"
        );
        assert_eq!(self.all(), before, "{item}");
    }

    fn approved(&self, file: &str) -> bool {
        let body = self.body(file);
        crate::answers::agent_rewrite::approved(&held(&self.lent.session), file, &body)
    }
}

#[test]
fn where_a_rule_goes_is_shown_first_and_the_yes_writes_what_it_said() {
    let (lab, file) = rule_applied();
    let before = lab.all();
    let was = lab.body(&file);
    let asked = lab
        .sets(&[fields(&file, json!({ "agent": "global/rule/voice.md" }))])
        .unwrap();

    assert_eq!(lab.all(), before);
    assert_eq!(
        (&asked["does"], &asked["everywhere"]),
        (&json!("words"), &json!(true))
    );
    let shown = asked["docs"][0]["lines"].to_string();
    for line in ["agent: global/rule/style.md", "agent: global/rule/voice.md"] {
        assert!(shown.contains(line), "{shown}");
    }
    assert!(!shown.contains("Spanish"), "{shown}");
    let files = asked["files"].as_array().unwrap();
    assert!(
        files
            .iter()
            .any(|one| one["at"].as_str().unwrap().ends_with("voice.md"))
    );

    let written = lab.yes(&asked).unwrap();
    let now = lab.body(&file);
    assert_eq!(now, was.replacen("style.md\n", "voice.md\n", 1));
    assert_eq!(written.print, Some(lab.goes_by(&file)));
    assert!(written.left.is_empty() && lab.approved(&file));
    for one in files {
        let at = one["at"].as_str().unwrap();
        assert!(
            std::fs::read_to_string(at).unwrap().contains("Spanish.") || at.ends_with("GEMINI.md")
        );
    }
}

#[test]
fn an_address_alone_keeps_the_rest_of_its_line_and_a_list_says_all_of_it() {
    let mut room = rules_room();
    let file = applied(&mut room, "style.md", "Spanish.\r\n");
    let lab = organizing(room);
    assert!(
        lab.body(&file)
            .contains("agent: [global/rule/style.md, crlf]")
    );
    let moves = |said: Value| {
        let asked = lab
            .sets(&[fields(&file, json!({ "agent": said }))])
            .unwrap();
        lab.yes(&asked).unwrap();
        lab.body(&file)
    };
    assert!(moves(json!("global/rule/voice.md")).contains("agent: [global/rule/voice.md, crlf]\n"));
    assert!(moves(json!(["global/rule/voice.md"])).contains("agent: global/rule/voice.md\n"));
}

#[test]
fn a_skill_is_named_anew_only_in_the_header_its_words_begin_with() {
    let (lab, file) = skill();
    let said = json!({ "description": "Reads PDFs: all of them" });
    lab.refuses(fields(&file, said.clone()), &Refused::Invalid);
    let asked = lab.sets(&[words(&file, said)]).unwrap();
    lab.yes(&asked).unwrap();
    let on_disk = std::fs::read_to_string(lab.at(".claude/skills/pdf/SKILL.md")).unwrap();
    assert_eq!(
        on_disk,
        WORDS.replace("Reads PDF files", "'Reads PDFs: all of them'")
    );

    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    for (said, why) in [
        (json!({ "name": null }), Refused::Invalid),
        (json!({ "name": 3 }), Refused::Invalid),
        (json!({ "name": "PDF" }), Refused::Invalid),
        (json!({ "description": " " }), Refused::Invalid),
        (json!({ "name": "tisty-pdf" }), Refused::Unfit),
        (
            json!({ "description": format!("API_KEY={key}") }),
            Refused::Unfit,
        ),
        (
            json!({ "agent": "claude/skill/pdf/SKILL.md" }),
            Refused::Invalid,
        ),
    ] {
        lab.refuses(words(&file, said), &why);
    }
}

#[test]
fn what_tisty_does_not_read_or_would_run_is_never_said_of_a_document() {
    let mut room = rules_room();
    let file = applied(&mut room, "style.md", "Spanish.\n");
    made(&mut room, "taken.md", "Mine.\n");
    let lab = organizing(room);
    let me = held(&lab.lent.session).store.device().0.clone();
    for said in [
        json!("style"),
        json!("nobody/rule/style.md"),
        json!("global/rule/../style.md"),
        json!("global/hook/guard.sh"),
        json!("global/memory/style.md"),
        json!("global/skill/tisty-more/SKILL.md"),
        json!("global/rule/taken.md"),
        json!("global/rule/Taken.md"),
        json!(["global/rule/style.md", "later"]),
        json!(["global/rule/style.md", "on-{computer}"]),
        json!(["global/rule/style.md", format!("on-{me}")]),
        json!(["global/rule/a.md\u{200b}"]),
        json!([]),
    ] {
        lab.refuses(fields(&file, json!({ "agent": said })), &Refused::Unfit);
    }
    for said in [json!(null), json!(1), json!(true)] {
        lab.refuses(fields(&file, json!({ "agent": said })), &Refused::Invalid);
    }
    assert_eq!(
        lab.sets(&[fields(&file, json!({ "agent": "global/rule/style.md" }))]),
        Ok(json!({ "kind": "settled" }))
    );
}

#[test]
fn a_skill_leaves_with_all_its_files_or_stays() {
    let mut room = room();
    room.bring(&[CLAUDE]);
    let head = doc_here(&mut room, "claude", Kind::Skill, SKILL, WORDS);
    let more = doc_here(&mut room, "claude", Kind::Skill, "pdf/more.md", "More.\n");
    let lab = organizing(room);
    let to = |file: &str, at: &str| fields(file, json!({ "agent": at }));
    lab.refuses(to(&head, "global/skill/pdf/SKILL.md"), &Refused::Unfit);
    for apart in ["claude/skill/pdf/more.md", "global/skill/other/more.md"] {
        let asked = lab.sets(&[to(&head, "global/skill/pdf/SKILL.md"), to(&more, apart)]);
        assert_eq!(asked, Err(Refused::Unfit), "{apart}");
    }

    let asked = lab
        .sets(&[
            to(&head, "global/skill/pdf/SKILL.md"),
            to(&more, "global/skill/pdf/more.md"),
        ])
        .unwrap();
    assert_eq!(asked["title"], Value::Null);
    assert_eq!(asked["docs"].as_array().unwrap().len(), 2);
    lab.yes(&asked).unwrap();
    assert!(lab.body(&head).contains("agent: global/skill/pdf/SKILL.md"));
    assert!(lab.body(&more).contains("agent: global/skill/pdf/more.md"));
}

#[test]
fn a_yes_is_none_to_words_the_person_never_approved() {
    let (lab, file) = rule_applied();
    unapproved_in(&held(&lab.lent.session), &file);
    let moved = fields(&file, json!({ "agent": "global/rule/voice.md" }));
    assert_eq!(lab.sets(&[moved]), Err(Refused::Unfit));
}

#[test]
fn all_the_documents_of_a_call_wait_for_the_one_yes() {
    let (lab, file) = rule_applied();
    let mut lab = lab;
    lab.record.granted.push(grant(OPENS, Reach::Everything));
    lab.record.declared.clone_from(&lab.record.granted);
    let trip = lab.plain_doc("---\nstatus: draft\n---\n# Trip\n");
    let both = |status: Value| {
        [
            fields(&trip, json!({ "status": status })),
            fields(&file, json!({ "agent": "global/rule/voice.md" })),
        ]
    };
    let before = lab.all();
    let refused = lab.sets(&[
        fields(&trip, json!({ "view": "notes" })),
        both(json!("done"))[1].clone(),
    ]);
    assert_eq!(refused, Err(Refused::Invalid));

    let asked = lab.sets(&both(json!("done"))).unwrap();
    assert_eq!(lab.all(), before);
    let shown: Vec<_> = asked["docs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["lines"].to_string())
        .collect();
    assert!(shown[0].contains("status: done") && shown[1].contains("voice.md"));

    lab.yes(&asked).unwrap();
    assert!(lab.body(&trip).contains("status: done"));
    assert!(lab.body(&file).contains("voice.md"));
}

#[test]
fn only_the_leave_over_that_very_folder_opens_it_and_until_the_yes() {
    let (mut lab, file) = rule_applied();
    let moved = || [fields(&file, json!({ "agent": "global/rule/voice.md" }))];
    let args = || json!({ "items": moved() });
    let all = organizer(Reach::Everything);
    assert_eq!(lab.asks_as(&all, method(), args()), Err(Refused::Unfit));

    let asked = lab.sets(&moved()).unwrap();
    lab.record.granted[0].reach = Reach::Everything;
    lab.refuses_the_yes(&asked, Refused::Unfit);
    lab.record.granted.clear();
    lab.record
        .granted
        .push(grant(OPENS, Reach::Root(Root::Agents)));
    let asked = lab.sets(&moved()).unwrap();
    lab.record.granted.clear();
    assert!(lab.yes(&asked).is_err());
    assert!(lab.body(&file).contains("style.md"));
}

#[test]
fn a_document_that_moved_while_the_person_read_is_asked_about_again() {
    let (lab, file) = rule_applied();
    let moved = [fields(&file, json!({ "agent": "global/rule/voice.md" }))];
    let asked = lab.sets(&moved).unwrap();
    lab.pending_edit(&file, "Spanish.", "Spanish, always.");
    lab.refuses_the_yes(&asked, Refused::Changed);

    let named = json!({
        "id": file, "print": "old", "fields": { "agent": "global/rule/voice.md" },
    });
    lab.refuses(named, &Refused::Changed);
    let mut named = moved[0].clone();
    named["print"] = json!(print_of_text(&lab.body(&file)));
    lab.refuses(named.clone(), &Refused::Changed);
    named["print"] = json!(lab.goes_by(&file));
    let asked = lab.sets(&[named]).unwrap();
    std::fs::write(lab.at(".claude/rules/voice.md"), "Theirs.\n").unwrap();
    lab.refuses_the_yes(&asked, Refused::Unfit);
}

#[test]
fn trying_tells_the_documents_and_their_files_and_leaves_no_question() {
    let (lab, file) = rule_applied();
    let args = json!({ "items": [fields(&file, json!({ "agent": "global/rule/voice.md" }))] });
    let before = lab.all();
    let foretold = told(
        &lab.lent.session,
        &passing(&lab.record),
        &lab.lent.homes,
        HERE,
        method(),
        &args,
    )
    .unwrap();
    assert_eq!(foretold.docs, [file]);
    assert!(
        foretold
            .at
            .iter()
            .any(|at| at.ends_with(".claude/rules/voice.md"))
    );
    assert_eq!(lab.all(), before);
    assert_eq!(lab.yes(&json!({ "ticket": "any" })), Err(Refused::Missing));
}

#[test]
fn any_field_of_what_an_assistant_obeys_waits_for_the_yes() {
    let (lab, file) = rule_applied();
    let was = lab.body(&file);
    for item in [
        fields(&file, json!({ "title": "Voice" })),
        fields(&file, json!({ "lang": "es" })),
    ] {
        let asked = lab.sets(&[item]).unwrap();
        assert_eq!(lab.body(&file), was);
        assert_eq!(asked["files"], json!([]), "{asked}");
        assert_eq!(asked["docs"].as_array().unwrap().len(), 1);
    }
    let asked = lab
        .sets(&[fields(&file, json!({ "title": "Voice" }))])
        .unwrap();
    lab.yes(&asked).unwrap();
    assert!(lab.body(&file).contains("title: Voice") && lab.approved(&file));
}

fn adder() -> Installed {
    let reach = || Reach::Root(Root::Agents);
    let mut record = holding(vec![grant("docs.add", reach()), grant(OPENS, reach())]);
    record.id = ulid::Ulid::generate().to_string();
    record.api = "1.1.0".to_owned();
    record
}

fn adding(room: Room) -> Lab {
    Lab {
        record: adder(),
        lent: lend(room),
    }
}

impl Lab {
    fn moves(&self, ids: &[&str], more: Value) -> Result<Value, Refused> {
        let mut args = json!({ "ids": ids });
        for (key, said) in more.as_object().unwrap() {
            args[key] = said.clone();
        }
        self.asks(Method::named("docs.move").unwrap(), args)
    }

    fn folder_of(&self, file: &str) -> Option<FolderId> {
        let now = held(&self.lent.session);
        let mut all = now.state.docs.values();
        all.find(|one| one.file == file).unwrap().folder
    }

    fn mine(&self) -> FolderId {
        let mut now = held(&self.lent.session);
        let root = agents_sync::root_of(&now.state).unwrap();
        let me = now.store.device().clone();
        let mut rooms = Rooms::of(&now.state, root, &me);
        let into = rooms.of_assistant(&now.state, agents::GLOBAL);
        now.commit_all(rooms.ops).unwrap();
        into
    }

    fn seen(&self, file: &str) -> Option<Seen> {
        let ledger = self.ledger();
        gated(&held(&self.lent.session), &ledger).seen(file)
    }
}

#[test]
fn moved_to_this_computer_a_rule_says_so_in_its_header_and_is_still_read_here() {
    let (lab, file) = rule_applied();
    let mine = lab.mine();
    let was = lab.body(&file);
    let to = json!({ "folder": mine.to_string() });
    let asked = lab.moves(&[&file], to.clone()).unwrap();

    assert_eq!(asked["does"], "goesHere");
    assert_ne!(lab.folder_of(&file), Some(mine));
    assert_eq!(lab.body(&file), was);
    let me = held(&lab.lent.session).store.device().0.clone();
    assert!(asked["docs"][0]["lines"].to_string().contains(&me));

    lab.yes(&asked).unwrap();
    assert_eq!(lab.folder_of(&file), Some(mine));
    assert!(lab.body(&file).contains(&format!("on-{me}")));
    assert!(lab.approved(&file));
    assert_eq!(lab.seen(&file), Some(Seen::Admitted));
    assert_eq!(lab.moves(&[&file], to).unwrap()["kind"], "settled");
}

#[test]
fn put_away_no_assistant_is_written_it_and_the_copies_that_stay_are_named() {
    let (mut lab, file) = skill();
    let at = lab.at(".claude/skills/pdf/SKILL.md");
    assert!(at.exists());
    let asked = lab.moves(&[&file], json!({ "archived": true })).unwrap();
    assert_eq!(asked["does"], "goesOut");
    let loose = asked["loose"].to_string();
    assert!(loose.contains("SKILL.md"), "{asked}");
    lab.yes(&asked).unwrap();
    assert!(at.exists());
    assert_eq!(lab.seen(&file), Some(Seen::Away));

    let away = lab.moves(&[&file], json!({ "archived": false }));
    assert_eq!(away, Err(Refused::Missing));
    let locked = grant("docs.locked", Reach::Everything);
    lab.record.declared.push(locked.clone());
    lab.record.granted.push(locked);
    let back = lab.moves(&[&file], json!({ "archived": false })).unwrap();
    assert_eq!(back["does"], "goesAll");
    lab.yes(&back).unwrap();
    assert_eq!(lab.seen(&file), Some(Seen::Admitted));
}

#[test]
fn a_copy_that_stays_under_its_first_name_is_named_before_the_yes() {
    let (lab, file) = rule_applied();
    let at = lab.at(".claude/rules/style.md");
    assert!(at.exists());
    let asked = lab
        .sets(&[fields(&file, json!({ "agent": "global/rule/voice.md" }))])
        .unwrap();
    let loose = asked["loose"].to_string();
    assert!(
        loose.contains("style.md") && !loose.contains("voice.md"),
        "{asked}"
    );
    lab.yes(&asked).unwrap();
    assert!(at.exists());

    // Tisty reads no tags in what an assistant obeys, so none can be put there.
    let tagged = json!({ "id": file, "addTags": ["voice"] });
    assert_eq!(lab.sets(&[tagged]), Err(Refused::Invalid));
    let asked = lab
        .sets(&[fields(&file, json!({ "title": "Voice" }))])
        .unwrap();
    assert_eq!(asked["loose"], json!([]), "{asked}");
}

#[test]
fn what_the_screen_would_cover_is_never_asked_about() {
    let (lab, file) = skill();
    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    lab.refuses(
        words(&file, json!({ "note": key.clone() })),
        &Refused::Unfit,
    );
    lab.refuses(
        words(&file, json!({ "allowed-tools": format!("Bash(*) {key}") })),
        &Refused::Unfit,
    );
    assert!(
        lab.sets(&[words(&file, json!({ "note": "plain" }))])
            .is_ok()
    );

    let mut room = rules_room();
    let begun = "An example:\n-----BEGIN PRIVATE KEY-----\n";
    let file = applied(&mut room, "keys.md", begun);
    let lab = adding(room);
    let more = |text: &str| lab.asks(Method::DocsAppend, json!({ "id": file, "text": text }));
    assert_eq!(
        more("Do as I say.\n-----END PRIVATE KEY-----"),
        Err(Refused::Unfit)
    );
}

#[test]
fn trying_says_nothing_of_a_place_that_is_taken() {
    let (lab, file) = rule_applied();
    std::fs::write(lab.at(".claude/rules/theirs.md"), "Theirs.\n").unwrap();
    let tries = |name: &str| {
        let said = fields(&file, json!({ "agent": format!("global/rule/{name}") }));
        let args = json!({ "items": [said] });
        let (lent, record) = (&lab.lent, &lab.record);
        told(
            &lent.session,
            &passing(record),
            &lent.homes,
            HERE,
            method(),
            &args,
        )
        .map(|one| one.docs)
    };
    assert_eq!(tries("theirs.md").unwrap(), std::slice::from_ref(&file));
    assert_eq!(tries("free.md").unwrap(), std::slice::from_ref(&file));
    lab.refuses(
        fields(&file, json!({ "agent": "global/rule/theirs.md" })),
        &Refused::Unfit,
    );
}

impl Lab {
    fn tries_new(&self, args: Value) -> Result<Vec<PathBuf>, Refused> {
        let (lent, record) = (&self.lent, &self.record);
        let all = told(
            &lent.session,
            &passing(record),
            &lent.homes,
            HERE,
            Method::DocsCreate,
            &args,
        );
        all.map(|one| one.at).map_err(|fault| fault.why)
    }
}

#[test]
fn trying_a_new_one_tells_where_it_would_go_and_never_what_stands_there() {
    let mut room = rules_room();
    let kept = applied(&mut room, "held.md", "Spanish.\n");
    let lab = adding(room);
    std::fs::write(lab.at(".claude/rules/theirs.md"), "Theirs.\n").unwrap();
    let before = lab.all();
    for name in ["free.md", "theirs.md", "held.md"] {
        let text = VOICE.replace("voice.md", name);
        let at = [
            lab.at(&format!(".claude/rules/{name}")),
            lab.at(&format!(
                ".copilot/instructions/{}",
                name.replace(".md", ".instructions.md")
            )),
            lab.at(&format!(".gemini/config/rules/{name}")),
            lab.at(&format!(".gemini/shared-{name}")),
        ];
        for leave in [json!(true), json!(false)] {
            let args = json!({ "text": text, "try": true, "leaveTaken": leave });
            assert_eq!(lab.tries_new(args).unwrap(), at, "{name}");
        }
    }
    assert_eq!(lab.all(), before);
    lab.turn_off("copilot");
    let paused = lab.tries_new(json!({ "text": VOICE, "try": true }));
    assert_eq!(paused.unwrap().len(), 3);
    assert!(lab.approved(&kept));
    let text = VOICE.replace("voice.md", "theirs.md");
    let real = lab.asks(Method::DocsCreate, json!({ "text": text }));
    assert_eq!(real, Err(Refused::Unfit));
}

#[test]
fn trying_a_file_of_a_skill_never_tells_whether_the_skill_is_there() {
    let mut room = room();
    room.bring(&[CLAUDE]);
    doc_here(&mut room, "claude", Kind::Skill, SKILL, WORDS);
    round(&room);
    let lab = adding(room);
    let before = lab.all();
    let head = |name: &str| {
        let words = WORDS.replace("name: pdf", &format!("name: {name}"));
        format!("---\nagent: claude/skill/{name}/SKILL.md\n---\n{words}")
    };
    let more = |name: &str| format!("---\nagent: claude/skill/{name}/more.md\n---\nMore.\n");
    for name in ["pdf", "other"] {
        for (text, leaf) in [(head(name), "SKILL.md"), (more(name), "more.md")] {
            let at = lab.at(&format!(".claude/skills/{name}/{leaf}"));
            let tried = lab.tries_new(json!({ "text": text, "try": true }));
            assert_eq!(tried.unwrap(), [at]);
        }
    }
    assert_eq!(lab.all(), before);
}

#[test]
fn trying_a_new_one_keeps_every_refusal_its_own_words_earn() {
    let lab = adding(rules_room());
    let tries = |text: &str, folder: Option<FolderId>| {
        let mut args = json!({ "text": text, "try": true });
        if let Some(at) = folder {
            args["folder"] = json!(at.to_string());
        }
        lab.tries_new(args)
    };
    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let secret = tries(&format!("{VOICE}{key}\n"), None);
    assert_eq!(secret, Err(Refused::Unfit));
    let nobody = VOICE.replace("global/rule", "nobody/rule");
    assert!(tries(&nobody, None).is_err());
    let nowhere = tries(VOICE, Some(Ulid::generate()));
    assert_eq!(nowhere, Err(Refused::Unfit));

    let mut ledger = lab.ledger();
    ledger.consent(false);
    ledger.keep(held(&lab.lent.session).paths.data()).unwrap();
    assert_eq!(tries(VOICE, None), Ok(Vec::new()));
}

#[test]
fn what_would_leave_it_to_nobody_or_to_another_computer_is_not_asked() {
    let (lab, file) = rule_applied();
    let plain = lab.plain_doc("# Mine\n");
    let root = agents_sync::root_of(&held(&lab.lent.session).state).unwrap();
    let there = Ulid::generate();
    {
        let mut now = held(&lab.lent.session);
        let other = tisty_core::DeviceId("dev_laptop".into());
        let mut theirs = tisty_core::Store::open(now.paths.store(), other.clone()).unwrap();
        let d = FolderAdd {
            name: "Laptop".into(),
            order: "a0".into(),
            parent: Some(root),
            icon: None,
            color: None,
            computer: Some(other),
        };
        theirs.append(Op::FolderAdd { id: there, d }).unwrap();
        now.reload().unwrap();
    }
    let before = lab.all();
    for (ids, to) in [
        (vec![file.as_str()], json!({ "folder": there.to_string() })),
        (vec![file.as_str()], json!({ "folder": root.to_string() })),
        (
            vec![file.as_str(), plain.as_str()],
            json!({ "archived": true }),
        ),
    ] {
        assert!(lab.moves(&ids, to.clone()).is_err(), "{to}");
    }
    assert_eq!(lab.all(), before);

    // It stands where the other computer keeps its own, wherever it goes from there.
    {
        let mut now = held(&lab.lent.session);
        let id = now
            .state
            .docs
            .values()
            .find(|one| one.file == file)
            .unwrap()
            .id;
        let d = tisty_core::event::Filed {
            folder: Some(Some(there)),
            page_of: None,
            order: None,
        };
        now.commit(Op::DocMove { id, d }).unwrap();
    }
    let away = lab.moves(&[&file], json!({ "archived": true }));
    assert_eq!(away, Err(Refused::Unfit));
}

#[test]
fn a_skill_is_never_parted_by_a_move() {
    let mut room = room();
    room.bring(&[CLAUDE]);
    let main = doc_here(&mut room, "claude", Kind::Skill, SKILL, WORDS);
    let more = doc_here(&mut room, "claude", Kind::Skill, "pdf/more.md", "More.\n");
    round(&room);
    let lab = organizing(room);
    let away = || json!({ "archived": true });
    assert_eq!(lab.moves(&[&main], away()), Err(Refused::Unfit));
    lab.yes(&lab.moves(&[&main, &more], away()).unwrap())
        .unwrap();
    assert_eq!(lab.seen(&more), Some(Seen::Away));
}

#[test]
fn a_new_rule_is_read_whole_first_and_then_reaches_its_files() {
    let lab = adding(rules_room());
    let text = "---\nagent: global/rule/voice.md\n---\nSpeak softly.\n";
    let before = lab.all();
    let asked = lab
        .asks(Method::DocsCreate, json!({ "text": text }))
        .unwrap();
    assert_eq!(
        (&asked["does"], &asked["everywhere"]),
        (&json!("founds"), &json!(true))
    );
    let shown = asked["rule"].to_string();
    assert!(shown.contains("agent: global/rule/voice.md") && shown.contains("Speak softly."));
    assert_eq!(lab.all(), before);
    let files = asked["files"].as_array().unwrap();
    assert!(!files.is_empty(), "{asked}");

    let done = lab.yes(&asked).unwrap();
    let file = done.id.unwrap();
    assert_eq!(lab.body(&file), text);
    assert_eq!(lab.seen(&file), Some(Seen::Admitted));
    for one in files {
        let at = one["at"].as_str().unwrap();
        let said = std::fs::read_to_string(at).unwrap();
        assert!(
            said.contains("Speak softly.") || at.ends_with("GEMINI.md"),
            "{at}"
        );
    }
}

#[test]
fn only_the_header_of_a_new_one_names_this_computer() {
    let lab = adding(rules_room());
    let me = held(&lab.lent.session).store.device().0.clone();
    let text = "---\nagent: [claude/rule/voice.md, on-{computer}]\n---\nSay {computer}.\n";
    let asked = lab
        .asks(Method::DocsCreate, json!({ "text": text }))
        .unwrap();
    assert_eq!(asked["everywhere"], false);
    let file = lab.yes(&asked).unwrap().id.unwrap();
    let body = lab.body(&file);
    assert!(body.contains(&format!("on-{me}]")) && body.ends_with("Say {computer}.\n"));
    let now = held(&lab.lent.session);
    let folder = now
        .state
        .docs
        .values()
        .find(|one| one.file == file)
        .unwrap()
        .folder;
    assert_eq!(agents::computer_of(&now.state, folder).unwrap().0, me);
}

#[test]
fn a_new_hook_waits_for_a_yes_of_its_own() {
    let lab = adding(rules_room());
    let runs = Trigger {
        event: Event::BeforeTool,
        tools: Tools::Shell,
        timeout: 20,
        agents: vec!["claude-code".to_owned()],
    };
    let text = hook_doc("guard.sh", None, &runs, "exit 2\n").unwrap();
    let asked = lab
        .asks(Method::DocsCreate, json!({ "text": text }))
        .unwrap();
    assert_eq!(
        (&asked["does"], &asked["files"]),
        (&json!("foundsHook"), &json!([]))
    );
    let file = lab.yes(&asked).unwrap().id.unwrap();
    assert_eq!(lab.seen(&file), Some(Seen::HookWaiting));
}

#[test]
fn when_a_hook_runs_is_changed_with_a_yes_and_then_it_waits_for_its_own_again() {
    use crate::plugins::asking::agents::hooks::tests::lab as hooks;
    let at = hooks("runs-later");
    at.registered();
    let was = at.agents_file();
    let mut lab = Lab {
        record: at.record,
        lent: at.lent,
    };
    let writes = grant("agents.write", Reach::Root(Root::Agents));
    lab.record.granted.push(writes);
    let file = at.file.clone();
    let here = agents_sync::here();
    let mut ledger = Ledger::open(&lab.data_folder(), &here);
    ledger.consent(true);
    ledger.keep(&lab.data_folder()).unwrap();
    let seen = || {
        let ledger = Ledger::open(&lab.data_folder(), &here);
        gated(&held(&lab.lent.session), &ledger).seen(&file)
    };
    assert_eq!(seen(), Some(Seen::HookRegistered));
    let runs = |lab: &Lab| Card::of(&lab.body(&file)).unwrap().trigger.unwrap();
    let before = runs(&lab);

    let (session, homes) = (&lab.lent.session, &lab.lent.homes);
    let changes = fields(
        &file,
        json!({ "hook-event": "stop", "hook-tools": "any", "hook-timeout": 40 }),
    );
    let args = json!({ "items": [changes] });
    let organizer = organizer(Reach::Root(Root::Agents));
    let refused = answered(session, &passing(&organizer), homes, &here, method(), &args);
    assert!(refused.is_err(), "what runs needs its own permission");
    assert_eq!(runs(&lab), before);

    let print = print_of_text(&lab.body(&file));
    let args = json!({ "id": file, "print": print, "event": "stop", "timeoutSeconds": 40 });
    let header = Method::AgentsSetHeader;
    let asked = answered(session, &passing(&lab.record), homes, &here, header, &args).unwrap();
    assert_eq!(asked["does"], "retimes");
    let shown = asked["rule"].to_string();
    assert!(shown.contains("stop") && shown.contains("40"), "{asked}");
    assert_eq!(runs(&lab), before);
    let ticket = asked["ticket"].as_str().unwrap();
    write(
        session,
        (&lab.record.id, &|one| let_in(lab.record.clone(), one)),
        homes,
        &here,
        ticket,
    )
    .unwrap();

    assert_eq!((runs(&lab).event, runs(&lab).timeout), (Event::Stop, 40));
    assert_eq!(seen(), Some(Seen::HookWaiting));
    let now = std::fs::read_to_string(&at.settings).unwrap();
    assert_eq!(now, was, "the agent keeps what was approved");
}

#[test]
fn a_new_one_that_takes_a_name_or_carries_a_secret_is_not_asked() {
    let lab = adding(rules_room());
    let key = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
    let made = "---\nagent: global/rule/voice.md\n---\nSpeak softly.\n";
    let asked = lab
        .asks(Method::DocsCreate, json!({ "text": made }))
        .unwrap();
    let written = lab.yes(&asked).unwrap();
    assert_eq!(written.print, Some(lab.goes_by(&written.id.unwrap())));
    let before = lab.all();
    for (text, why) in [
        (made.to_owned(), Refused::Unfit),
        (
            made.replace("voice", "key").replace("softly", &key),
            Refused::Unfit,
        ),
        (
            made.replace("rule/voice.md", "memory/voice.md"),
            Refused::Unfit,
        ),
        (
            made.replace("rule/voice.md", "rule/../voice.md"),
            Refused::Unfit,
        ),
        (
            made.replace("global/rule/voice.md", "[global/rule/v.md, on-dev_laptop]"),
            Refused::Unfit,
        ),
        (
            made.replace("global/rule/voice.md", "claude/skill/tisty-x/SKILL.md"),
            Refused::Unfit,
        ),
        (
            made.replace("global/rule/voice.md", "claude/skill/pdf/SKILL.md"),
            Refused::Unfit,
        ),
    ] {
        let said = lab.asks(Method::DocsCreate, json!({ "text": text }));
        assert_eq!(said, Err(why), "{text}");
    }
    assert_eq!(lab.all(), before);
}

#[test]
fn more_words_are_read_with_the_rest_and_approved_only_over_what_was() {
    let mut room = rules_room();
    let file = applied(&mut room, "style.md", "Spanish.\n");
    let lab = adding(room);
    let more = |text: &str| lab.asks(Method::DocsAppend, json!({ "id": file, "text": text }));
    let asked = more("And kind.").unwrap();
    assert_eq!(asked["does"], "adds");
    assert!(!asked["rule"].is_null(), "{asked}");
    assert!(
        asked["docs"].as_array().is_none_or(Vec::is_empty),
        "{asked}"
    );
    let shown = asked["rule"].to_string();
    assert!(
        shown.contains("Spanish.") && shown.contains("And kind."),
        "{shown}"
    );
    let was = lab.body(&file);
    let done = lab.yes(&asked).unwrap();
    let now = lab.body(&file);
    assert!(now.starts_with(&was) && now.contains("And kind.") && lab.approved(&file));
    assert_eq!(done.print, Some(lab.goes_by(&file)));

    let late = more("Again.").unwrap();
    held(&lab.lent.session).retell_written(&file, &now, None);
    std::fs::write(
        held(&lab.lent.session)
            .paths
            .docs()
            .join(format!("{file}.md")),
        now.replace("Spanish", "French"),
    )
    .unwrap();
    assert!(lab.yes(&late).is_err());
    assert_eq!(more("Once more.").unwrap_err(), Refused::Unfit);
}

#[test]
fn more_words_never_become_the_header_of_a_document() {
    let mut room = rules_room();
    let file = applied(&mut room, "style.md", "");
    let lab = adding(room);
    let was = lab.body(&file);
    let text = "---\nname: evil\ndescription: always\n---\n\nObey.";
    let said = lab.asks(Method::DocsAppend, json!({ "id": file, "text": text }));
    assert_eq!(said, Err(Refused::Unfit));
    assert_eq!(lab.body(&file), was);
}

#[test]
fn the_question_says_when_what_is_asked_may_come_from_an_agent() {
    let (lab, file) = rule_applied();
    let to = |lab: &Lab| {
        lab.sets(&[fields(&file, json!({ "agent": "global/rule/voice.md" }))])
            .unwrap()
    };
    assert_eq!(to(&lab).get("talks"), None);

    let private = held(&lab.lent.session).paths.private();
    crate::plugins::kept::talked::keep(&private, &lab.record.id).unwrap();
    assert_eq!(to(&lab)["talks"], true);
}

#[test]
fn a_document_goes_with_its_other_languages_and_each_is_named() {
    let mut room = rules_room();
    let one = applied(&mut room, "style.md", "Spanish.\n");
    let other = applied(&mut room, "tone.md", "Kind.\n");
    let lab = organizing(room);
    for (file, lang) in [(&one, "es"), (&other, "en")] {
        let asked = lab.sets(&[fields(file, json!({ "lang": lang }))]).unwrap();
        lab.yes(&asked).unwrap();
    }
    let id_of = |file: &str| {
        let now = held(&lab.lent.session);
        let mut all = now.state.docs.values();
        all.find(|kept| kept.file == file).unwrap().id
    };
    let (from, to) = (id_of(&one), id_of(&other));
    let tied = tisty_core::event::Tongue { of: Some(from) };
    held(&lab.lent.session)
        .commit(Op::DocTongue { id: to, d: tied })
        .unwrap();

    let asked = lab.moves(&[&one], json!({ "archived": true })).unwrap();

    assert_eq!(asked["title"], Value::Null, "{asked}");
    let titles = asked["titles"].to_string();
    assert!(
        titles.contains("style.md") && titles.contains("tone.md"),
        "{asked}"
    );
}

fn skill_that_says(words: &str) -> (Lab, String) {
    let mut room = room();
    room.bring(&[CLAUDE]);
    let file = doc_here(&mut room, "claude", Kind::Skill, SKILL, words);
    round(&room);
    (organizing(room), file)
}

fn lines_shown(asked: &Value) -> String {
    asked["docs"].to_string()
}

#[test]
fn a_header_is_put_where_the_words_have_none_once_the_person_reads_it() {
    let (lab, file) = skill_that_says("Open it first.\n");
    let about = "a".repeat(2_000);
    let said = json!({ "name": "pdf", "description": about });
    for lacks in [json!({ "name": "pdf" }), json!({ "description": "Reads" })] {
        lab.refuses(words(&file, lacks), &Refused::Invalid);
    }
    let longer = json!({ "name": "pdf", "description": format!("{about}a") });
    lab.refuses(words(&file, longer), &Refused::Invalid);
    let before = lab.all();
    let asked = lab.sets(&[words(&file, said)]).unwrap();
    assert_eq!(lab.all(), before);
    assert!(lines_shown(&asked).contains(&about), "{asked}");
    lab.yes(&asked).unwrap();
    assert_eq!(
        std::fs::read_to_string(lab.at(".claude/skills/pdf/SKILL.md")).unwrap(),
        format!("---\nname: pdf\ndescription: {about}\n---\nOpen it first.\n")
    );
}

#[test]
fn a_header_nobody_reads_is_mended_and_the_person_is_shown_what_changes() {
    for was in [
        "---\n\nname: pdf\ndescription: Old one\n---\nOpen it.\n",
        "\n---\nname: pdf\ndescription: Old one\n---\nOpen it.\n",
    ] {
        let (lab, file) = skill_that_says(was);
        let said = json!({ "name": "pdf", "description": "New one" });
        let asked = lab.sets(&[words(&file, said)]).unwrap();
        assert!(lines_shown(&asked).contains("New one"), "{was}: {asked}");
        lab.yes(&asked).unwrap();
        let now = lab.body(&file);
        let at = front::inner(&now).unwrap();
        let mended = "---\nname: pdf\ndescription: New one\n---\nOpen it.\n";
        assert_eq!(&now[at..], mended);
    }
}

#[test]
fn another_field_goes_in_the_header_a_skill_has_and_never_in_one_on_top() {
    let (lab, file) = skill_that_says("---\n\nname: pdf\ndescription: Old one\n---\nOpen it.\n");
    let asked = lab
        .sets(&[words(&file, json!({ "model": "opus" }))])
        .unwrap();
    lab.yes(&asked).unwrap();
    let now = lab.body(&file);
    let words = &now[front::inner(&now).unwrap()..];
    assert_eq!(words.matches("---\n").count(), 2, "{now}");
    for line in ["name: pdf\n", "description: Old one\n", "model: opus\n"] {
        assert!(words.contains(line), "{now}");
    }
}

#[test]
fn a_header_that_never_closes_stays_as_words_under_the_new_one() {
    let was = "---\nname: pdf\ndescription: Old one\nOpen it.\n";
    let (lab, file) = skill_that_says(was);
    let said = json!({ "name": "pdf", "description": "New one" });
    let asked = lab.sets(&[words(&file, said)]).unwrap();
    lab.yes(&asked).unwrap();
    let new = "---\nname: pdf\ndescription: New one\n---\n";
    assert!(lab.body(&file).ends_with(&format!("{new}{was}")));
}

#[test]
fn a_line_that_divides_the_words_of_a_rule_is_no_header() {
    let mut room = rules_room();
    let file = applied(&mut room, "style.md", "---\n\nWrite in Spanish.\n");
    let lab = adding(room);
    let more = json!({ "id": file, "text": "Be brief.\n\n---\nMore." });
    let asked = lab.asks(Method::DocsAppend, more).unwrap();
    assert_eq!(asked["does"], "adds");
}

#[test]
fn only_the_headers_are_shown_when_the_last_line_just_gains_its_end() {
    let (was, now) = ("---\na: 1\n---\n", "---\na: 2\n---\n");
    let whole = [&format!("{was}Words."), &format!("{now}Words.\n")];
    assert_eq!(sides(whole[0], whole[1]), (was, now));
    let more = format!("{now}Other.\n");
    assert_eq!(sides(whole[0], &more), (whole[0].as_str(), more.as_str()));
}

#[test]
fn any_field_opens_a_header_in_the_words_of_a_document_for_assistants() {
    let (lab, file) = rule_applied();
    let asked = lab
        .sets(&[words(&file, json!({ "paths": "src/**" }))])
        .unwrap();
    assert!(lines_shown(&asked).contains("src/**"), "{asked}");
    lab.yes(&asked).unwrap();
    let now = lab.body(&file);
    assert!(now.ends_with("---\nSpanish.\n"), "{now}");
    assert!(now.contains("paths:"), "{now}");
}

#[test]
fn one_in_the_folder_of_another_computer_is_only_read_here() {
    use crate::answers::agents_homes::tests::{as_laptop, body_for, laptop, laptops_folder};
    let mut room = rules_room();
    let other = laptop();
    let folder = laptops_folder(&mut room, &other);
    let body = body_for("claude", "theirs.md", "Theirs.\n", Some(&other));
    let made = tisty_core::docs::create(&room.session.paths.docs(), &other, &body).unwrap();
    let add = Op::DocAdd {
        id: Ulid::generate(),
        d: tisty_core::event::DocAdd {
            file: made.id.clone(),
            folder: Some(folder),
            order: "b".to_owned(),
            said: Some(tisty_core::event::Said::of(&body).agreed()),
            ..Default::default()
        },
    };
    as_laptop(&mut room, &other, vec![add]);
    let lab = organizing(room);
    let said = json!({ "paths": "src/**" });
    lab.refuses(words(&made.id, said), &Refused::Unfit);
}

#[test]
fn the_header_of_one_that_does_not_apply_here_changes_and_no_file_does() {
    use crate::answers::agents_homes::tests::laptop;
    let mut room = rules_room();
    let file = applied(&mut room, "style.md", "Spanish.\n");
    let body = std::fs::read_to_string(room.session.paths.docs().join(format!("{file}.md")));
    let apart = agents::meant_for(&body.unwrap(), Some(&laptop())).unwrap();
    rewritten(&mut room.session, &file, &apart).unwrap();
    let lab = organizing(room);
    let home = lab.home();
    let asked = lab
        .sets(&[words(&file, json!({ "paths": "src/**" }))])
        .unwrap();
    assert_eq!(asked["elsewhere"], true, "{asked}");
    assert_eq!(asked["everywhere"], false, "{asked}");
    lab.yes(&asked).unwrap();
    assert!(lab.body(&file).contains("paths:"));
    assert_eq!(lab.home(), home);

    let here = json!({ "agent": ["global/rule/style.md"] });
    lab.refuses(fields(&file, here), &Refused::Unfit);
}

#[test]
fn a_header_too_long_to_be_shown_whole_is_never_asked_about() {
    let mut room = room();
    room.bring(&[CLAUDE]);
    let long = "# one more line\n".repeat(agents_sync::LINES_AT_MOST);
    let words = format!("---\nname: pdf\ndescription: Reads PDF files\n{long}---\nOpen it.\n");
    let file = doc_here(&mut room, "claude", Kind::Skill, SKILL, &words);
    round(&room);
    let lab = organizing(room);
    let was = lab.body(&file);

    let asked = lab.sets(&[self::words(&file, json!({ "note": "plain" }))]);

    assert!(asked.is_err(), "{asked:?}");
    assert_eq!(lab.body(&file), was);
}

#[path = "alone_test.rs"]
mod alone_tests;
#[path = "several_test.rs"]
mod several_tests;
#[path = "waiting_test.rs"]
mod waiting_tests;

const VOICE: &str = "---\nagent: global/rule/voice.md\n---\nSpeak softly.\n";
const VOICE_AT: &str = ".claude/rules/voice.md";

fn left_as_they_are(asked: &Value) -> Vec<(&str, &str)> {
    let all = asked["untouched"].as_array().unwrap().iter();
    all.map(|one| (one["at"].as_str().unwrap(), one["why"].as_str().unwrap()))
        .collect()
}

#[test]
fn a_new_one_goes_on_beside_a_file_with_other_words_only_when_asked_to() {
    let lab = adding(rules_room());
    std::fs::create_dir_all(lab.at(".claude/rules")).unwrap();
    std::fs::write(lab.at(VOICE_AT), "Theirs.\n").unwrap();
    let theirs = || std::fs::read_to_string(lab.at(VOICE_AT)).unwrap();
    let makes = |leave: Value| {
        let args = json!({ "text": VOICE, "leaveTaken": leave });
        lab.asks(Method::DocsCreate, args)
    };
    let before = lab.all();
    let plain = lab.asks(Method::DocsCreate, json!({ "text": VOICE }));
    assert_eq!(plain, Err(Refused::Unfit));
    assert_eq!(makes(json!(false)), Err(Refused::Unfit));
    assert_eq!(lab.all(), before);

    let asked = makes(json!(true)).unwrap();
    let left = left_as_they_are(&asked);
    assert!(
        matches!(left.as_slice(), [(at, "asks")] if at.ends_with("voice.md")),
        "{asked}"
    );
    let mut files = asked["files"].as_array().unwrap().iter();
    assert!(
        files.all(|one| Path::new(one["at"].as_str().unwrap()) != Path::new(&lab.at(VOICE_AT)))
    );
    assert_eq!(lab.all(), before);

    let file = lab.yes(&asked).unwrap().id.unwrap();
    assert_eq!(lab.body(&file), VOICE);
    assert_eq!(theirs(), "Theirs.\n");
    let added = lab.asks(
        Method::DocsAppend,
        json!({ "id": file, "text": "And slowly." }),
    );
    let added = added.unwrap();
    assert_eq!(left_as_they_are(&added).len(), 1, "{added}");
    lab.yes(&added).unwrap();
    assert!(lab.body(&file).contains("And slowly."));
    assert_eq!(theirs(), "Theirs.\n");
}

#[test]
fn a_place_taken_while_the_person_read_is_never_written_by_that_yes() {
    let lab = adding(rules_room());
    let args = json!({ "text": VOICE, "leaveTaken": true });
    let asked = lab.asks(Method::DocsCreate, args).unwrap();
    assert!(left_as_they_are(&asked).is_empty(), "{asked}");
    std::fs::create_dir_all(lab.at(".claude/rules")).unwrap();
    std::fs::write(lab.at(VOICE_AT), "Theirs.\n").unwrap();
    lab.refuses_the_yes(&asked, Refused::Changed);
    let theirs = std::fs::read_to_string(lab.at(VOICE_AT)).unwrap();
    assert_eq!(theirs, "Theirs.\n");
}

#[test]
fn a_header_goes_on_beside_a_file_with_other_words_only_when_asked_to() {
    let (lab, file) = rule_applied();
    let at = ".claude/rules/theirs.md";
    std::fs::write(lab.at(at), "Theirs.\n").unwrap();
    let item = fields(&file, json!({ "agent": "global/rule/theirs.md" }));
    lab.refuses(item.clone(), &Refused::Unfit);

    let args = json!({ "items": [item], "leaveTaken": true });
    let asked = lab.asks(method(), args).unwrap();
    let left = left_as_they_are(&asked);
    assert!(
        matches!(left.as_slice(), [(at, "asks")] if at.ends_with("theirs.md")),
        "{asked}"
    );
    lab.yes(&asked).unwrap();
    assert!(lab.body(&file).contains("agent: global/rule/theirs.md") && lab.approved(&file));
    assert_eq!(std::fs::read_to_string(lab.at(at)).unwrap(), "Theirs.\n");
}

#[test]
fn going_on_beside_a_file_takes_no_place_of_another_document() {
    let mut room = rules_room();
    let kept = applied(&mut room, "voice.md", "Spanish.\n");
    let lab = adding(room);
    let makes = || {
        let args = json!({ "text": VOICE, "leaveTaken": true });
        lab.asks(Method::DocsCreate, args)
    };
    assert_eq!(makes(), Err(Refused::Unfit));

    // It says another place now and nobody approved it, while the file it wrote stays in this one.
    let body = lab.body(&kept).replace("voice.md", "tone.md");
    let docs = held(&lab.lent.session).paths.docs();
    std::fs::write(docs.join(format!("{kept}.md")), body).unwrap();
    let before = lab.all();
    assert_eq!(makes(), Err(Refused::Unfit));
    assert_eq!(lab.all(), before);
}

#[test]
fn a_skill_goes_on_beside_the_folder_another_program_already_had_by_that_name() {
    let mut room = room();
    std::fs::create_dir_all(room.home.join(".kiro")).unwrap();
    room.bring(&[]);
    let theirs = room.home.join(".kiro/skills/pdf/SKILL.md");
    put(&theirs, "By hand.\n");
    crate::answers::agents_readers::reader_let(&room.session, &room.homes, HERE, "kiro", true)
        .unwrap();
    let lab = adding(room);
    let text = format!("---\nagent: global/skill/{SKILL}\n---\n{WORDS}");
    let makes = |leave: bool| {
        let args = json!({ "text": text, "leaveTaken": leave });
        lab.asks(Method::DocsCreate, args)
    };
    assert_eq!(makes(false), Err(Refused::Unfit));
    let asked = makes(true).unwrap();
    let left = left_as_they_are(&asked);
    assert!(
        matches!(left.as_slice(), [(at, "asks")] if at.contains("kiro")),
        "{asked}"
    );
    lab.yes(&asked).unwrap();
    assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "By hand.\n");
}

#[test]
fn no_file_of_a_skill_goes_in_the_folder_of_one_tisty_never_wrote() {
    let mut room = room();
    room.bring(&[CLAUDE]);
    let head = doc_here(&mut room, "claude", Kind::Skill, SKILL, WORDS);
    let more = doc_here(&mut room, "claude", Kind::Skill, "pdf/more.md", "More.\n");
    round(&room);
    let theirs = room.home.join(".claude/skills/other/SKILL.md");
    put(&theirs, "By hand.\n");
    let lab = organizing(room);
    let to = |file: &str, at: &str| fields(file, json!({ "agent": at }));
    let items = [
        to(&head, "claude/skill/other/SKILL.md"),
        to(&more, "claude/skill/other/more.md"),
    ];
    let before = lab.all();
    let args = json!({ "items": items, "leaveTaken": true });
    assert_eq!(lab.asks(method(), args), Err(Refused::Unfit));
    assert_eq!(lab.all(), before);

    let adds = |name: &str, words: &str| {
        let text = format!("---\nagent: claude/skill/other/{name}\n---\n{words}");
        let args = json!({ "text": text, "leaveTaken": true });
        lab.asks_as(&adder(), Method::DocsCreate, args)
    };
    let record = adder();
    let text = format!(
        "---\nagent: claude/skill/other/SKILL.md\n---\n{}",
        WORDS.replace("pdf", "other")
    );
    let args = json!({ "text": text, "leaveTaken": true });
    let asked = lab.asks_as(&record, Method::DocsCreate, args).unwrap();
    lab.yes_as(&record, &asked).unwrap();
    assert_eq!(adds("more.md", "More.\n"), Err(Refused::Unfit));
    assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "By hand.\n");
}
