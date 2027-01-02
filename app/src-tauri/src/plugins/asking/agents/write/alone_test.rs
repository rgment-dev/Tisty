use super::*;

const SKILLED: &str = "---\nagent: [claude/skill/pdf/SKILL.md, on-{computer}]\n---\n---\nname: pdf\ndescription: Reads PDF files\n---\nOpen it first.\n";

fn both(room: Room) -> Lab {
    let mut lab = adding(room);
    let reach = Reach::Root(Root::Agents);
    lab.record.granted.push(grant(OPENS, reach));
    lab
}

/// Someone who never used the old sync, so has no AGENTS either.
fn newcomer() -> Lab {
    let lab = both(room());
    let now = held(&lab.lent.session);
    assert!(agents_sync::root_of(&now.state).is_none());
    drop(now);
    assert!(!lab.ledger().consented());
    lab
}

fn creates(text: &str) -> Value {
    json!({ "text": text })
}

fn folders(lab: &Lab) -> Vec<String> {
    let now = held(&lab.lent.session);
    let all = now.state.folders.values();
    let mut all: Vec<String> = all.map(|one| one.name.clone()).collect();
    all.sort();
    all
}

impl Lab {
    /// The question promises no file, and its yes writes none.
    fn only_saves(&self, method: Method, args: Value) -> Written {
        self.only_says_yes(&self.asks(method, args).unwrap())
    }

    fn only_moves(&self, file: &str, more: Value, does: &str) {
        let asked = self.moves(&[file], more).unwrap();
        assert_eq!(asked["does"], does, "{asked}");
        self.only_says_yes(&asked);
    }

    fn only_says_yes(&self, asked: &Value) -> Written {
        for none in ["files", "untouched", "loses", "loose"] {
            assert_eq!(asked[none], json!([]), "{none}: {asked}");
        }
        assert_eq!(asked["savesOnly"], true, "{asked}");
        let (home, book) = (self.home(), self.ledger());
        let done = self.yes(asked).unwrap();
        assert_eq!((self.home(), self.ledger()), (home, book));
        assert!(done.left.is_empty());
        done
    }

    fn makes(&self, text: &str) -> String {
        let made = self.only_saves(Method::DocsCreate, creates(text));
        made.id.unwrap()
    }
}

#[test]
fn a_newcomer_makes_a_document_for_an_assistant_and_goes_on_writing_in_it() {
    let lab = newcomer();
    let file = lab.makes(VOICE);
    assert!(lab.approved(&file));
    assert_eq!(folders(&lab), ["AGENTS", "Global"]);

    lab.only_saves(
        Method::DocsAppend,
        json!({ "id": file, "text": "And slowly." }),
    );
    let to = json!({ "agent": "claude/rule/rules/calm.md" });
    lab.only_saves(method(), json!({ "items": [fields(&file, to)] }));
    let body = lab.body(&file);
    assert!(body.contains("claude/rule/rules/calm.md") && body.contains("And slowly."));
    assert!(lab.approved(&file));
}

#[test]
fn the_same_yes_makes_agents_and_neither_asking_nor_trying_does() {
    let lab = newcomer();
    let before = lab.all();
    let asked = lab.asks(Method::DocsCreate, creates(SKILLED)).unwrap();
    let tried = lab.tries_new(json!({ "text": SKILLED, "try": true }));
    assert_eq!(tried.unwrap(), Vec::<PathBuf>::new());
    assert_eq!(lab.all(), before);

    let file = lab.yes(&asked).unwrap().id.unwrap();
    let now = held(&lab.lent.session);
    let root = &now.state.folders[&agents_sync::root_of(&now.state).unwrap()];
    assert_eq!(root.color.as_deref(), Some(places::HUE));
    let all = now.state.docs.values();
    let at = all.clone().find(|one| one.file == file).unwrap().folder;
    let me = now.store.device();
    assert_eq!(agents::computer_of(&now.state, at).as_ref(), Some(me));
    assert_eq!(now.state.folders[&at.unwrap()].name, "Claude");
}

#[test]
fn what_agents_opens_to_nobody_else_stays_shut_before_there_is_one() {
    let mut lab = newcomer();
    let elsewhere = Reach::Folder(Ulid::generate().to_string());
    lab.record.granted = vec![grant("docs.add", elsewhere)];
    let before = lab.all();
    let refused = lab.asks(Method::DocsCreate, creates(VOICE));
    assert_eq!(refused, Err(Refused::Missing));
    let tried = lab.tries_new(json!({ "text": VOICE, "try": true }));
    assert_eq!(tried, Err(Refused::Missing));
    assert_eq!(lab.all(), before);
}

