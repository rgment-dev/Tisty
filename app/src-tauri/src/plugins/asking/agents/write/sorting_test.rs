use super::*;

const CALM: &str = "---\nagent: global/rule/calm.md\n---\nStay calm.\n";
const MINE_ALONE: &str = "---\nagent: [claude/rule/calm.md, on-{computer}]\n---\nStay calm.\n";

fn ready() -> Lab {
    let lab = both(rules_room());
    std::fs::create_dir_all(lab.at(".codex")).unwrap();
    lab
}

fn into(file: &str, folder: Value) -> Value {
    json!({ "id": file, "folder": folder })
}

fn for_codex(file: &str) -> Value {
    fields(file, json!({ "agent": "codex/skill/pdf/SKILL.md" }))
}

impl Lab {
    fn founds(&self, text: &str) -> String {
        let asked = self.asks(Method::DocsCreate, creates(text)).unwrap();
        self.yes(&asked).unwrap().id.unwrap()
    }

    fn id_of(&self, file: &str) -> tisty_core::model::DocId {
        let now = held(&self.lent.session);
        let mut all = now.state.docs.values();
        all.find(|one| one.file == file).unwrap().id
    }

    /// What its folder is called, and whether it is one of this computer.
    fn stands_in(&self, file: &str) -> (String, bool) {
        let at = self.folder_of(file);
        let now = held(&self.lent.session);
        let mine = agents::computer_of(&now.state, at).as_ref() == Some(now.store.device());
        (now.state.folders[&at.unwrap()].name.clone(), mine)
    }

    fn folder(&self, name: &str) -> FolderId {
        let id = Ulid::generate();
        let made = FolderAdd {
            name: name.to_owned(),
            order: "a".to_owned(),
            parent: None,
            icon: None,
            color: None,
            computer: None,
        };
        let op = Op::FolderAdd { id, d: made };
        held(&self.lent.session).commit(op).unwrap();
        id
    }
}

#[test]
fn for_another_assistant_it_goes_to_the_folder_of_that_one_with_the_same_yes() {
    let lab = ready();
    let file = lab.founds(SKILLED);
    assert_eq!(lab.stands_in(&file), ("Claude".to_owned(), true));
    let before = lab.all();

    let asked = lab.sets(&[for_codex(&file)]).unwrap();
    assert_eq!(asked["does"], "words");
    assert_eq!(asked["goes"][0]["to"], "Codex", "{asked}");
    assert_eq!(lab.all(), before);

    lab.yes(&asked).unwrap();
    assert_eq!(lab.stands_in(&file), ("Codex".to_owned(), true));
    assert!(lab.body(&file).contains("codex/skill/pdf/SKILL.md"));
    assert!(lab.approved(&file));
    assert_eq!(lab.seen(&file), Some(Seen::Admitted));
    assert_eq!(lab.sets(&[for_codex(&file)]).unwrap()["kind"], "settled");
}

#[test]
fn where_the_person_put_it_it_stays_whoever_it_is_for() {
    let lab = ready();
    let file = lab.founds(SKILLED);
    let mine = lab.mine();
    let asked = lab.sets(&[into(&file, json!(mine.to_string()))]).unwrap();
    assert_eq!(
        (&asked["does"], &asked["files"]),
        (&json!("sorts"), &json!([]))
    );
    assert_eq!(asked["docs"], Value::Null, "{asked}");
    lab.yes(&asked).unwrap();
    assert_eq!(lab.folder_of(&file), Some(mine));

    let asked = lab.sets(&[for_codex(&file)]).unwrap();
    assert_eq!(asked["goes"], Value::Null, "{asked}");
    lab.yes(&asked).unwrap();
    assert_eq!(lab.folder_of(&file), Some(mine));
}

#[test]
fn it_goes_to_no_folder_but_one_of_whom_its_header_says() {
    let mut lab = ready();
    lab.record.granted.push(grant(OPENS, Reach::Everything));
    let file = lab.founds(SKILLED);
    let plain = lab.folder("Notes");
    let (root, shared) = {
        let now = held(&lab.lent.session);
        let root = agents_sync::root_of(&now.state).unwrap();
        (
            root,
            crate::answers::agent_docs::global_folder(&now.state, root).unwrap(),
        )
    };
    for at in [plain, root, shared] {
        lab.refuses(into(&file, json!(at.to_string())), &Refused::Unfit);
    }
    lab.refuses(into(&file, Value::Null), &Refused::Unfit);
}