#[test]
fn a_place_with_other_words_is_told_to_a_newcomer_too() {
    let lab = newcomer();
    std::fs::write(lab.at(VOICE_AT), "Theirs.\n").unwrap();
    let refused = lab.asks(Method::DocsCreate, creates(VOICE));
    assert_eq!(refused, Err(Refused::Unfit));
    let leaves = json!({ "text": VOICE, "leaveTaken": true });
    lab.only_saves(Method::DocsCreate, leaves);
}

#[test]
fn with_nobody_keeping_the_files_the_document_is_saved_and_no_file_changes() {
    if !plugins_run_here() {
        return;
    }
    let mut room = rules_room();
    let held_rule = applied(&mut room, "style.md", "Spanish.\n");
    let lab = both(room);
    nobody_shows_the_folder(&held(&lab.lent.session).paths);
    lab.makes(VOICE);
    lab.only_saves(
        Method::DocsAppend,
        json!({ "id": held_rule, "text": "Always." }),
    );
}

#[test]
fn for_an_assistant_turned_off_the_document_is_made_and_its_file_waits() {
    let lab = both(rules_room());
    lab.turn_off("claude");
    let text = VOICE.replace("global/rule", "claude/rule/rules");
    let asked = lab.asks(Method::DocsCreate, creates(&text)).unwrap();
    assert_eq!(asked["files"], json!([]));
    assert_eq!(asked["savesOnly"], Value::Null);
    let untouched = left_as_they_are(&asked);
    assert!(!untouched.is_empty(), "{asked}");
    assert!(untouched.iter().all(|(_, why)| *why == "paused"), "{asked}");
    let home = lab.home();
    lab.yes(&asked).unwrap();
    assert_eq!(lab.home(), home);
}

#[test]
fn a_newcomer_moves_one_to_this_computer_and_its_header_says_so() {
    let lab = newcomer();
    let file = lab.makes(VOICE);
    let mine = lab.mine();
    lab.only_moves(&file, json!({ "folder": mine.to_string() }), "goesHere");
    assert_eq!(lab.folder_of(&file), Some(mine));
    let me = held(&lab.lent.session).store.device().0.clone();
    assert!(lab.body(&file).contains(&format!("on-{me}")));
    assert!(lab.approved(&file));
}

#[test]
fn a_newcomer_puts_one_away_and_takes_it_out() {
    let mut lab = newcomer();
    let file = lab.makes(VOICE);
    lab.only_moves(&file, json!({ "archived": true }), "goesOut");
    let locked = grant("docs.locked", Reach::Everything);
    lab.record.declared.push(locked.clone());
    lab.record.granted.push(locked);
    lab.only_moves(&file, json!({ "archived": false }), "goesAll");
    assert!(lab.approved(&file));
}

#[test]
fn with_nobody_keeping_the_files_a_place_with_other_words_is_told_before_a_move() {
    if !plugins_run_here() {
        return;
    }
    let mut room = rules_room();
    let file = applied(&mut room, "voice.md", "Speak softly.\n");
    let mut lab = both(room);
    let away = lab.moves(&[&file], json!({ "archived": true })).unwrap();
    lab.yes(&away).unwrap();
    nobody_shows_the_folder(&held(&lab.lent.session).paths);
    std::fs::write(lab.at(VOICE_AT), "Theirs.\n").unwrap();
    let locked = grant("docs.locked", Reach::Everything);
    lab.record.declared.push(locked.clone());
    lab.record.granted.push(locked);

    let asked = lab.moves(&[&file], json!({ "archived": false })).unwrap();

    assert_eq!(asked["savesOnly"], true, "{asked}");
    let untouched = left_as_they_are(&asked);
    assert!(!untouched.is_empty(), "{asked}");
    assert!(untouched.iter().all(|(_, why)| *why == "asks"), "{asked}");
    let home = lab.home();
    lab.yes(&asked).unwrap();
    assert_eq!(lab.home(), home);
}

#[test]
fn words_nobody_approved_are_not_moved_for_a_newcomer_either() {
    let lab = newcomer();
    let file = lab.makes(VOICE);
    let now = held(&lab.lent.session);
    let at = now.paths.docs().join(format!("{file}.md"));
    drop(now);
    std::fs::write(at, VOICE.replace("voice.md", "other.md")).unwrap();
    let moved = lab.moves(&[&file], json!({ "archived": true }));
    assert_eq!(moved, Err(Refused::Unfit));
}

const REMEMBERED: &str = "projects/C--code/memory/MEMORY.md";

fn brought(address: &str, words: &str) -> String {
    format!("---\nagent: [claude/{address}, on-{{computer}}]\n---\n{words}")
}

/// What an assistant has under its folder, with the header a plugin would bring it by.
fn odd_ones() -> [(String, String, Value); 4] {
    let skill = |name: &str, words: &str, odd: &str| {
        let address = format!("skill/{name}/SKILL.md");
        let at = format!(".claude/skills/{name}/SKILL.md");
        (at, brought(&address, words), json!([odd]))
    };
    [
        (
            format!(".claude/{REMEMBERED}"),
            brought(&format!("memory/{REMEMBERED}"), "They like tea.\n"),
            json!(["memory"]),
        ),
        skill(
            "pdf",
            "---\nname: PDF\ndescription: Reads\n---\nGo.\n",
            "name",
        ),
        skill(
            "My_Notes",
            "---\nname: My_Notes\ndescription: Notes\n---\nGo.\n",
            "name",
        ),
        skill("mute", "---\nname: mute\n---\nGo.\n", "about"),
    ]
}

impl Lab {
    fn has(&self, at: &str, text: &str) {
        let at = self.at(at);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        let text = text.replace("{computer}", "dev_here");
        std::fs::write(at, agents::rendered(&text).unwrap()).unwrap();
    }
}

#[test]
fn an_odd_one_is_brought_only_as_the_assistant_already_has_it() {
    for (at, text, odd) in odd_ones() {
        let lab = newcomer();
        let asks = || lab.asks(Method::DocsCreate, creates(&text));
        assert_eq!(asks(), Err(Refused::Unfit), "{at}");
        lab.has(&at, &text.replace(".\n", "!\n"));
        assert_eq!(asks(), Err(Refused::Unfit), "{at}");

        lab.has(&at, &text);
        assert_eq!(asks().unwrap()["odd"], odd, "{at}");
        let file = lab.makes(&text);
        assert!(lab.approved(&file), "{at}");
    }
}

#[test]
fn an_odd_one_is_not_made_once_its_file_says_something_else() {
    for (at, text, _) in odd_ones() {
        let lab = newcomer();
        lab.has(&at, &text);
        let asked = lab.asks(Method::DocsCreate, creates(&text)).unwrap();
        lab.has(&at, &text.replace(".\n", "!\n"));
        let before = lab.all();
        assert!(lab.yes(&asked).is_err(), "{at}");
        assert_eq!(lab.all(), before);
    }
}

#[test]
fn an_odd_one_is_for_no_other_computer_nor_any_assistant_without_it() {
    let lab = newcomer();
    let [(at, memory, _), (pdf, skill, _), ..] = odd_ones();
    lab.has(&at, &memory);
    lab.has(&pdf, &skill);
    let everywhere = |text: &str| text.replace(", on-{computer}", "");
    let to_all = skill.replace("claude/skill", "global/skill");
    for text in [everywhere(&memory), everywhere(&skill), to_all] {
        let said = lab.asks(Method::DocsCreate, creates(&text));
        assert_eq!(said, Err(Refused::Unfit), "{text}");
    }
}

#[test]
fn an_odd_one_changes_no_file_where_tisty_keeps_them() {
    for (at, text, odd) in odd_ones() {
        let lab = adding(rules_room());
        lab.has(&at, &text);
        let asked = lab.asks(Method::DocsCreate, creates(&text)).unwrap();
        assert_eq!((&asked["odd"], &asked["files"]), (&odd, &json!([])), "{at}");
        let home = lab.home();
        lab.yes(&asked).unwrap();
        assert_eq!(lab.home(), home, "{at}");
    }
}

#[test]
fn a_skill_with_a_long_description_is_not_odd() {
    let lab = newcomer();
    let text = SKILLED.replace("Reads PDF files", &"Reads PDF files. ".repeat(50));
    let asked = lab.asks(Method::DocsCreate, creates(&text)).unwrap();
    assert_eq!(asked["odd"], Value::Null);
}

#[test]
fn a_skill_is_never_brought_under_a_name_of_tistys() {
    let lab = newcomer();
    let words = "---\nname: tisty-daily\ndescription: Mine\n---\nGo.\n";
    let text = brought("skill/helper/SKILL.md", words);
    lab.has(".claude/skills/helper/SKILL.md", &text);
    let said = lab.asks(Method::DocsCreate, creates(&text));
    assert_eq!(said, Err(Refused::Unfit));
}

#[path = "sorting_test.rs"]
mod sorting_tests;