#[test]
fn a_plain_one_goes_along_under_the_same_yes_and_each_says_where() {
    let mut lab = ready();
    lab.record.granted.push(grant(OPENS, Reach::Everything));
    let (file, note) = (lab.founds(SKILLED), lab.plain_doc("# Groceries\n"));
    let plain = lab.folder("Notes");
    let asked = lab
        .sets(&[into(&note, json!(plain.to_string())), for_codex(&file)])
        .unwrap();
    let to: Vec<&Value> = (asked["goes"].as_array().unwrap().iter())
        .map(|one| &one["to"])
        .collect();
    assert_eq!(to, ["Notes", "Codex"]);
    assert_eq!(asked["goes"][0]["title"], "Groceries");

    lab.yes(&asked).unwrap();
    assert_eq!(lab.folder_of(&note), Some(plain));
    assert_eq!(lab.stands_in(&file), ("Codex".to_owned(), true));
}

#[test]
fn one_for_every_computer_moves_among_those_of_all_of_them() {
    let mut lab = ready();
    lab.record.granted.push(grant(OPENS, Reach::Everything));
    let file = lab.founds(CALM);
    assert_eq!(lab.stands_in(&file), ("Global".to_owned(), false));
    lab.refuses(into(&file, json!(lab.mine().to_string())), &Refused::Unfit);
    let here = json!({ "agent": ["global/rule/calm.md", "on-{computer}"] });
    lab.refuses(fields(&file, here), &Refused::Unfit);
}

#[test]
fn a_plain_one_goes_to_no_folder_out_of_reach() {
    let mut lab = ready();
    let (file, note) = (lab.founds(SKILLED), lab.plain_doc("# Groceries\n"));
    let (from, to) = (lab.folder("Mine"), lab.folder("Notes"));
    let op =
        crate::plugins::asking::writing::moving::filed(lab.id_of(&note), Some(Some(from)), None);
    held(&lab.lent.session).commit(op).unwrap();
    lab.record
        .granted
        .push(grant(OPENS, Reach::Folder(from.to_string())));
    let before = lab.all();
    let asked = lab.sets(&[for_codex(&file), into(&note, json!(to.to_string()))]);
    assert_eq!(asked, Err(Refused::Missing));
    assert_eq!(lab.all(), before);
}

#[test]
fn one_that_cannot_follow_stays_and_its_header_changes_all_the_same() {
    let stays = |lab: &Lab, file: &str| {
        let at = lab.folder_of(file);
        let asked = lab.sets(&[for_codex(file)]).unwrap();
        assert_eq!(asked["goes"], Value::Null, "{asked}");
        lab.yes(&asked).unwrap();
        assert_eq!(lab.folder_of(file), at);
        assert!(lab.body(file).contains("codex/skill/pdf/SKILL.md"));
    };
    let tied = ready();
    let (file, other) = (tied.founds(SKILLED), tied.founds(MINE_ALONE));
    for (one, lang) in [(&file, "en"), (&other, "es")] {
        let asked = tied.sets(&[fields(one, json!({ "lang": lang }))]).unwrap();
        tied.yes(&asked).unwrap();
    }
    let of = Some(tied.id_of(&file).to_string());
    let id = tied.id_of(&other).to_string();
    let mut now = held(&tied.lent.session);
    crate::answers::tongues::tongued(&mut now, &id, of, None, None).unwrap();
    drop(now);
    stays(&tied, &file);

    let apart = ready();
    let file = apart.founds(SKILLED);
    let body = apart.body(&file);
    let said = agents::meant_for(&body, None).unwrap();
    rewritten(&mut held(&apart.lent.session), &file, &said).unwrap();
    assert_eq!(apart.seen(&file), Some(Seen::Apart));
    stays(&apart, &file);
}
