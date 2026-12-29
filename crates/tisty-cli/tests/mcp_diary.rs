use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;
use tisty_core::Op;
use ulid::Ulid;

use crate::person;

struct Served {
    home: TempDir,
}

impl Served {
    fn new() -> Self {
        let served = Self {
            home: tempfile::tempdir().unwrap(),
        };
        let person = served.person();
        person.begins("algo mio");
        person.lets_the_agent_in();
        served
    }

    fn person(&self) -> person::Person {
        person::Person::at(self.home.path())
    }

    fn call(&self, name: &str, args: Value) -> Value {
        self.ask("tools/call", json!({ "name": name, "arguments": args }))
    }

    fn mcp(&self) -> Command {
        let root = self.home.path();
        let mut command = Command::new(env!("CARGO_BIN_EXE_tisty"));
        command
            .env("TISTY_DATA", root.join("data"))
            .env("TISTY_CONFIG", root.join("config"))
            .env("TISTY_CACHE", root.join("cache"))
            .env("TZ", "America/Santiago")
            .env("NO_COLOR", "1")
            .env("LANG", "en_US.UTF-8")
            .env_remove("LC_ALL")
            .arg("mcp");
        command
    }

    fn docs_root(&self) -> PathBuf {
        let root = self.home.path();
        tisty_core::Paths::new(root.join("data"), root.join("config")).docs()
    }

    fn ask(&self, method: &str, params: Value) -> Value {
        let asked =
            json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
        let mut child = self
            .mcp()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(), "{asked}").unwrap();
        let out = child.wait_with_output().unwrap();
        let said: Value =
            serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
        said["result"].clone()
    }

    fn body(&self, file: &str) -> String {
        let root = self.home.path();
        let paths = tisty_core::Paths::new(root.join("data"), root.join("config"));
        tisty_core::docs::read(&paths.docs(), file).unwrap()
    }

    fn diary(&self) -> (String, String) {
        self.person()
            .writes_in_the_diary(day(), "Paseo con Rina por el cerro.")
    }
}

fn day() -> jiff::civil::Date {
    "2026-11-15".parse().unwrap()
}

fn refused(result: &Value) -> bool {
    result["isError"] == json!(true)
}

const MISSING: &str = "zzzzzzzz-0001";

fn untold(answer: &Value) {
    let said = person::without_ids(&answer.to_string());
    for word in ["Rina", "Diario", "Noviembre", "diary"] {
        assert!(!said.contains(word), "{word} reached the agent: {said}");
    }
}

fn answered_as_missing(served: &Served, name: &str, args: impl Fn(&str) -> Value, file: &str) {
    let hidden = served.call(name, args(file));
    let missing = served.call(name, args(MISSING));
    untold(&hidden);
    assert_eq!(
        refused(&hidden),
        refused(&missing),
        "{name}: {hidden} / {missing}"
    );
    let said = hidden.to_string().replace(file, MISSING);
    assert_eq!(
        said,
        missing.to_string(),
        "{name} told a hidden diary from nothing"
    );
}

fn every_tool_answers_as_missing(served: &Served, file: &str) {
    let other = served.person().writes_doc("# Planes\n\nAlgo.\n");
    let outside = served.home.path().join("hoja.md");
    std::fs::write(&outside, "# Hoja\n\nAlgo.\n").unwrap();
    let picture = served.home.path().join("foto.txt");
    std::fs::write(&picture, "una foto").unwrap();
    let exported = served.home.path().join("out.md");

    answered_as_missing(served, "workspace_read", |doc| json!({ "doc": doc }), file);
    answered_as_missing(
        served,
        "workspace_read",
        |doc| json!({ "doc": doc, "view": "card" }),
        file,
    );
    answered_as_missing(
        served,
        "workspace_read",
        |doc| json!({ "doc": doc, "view": "links", "links": "all" }),
        file,
    );
    answered_as_missing(
        served,
        "workspace_read",
        |doc| json!({ "doc": doc, "view": "card", "section": 0 }),
        file,
    );
    answered_as_missing(
        served,
        "file_transfer",
        |doc| json!({ "action": "export_doc", "doc": doc, "path": exported.to_string_lossy() }),
        file,
    );
    answered_as_missing(
        served,
        "doc_edit",
        |doc| json!({ "doc": doc, "mode": "append", "content": "Hola." }),
        file,
    );
    answered_as_missing(
        served,
        "doc_edit",
        |doc| json!({ "doc": doc, "mode": "patch", "old": "Paseo", "content": "Vuelta" }),
        file,
    );
    answered_as_missing(
        served,
        "doc_edit_table",
        |doc| json!({ "action": "add_row", "doc": doc }),
        file,
    );
    answered_as_missing(
        served,
        "doc_annotate",
        |doc| json!({ "action": "flag", "docs": [doc], "reason": "obsolete", "body": "viejo" }),
        file,
    );
    answered_as_missing(
        served,
        "doc_annotate",
        |doc| json!({ "action": "archive", "docs": [doc] }),
        file,
    );
    answered_as_missing(
        served,
        "doc_edit",
        |doc| json!({ "doc": doc, "mode": "restore" }),
        file,
    );
    answered_as_missing(
        served,
        "doc_edit",
        |doc| json!({ "doc": doc, "mode": "restore", "version": "0a1b2c3d" }),
        file,
    );
    answered_as_missing(
        served,
        "workspace_read",
        |doc| json!({ "doc": doc, "view": "versions" }),
        file,
    );
    answered_as_missing(
        served,
        "workspace_read",
        |doc| json!({ "doc": doc, "version": "0a1b2c3d" }),
        file,
    );
    answered_as_missing(
        served,
        "doc_organize",
        |doc| json!({ "action": "file", "docs": [doc], "folder": "Personal" }),
        file,
    );
    answered_as_missing(
        served,
        "doc_organize",
        |doc| json!({ "action": "add_page", "docs": [other], "parent": doc }),
        file,
    );
    answered_as_missing(
        served,
        "doc_organize",
        |doc| json!({ "action": "link_translation", "docs": [other], "parent": doc, "lang": "en" }),
        file,
    );
    answered_as_missing(
        served,
        "workspace_search",
        |doc| json!({ "mode": "in_doc", "doc": doc, "query": "Rina" }),
        file,
    );
    answered_as_missing(
        served,
        "doc_create",
        |doc| json!({ "page_of": doc, "body": "# Hoja\n\nAlgo.\n" }),
        file,
    );
    answered_as_missing(
        served,
        "file_transfer",
        |doc| json!({ "action": "import_doc", "page_of": doc, "path": outside.to_string_lossy() }),
        file,
    );
    answered_as_missing(
        served,
        "file_transfer",
        |doc| json!({ "action": "attach", "doc": doc, "path": picture.to_string_lossy() }),
        file,
    );
    answered_as_missing(
        served,
        "doc_annotate",
        |doc| json!({ "action": "summarize", "docs": [doc], "summary": "Paseos." }),
        file,
    );
    let read = served.ask(
        "resources/read",
        json!({ "uri": format!("tisty:doc/{file}") }),
    );
    let nothing = served.ask(
        "resources/read",
        json!({ "uri": format!("tisty:doc/{MISSING}") }),
    );
    untold(&read);
    assert_eq!(read.to_string().replace(file, MISSING), nothing.to_string());
}

#[test]
fn a_shut_diary_answers_every_tool_as_a_document_that_is_not_there() {
    let served = Served::new();
    let (book, page) = served.diary();
    served.person().opens_the_diary_to_agents(false);
    for file in [&book, &page] {
        every_tool_answers_as_missing(&served, file);
    }
    assert!(served.body(&page).contains("Paseo con Rina por el cerro."));
    assert!(!served.body(&page).contains("Hola."));
    assert!(served.person().state().agent_notes.is_empty());
}

#[test]
fn a_shut_diary_is_left_out_of_every_listing_and_count() {
    let served = Served::new();
    served.call("workspace_resume", json!({}));
    served.diary();
    served.person().opens_the_diary_to_agents(false);

    for (name, args) in [
        ("workspace_resume", json!({})),
        (
            "workspace_search",
            json!({ "mode": "folder", "scope": "either" }),
        ),
        ("workspace_search", json!({})),
        ("workspace_search", json!({ "query": "paseo" })),
        (
            "workspace_search",
            json!({ "query": "cerro", "scope": "either" }),
        ),
    ] {
        let searching = args.get("query").is_some();
        let answer = served.call(name, args);
        assert!(!refused(&answer), "{name}: {answer}");
        untold(&answer);
        if searching {
            assert_eq!(
                answer["structuredContent"]["docsTotal"],
                json!(0),
                "{answer}"
            );
        }
    }
    let listed = served.ask("resources/list", json!({}));
    untold(&listed);
    let caught = served.call("workspace_resume", json!({}));
    assert_eq!(
        caught["structuredContent"]["counts"]["docs"],
        json!(0),
        "{caught}"
    );
}

#[test]
fn an_agent_never_starts_a_diary_of_its_own() {
    let served = Served::new();
    let plain = served.person().writes_doc("# Planes\n\nAlgo.\n");

    let written = served.call(
        "doc_create",
        json!({ "body": "---\ndiary: on\n---\n\n# Diario 2026\n" }),
    );
    let edited = served.call(
        "doc_edit",
        json!({ "doc": plain, "mode": "patch", "old": "# Planes", "content": "---\ndiary: on\n---\n\n# Planes" }),
    );
    let outside = served.home.path().join("diario.md");
    std::fs::write(&outside, "---\ndiary: on\n---\n\n# Diario 2026\n").unwrap();
    let imported = served.call(
        "file_transfer",
        json!({ "action": "import_doc", "path": outside.to_string_lossy() }),
    );

    for answer in [&written, &edited, &imported] {
        assert!(refused(answer), "{answer}");
        assert!(
            answer.to_string().contains("only the person starts one"),
            "{answer}"
        );
    }
    assert!(!served.body(&plain).contains("diary"));
    let state = served.person().state();
    assert!(state.docs.values().all(|one| !one.diary));
}

#[test]
fn an_opened_diary_is_seen_but_its_words_are_never_rewritten() {
    let served = Served::new();
    let (book, page) = served.diary();
    served.person().opens_the_diary_to_agents(true);

    let listed = served.call(
        "workspace_search",
        json!({ "mode": "folder", "scope": "either" }),
    );
    assert!(listed.to_string().contains(&book), "{listed}");
    let read = served.call("workspace_read", json!({ "doc": page }));
    assert!(read.to_string().contains("Paseo con Rina"), "{read}");

    let edited = served.call(
        "doc_edit",
        json!({ "doc": page, "mode": "patch", "old": "Paseo", "content": "Vuelta" }),
    );
    assert!(refused(&edited), "{edited}");
    assert!(
        edited.to_string().contains("nothing in it is rewritten"),
        "{edited}"
    );
    assert!(served.body(&page).contains("Paseo con Rina"));

    served.person().opens_the_diary_to_agents(false);
    untold(&served.call(
        "workspace_search",
        json!({ "mode": "folder", "scope": "either" }),
    ));
}

fn santiago_today() -> jiff::civil::Date {
    jiff::ZonedDateTime::now()
        .in_tz("America/Santiago")
        .unwrap()
        .date()
}

#[test]
fn an_agent_adds_only_at_the_end_of_today_signed_once_the_diary_is_open() {
    let served = Served::new();
    let today = santiago_today();
    let (book, page) = served
        .person()
        .writes_in_the_diary(today, "Paseo con Rina por el cerro.");
    served.person().opens_the_diary_to_agents(true);

    let under = served.call(
        "doc_edit",
        json!({ "doc": page, "mode": "append", "under": "Notas", "content": "Algo." }),
    );
    let added = served.call(
        "doc_edit",
        json!({ "doc": book, "mode": "append", "content": "Jaime called about the trip." }),
    );

    assert!(refused(&under), "{under}");
    assert!(!refused(&added), "{added}");
    assert_eq!(added["structuredContent"]["doc"], json!(page), "{added}");
    let written = served.body(&page);
    let day = format!(
        "{} {}",
        tisty_core::diary::SPANISH.weekdays
            [usize::from(today.weekday().to_monday_zero_offset().unsigned_abs())],
        today.day()
    );
    let mine = written.find("Paseo con Rina por el cerro.").unwrap();
    let theirs = written.find("Jaime called about the trip.").unwrap();
    assert!(written.contains(&format!("## {day}")), "{written}");
    assert!(mine < theirs, "{written}");
    assert!(
        written.contains("** · assistant\nJaime called about the trip."),
        "{written}"
    );
    assert!(
        written.trim_end().ends_with("Jaime called about the trip."),
        "{written}"
    );
    assert!(!written.contains("Algo."));
}

// Ends at the line break so "Martes 1" is never found inside "Martes 15".
// The seeded days are the person's, in Spanish; the agent writes in the config's language.
fn heading(date: jiff::civil::Date) -> String {
    format!(
        "## {}\n",
        tisty_core::diary::day_title(date, &tisty_core::diary::SPANISH)
    )
}

fn heading_in_english(date: jiff::civil::Date) -> String {
    format!(
        "## {}\n",
        tisty_core::diary::day_title(date, tisty_core::diary::words_for("en"))
    )
}

fn replied(result: &Value) -> String {
    result["content"][0]["text"].as_str().unwrap().to_string()
}

fn adds_under(served: &Served, page: &str, under: Option<&str>, words: &str) -> Value {
    let mut args = json!({ "doc": page, "mode": "append", "content": words });
    if let Some(day) = under {
        args["under"] = json!(day);
    }
    served.call("doc_edit", args)
}

#[test]
fn a_day_gone_by_this_month_without_a_section_gets_one_in_date_order() {
    let today = santiago_today();
    if today.day() < 3 {
        eprintln!("skipped: needs a day strictly between the 1st and today");
        return;
    }
    let served = Served::new();
    let first = today.first_of_month();
    let asked = first.tomorrow().unwrap();
    served.person().writes_in_the_diary(first, "Primero.");
    let (_, page) = served.person().writes_in_the_diary(today, "Hoy.");
    served.person().opens_the_diary_to_agents(true);

    let added = adds_under(&served, &page, Some(&asked.to_string()), "Jaime llamo.");

    assert!(!refused(&added), "{added}");
    let said = replied(&added);
    let title = tisty_core::diary::day_title(asked, tisty_core::diary::words_for("en"));
    assert!(
        said.contains(&format!("Added to the end of «{title}»")),
        "{said}"
    );
    let written = served.body(&page);
    let (now, between, old) = (
        written.find(&heading(today)).unwrap(),
        written.find(&heading_in_english(asked)).unwrap(),
        written.find(&heading(first)).unwrap(),
    );
    assert!(now < between && between < old, "{written}");
    let words = written.find("Jaime llamo.").unwrap();
    assert!(between < words && words < old, "{written}");
    assert!(written.contains("Hoy.") && written.contains("Primero."));
}

#[test]
fn a_day_gone_by_with_a_section_is_added_to_at_its_end() {
    let today = santiago_today();
    if today.day() < 3 {
        eprintln!("skipped: needs a day strictly between the 1st and today");
        return;
    }
    let served = Served::new();
    let first = today.first_of_month();
    let asked = first.tomorrow().unwrap();
    served.person().writes_in_the_diary(first, "Primero.");
    served.person().writes_in_the_diary(asked, "Antes.");
    let (_, page) = served.person().writes_in_the_diary(today, "Hoy.");
    served.person().opens_the_diary_to_agents(true);

    let added = adds_under(&served, &page, Some(&asked.to_string()), "Jaime llamo.");

    assert!(!refused(&added), "{added}");
    let written = served.body(&page);
    let (now, mid, old) = (
        written.find(&heading(today)).unwrap(),
        written.find(&heading(asked)).unwrap(),
        written.find(&heading(first)).unwrap(),
    );
    assert_eq!(written.matches(&heading(asked)).count(), 1, "{written}");
    assert!(!written.contains(&heading_in_english(asked)), "{written}");
    let before = written.find("Antes.").unwrap();
    let words = written.find("Jaime llamo.").unwrap();
    assert!(
        now < mid && mid < before && before < words && words < old,
        "{written}"
    );
    assert!(written.contains("assistant\nJaime llamo."), "{written}");
}

#[test]
fn a_day_that_has_not_come_and_a_word_that_is_no_day_are_refused_with_nothing_written() {
    let served = Served::new();
    let today = santiago_today();
    let (book, page) = served.person().writes_in_the_diary(today, "Hoy.");
    served.person().opens_the_diary_to_agents(true);
    let was = served.body(&page);
    let tomorrow = today.tomorrow().unwrap().to_string();
    let far = today
        .checked_add(jiff::Span::new().years(1))
        .unwrap()
        .to_string();

    for (under, why) in [
        (tomorrow.as_str(), "has not come yet"),
        (far.as_str(), "has not come yet"),
        ("Notas", "is not a day"),
        ("2026-13-45", "is not a day"),
        ("ayer", "is not a day"),
        ("", "is not a day"),
        ("   ", "is not a day"),
    ] {
        for file in [&page, &book] {
            let added = adds_under(&served, file, Some(under), "Jaime llamo.");
            assert!(refused(&added), "{under}: {added}");
            let said = added.to_string();
            assert!(said.contains(why), "{under}: {said}");
            assert!(said.contains("Nothing was written"), "{under}: {said}");
        }
    }
    assert_eq!(served.body(&page), was);
}

#[test]
fn a_month_gone_by_is_written_only_when_its_page_exists() {
    let today = santiago_today();
    let served = Served::new();
    let (_, page) = served.person().writes_in_the_diary(today, "Hoy.");
    served.person().opens_the_diary_to_agents(true);
    let was = served.body(&page);
    let last_month = today.first_of_month().yesterday().unwrap();

    let no_page = adds_under(
        &served,
        &page,
        Some(&last_month.to_string()),
        "Jaime llamo.",
    );

    assert!(refused(&no_page), "{no_page}");
    assert!(
        no_page.to_string().contains("has no page for the month of"),
        "{no_page}"
    );
    assert_eq!(served.body(&page), was);

    // Once the person has that month's page, the same day is written there.
    let (_, old_page) = served.person().writes_in_the_diary(last_month, "Antes.");
    let added = adds_under(
        &served,
        &old_page,
        Some(&last_month.to_string()),
        "Jaime llamo.",
    );

    assert!(!refused(&added), "{added}");
    assert_eq!(
        added["structuredContent"]["doc"],
        json!(old_page),
        "{added}"
    );
    let written = served.body(&old_page);
    assert!(
        written.find("Antes.").unwrap() < written.find("Jaime llamo.").unwrap(),
        "{written}"
    );
    assert!(!served.body(&page).contains("Jaime llamo."));
}

#[test]
fn without_under_the_words_go_to_the_end_of_today() {
    let served = Served::new();
    let today = santiago_today();
    let (_, page) = served.person().writes_in_the_diary(today, "Hoy.");
    served.person().opens_the_diary_to_agents(true);

    let added = adds_under(&served, &page, None, "Jaime llamo.");

    assert!(!refused(&added), "{added}");
    let title = tisty_core::diary::day_title(today, tisty_core::diary::words_for("en"));
    assert!(replied(&added).contains(&format!("«{title}»")), "{added}");
    let written = served.body(&page);
    assert!(
        written.find("Hoy.").unwrap() < written.find("Jaime llamo.").unwrap(),
        "{written}"
    );
    assert!(written.trim_end().ends_with("Jaime llamo."), "{written}");
}

#[test]
fn what_an_open_diary_said_before_is_never_listed_nor_read() {
    let served = Served::new();
    let (book, page) = served.diary();
    served.person().opens_the_diary_to_agents(true);

    for file in [&book, &page] {
        for args in [
            json!({ "doc": file, "view": "versions" }),
            json!({ "doc": file, "version": "0a1b2c3d" }),
        ] {
            let answer = served.call("workspace_read", args);
            assert!(refused(&answer), "{answer}");
            assert!(answer.to_string().contains("no version of it"), "{answer}");
        }
    }
    assert!(!refused(
        &served.call("workspace_read", json!({ "doc": page }))
    ));
}

#[test]
fn every_other_change_to_an_open_diary_is_refused() {
    let served = Served::new();
    let (book, page) = served.diary();
    let other = served.person().writes_doc("# Planes\n\nAlgo.\n");
    let outside = served.home.path().join("hoja.md");
    std::fs::write(&outside, "# Hoja\n\nAlgo.\n").unwrap();
    let picture = served.home.path().join("foto.txt");
    std::fs::write(&picture, "una foto").unwrap();
    served.person().opens_the_diary_to_agents(true);

    for (name, args) in [
        (
            "doc_annotate",
            json!({ "action": "archive", "docs": [page] }),
        ),
        (
            "doc_annotate",
            json!({ "action": "flag", "docs": [book], "reason": "obsolete", "body": "viejo" }),
        ),
        (
            "doc_organize",
            json!({ "action": "file", "docs": [book], "folder": "Personal" }),
        ),
        (
            "doc_organize",
            json!({ "action": "add_page", "docs": [other], "parent": book }),
        ),
        (
            "doc_organize",
            json!({ "action": "link_translation", "docs": [other], "parent": page, "lang": "en" }),
        ),
        ("doc_edit", json!({ "doc": page, "mode": "restore" })),
        (
            "doc_edit",
            json!({ "doc": page, "mode": "restore", "version": "0a1b2c3d" }),
        ),
        (
            "doc_edit_table",
            json!({ "doc": page, "action": "add_row" }),
        ),
        (
            "doc_edit",
            json!({ "doc": page, "mode": "rewrite", "content": "# Noviembre\n" }),
        ),
        (
            "doc_create",
            json!({ "page_of": book, "body": "# Hoja\n\nAlgo.\n" }),
        ),
        (
            "file_transfer",
            json!({ "action": "import_doc", "page_of": book, "path": outside.to_string_lossy() }),
        ),
        (
            "file_transfer",
            json!({ "action": "attach", "doc": page, "path": picture.to_string_lossy() }),
        ),
        (
            "doc_annotate",
            json!({ "action": "summarize", "docs": [book], "summary": "Paseos." }),
        ),
        (
            "doc_annotate",
            json!({ "action": "summarize", "docs": [page], "notes": "Leer antes." }),
        ),
    ] {
        let answer = served.call(name, args);
        assert!(refused(&answer), "{name}: {answer}");
        assert!(
            answer.to_string().contains("its words are theirs"),
            "{name}: {answer}"
        );
    }
    assert!(served.body(&page).contains("Paseo con Rina por el cerro."));
    let state = served.person().state();
    assert!(
        state
            .docs
            .values()
            .all(|one| !one.archived && one.flagged.is_none())
    );
    assert_eq!(state.docs.len(), 3, "no page was hung under the diary");
    assert!(
        state.agent_notes.is_empty(),
        "a note only agents read reached the diary"
    );
}

#[test]
fn a_list_of_names_or_a_translation_meets_the_same_door() {
    let served = Served::new();
    let (book, page) = served.diary();
    let other = served.person().writes_doc("# Planes\n\nAlgo.\n");
    served.person().opens_the_diary_to_agents(true);

    for (name, args) in [
        (
            "doc_annotate",
            json!({ "action": "flag", "docs": [book], "reason": "obsolete", "body": "viejo" }),
        ),
        (
            "doc_organize",
            json!({ "action": "file", "docs": [other, book], "folder": "Personal" }),
        ),
        (
            "doc_organize",
            json!({ "action": "remove_page", "docs": [page] }),
        ),
        (
            "doc_annotate",
            json!({ "action": "flag", "docs": [other], "reason": "duplicate_of", "instead": page, "body": "viejo" }),
        ),
        (
            "doc_create",
            json!({ "translation_of": page, "lang": "en", "body": "# November\n\nSome.\n" }),
        ),
    ] {
        let answer = served.call(name, args);
        assert!(refused(&answer), "{name}: {answer}");
        assert!(
            answer.to_string().contains("its words are theirs"),
            "{name}: {answer}"
        );
    }
    let state = served.person().state();
    assert!(
        state
            .docs
            .values()
            .all(|one| one.flagged.is_none() && one.folder.is_none()),
        "a list is refused whole, so the other document stays where it was"
    );
    assert_eq!(state.docs.len(), 3, "nothing joined the diary or left it");
}

#[test]
fn an_agent_never_writes_today_into_a_locked_book_by_naming_another_year() {
    let served = Served::new();
    let today = santiago_today();
    let (book, page) = served.person().writes_in_the_diary(today, "Hoy.");
    let last_year = today.checked_sub(jiff::Span::new().years(1)).unwrap();
    let (old_book, _) = served.person().writes_in_the_diary(last_year, "Antes.");
    served.person().locks_doc(&book);
    served.person().opens_the_diary_to_agents(true);

    let added = served.call(
        "doc_edit",
        json!({ "doc": old_book, "mode": "append", "content": "Jaime called." }),
    );

    assert!(refused(&added), "{added}");
    assert!(
        added
            .to_string()
            .contains("they unlock it, or bring it back from the archive"),
        "{added}"
    );
    assert!(!served.body(&page).contains("Jaime called."));
}

#[test]
fn a_note_an_agent_left_on_the_diary_before_reaches_no_reader() {
    let served = Served::new();
    let (book, page) = served.diary();
    served
        .person()
        .finds_an_old_note_on(&book, "Resumen viejo del diario");
    served
        .person()
        .finds_an_old_note_on(&page, "Resumen viejo del mes");
    served.person().opens_the_diary_to_agents(true);

    for (name, args) in [
        ("workspace_read", json!({ "doc": book })),
        ("workspace_read", json!({ "doc": page })),
        ("workspace_read", json!({ "doc": book, "view": "card" })),
        (
            "workspace_search",
            json!({ "mode": "folder", "scope": "either" }),
        ),
    ] {
        let said = served.call(name, args.clone());
        assert!(!refused(&said), "{name} {args}: {said}");
        assert!(
            !said.to_string().contains("Resumen viejo"),
            "{name} {args}: {said}"
        );
    }
}

// A body that says both marks is the diary to an agent: shut, it is a document that is not there.
#[test]
fn a_body_with_both_marks_is_kept_from_agents_as_the_diary() {
    let served = Served::new();
    let both = served.person().writes_doc(
        "---\ndiary: on\nbrainstorm: on\n---\n\n# Diario doble\n\nPaseo con Rina por el cerro.\n",
    );

    answered_as_missing(
        &served,
        "workspace_read",
        |doc| json!({ "doc": doc }),
        &both,
    );
    let found = served.call(
        "workspace_search",
        json!({ "query": "cerro", "scope": "either" }),
    );
    assert!(!refused(&found), "{found}");
    untold(&found);
    assert_eq!(found["structuredContent"]["docsTotal"], json!(0), "{found}");

    served.person().opens_the_diary_to_agents(true);
    let seen = served.call(
        "workspace_search",
        json!({ "query": "cerro", "scope": "either" }),
    );
    assert_eq!(seen["structuredContent"]["docsTotal"], json!(1), "{seen}");
}

#[test]
fn a_word_inside_a_documents_id_is_not_the_diary_told() {
    untold(&json!({ "text": "no document here is called \"xdiaryxx-0013\"" }));
}

#[test]
#[should_panic(expected = "diary reached the agent")]
fn the_diary_named_beside_an_id_is_still_told() {
    untold(&json!({ "text": "xdiaryxx-0013 is the diary" }));
}

struct Live {
    child: Child,
    asks: ChildStdin,
    answers: BufReader<ChildStdout>,
    asked: u64,
}

impl Live {
    fn on(served: &Served) -> Self {
        let mut child = served
            .mcp()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let asks = child.stdin.take().unwrap();
        let answers = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            asks,
            answers,
            asked: 0,
        }
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        self.asked += 1;
        let asked = json!({
            "jsonrpc": "2.0", "id": self.asked, "method": "tools/call",
            "params": { "name": name, "arguments": args },
        });
        writeln!(self.asks, "{asked}").unwrap();
        loop {
            let mut line = String::new();
            assert!(
                self.answers.read_line(&mut line).unwrap() > 0,
                "the server left"
            );
            let said: Value = serde_json::from_str(line.trim()).unwrap();
            if said["id"] == json!(self.asked) {
                return said["result"].clone();
            }
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn appends(doc: &str, words: &str) -> Value {
    json!({ "doc": doc, "mode": "append", "content": words })
}

fn files_under(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for one in std::fs::read_dir(root).into_iter().flatten().flatten() {
        match one.path() {
            at if at.is_dir() => found.extend(files_under(&at)),
            at => found.push(at),
        }
    }
    found.sort();
    found
}

#[test]
fn one_running_server_writes_as_soon_as_the_person_opens_the_diary() {
    let served = Served::new();
    let (_, page) = served
        .person()
        .writes_in_the_diary(santiago_today(), "Hoy.");
    served.person().opens_the_diary_to_agents(false);
    let mut live = Live::on(&served);

    let shut = live.call("doc_edit", appends("Diary", "Jaime shut."));
    served.person().opens_the_diary_to_agents(true);
    let open = live.call("doc_edit", appends("Diary", "Jaime open."));
    served.person().opens_the_diary_to_agents(false);
    let again = live.call("doc_edit", appends("Diary", "Jaime again."));

    assert!(refused(&shut), "{shut}");
    assert!(!refused(&open), "{open}");
    assert!(refused(&again), "{again}");
    let written = served.body(&page);
    assert!(written.contains("Jaime open."), "{written}");
    assert!(!written.contains("Jaime shut.") && !written.contains("Jaime again."));
}

#[test]
fn one_running_server_hears_the_diary_opened_on_another_computer() {
    let served = Served::new();
    let (_, page) = served
        .person()
        .writes_in_the_diary(santiago_today(), "Hoy.");
    served.person().opens_the_diary_to_agents(false);
    let aside = tempfile::tempdir().unwrap();
    let mut live = Live::on(&served);

    let shut = live.call("doc_edit", appends(&page, "Jaime shut."));
    served
        .person()
        .another_machine_does(tisty_core::Op::DiaryAgents { open: true }, aside.path());
    let open = live.call("doc_edit", appends(&page, "Jaime open."));

    assert!(refused(&shut), "{shut}");
    assert!(!refused(&open), "{open}");
    let written = served.body(&page);
    assert!(written.contains("Jaime open."), "{written}");
    assert!(!written.contains("Jaime shut."), "{written}");
}

#[test]
fn the_diarys_name_in_any_language_stands_for_the_book_once_open() {
    let served = Served::new();
    let (book, page) = served
        .person()
        .writes_in_the_diary(santiago_today(), "Paseo con Rina.");
    served.person().opens_the_diary_to_agents(true);

    for name in ["Diary", "diary", "Diario", "DIÁRIO", "Journal", " journal "] {
        let read = served.call("workspace_read", json!({ "doc": name }));
        assert!(!refused(&read), "{name}: {read}");
        assert!(read.to_string().contains(&book), "{name}: {read}");

        let words = format!("Jaime said {}.", name.trim());
        let added = served.call("doc_edit", appends(name, &words));
        assert!(!refused(&added), "{name}: {added}");
        assert_eq!(added["structuredContent"]["doc"], json!(page), "{added}");
        assert!(served.body(&page).contains(&words), "{name}");
    }
}

#[test]
fn a_document_of_the_persons_own_titled_as_the_diary_is_that_document() {
    let served = Served::new();
    let (book, page) = served
        .person()
        .writes_in_the_diary(santiago_today(), "Paseo con Rina.");
    let own = served.person().writes_doc("# Diary\n\nMy own.\n");
    served.person().opens_the_diary_to_agents(true);

    let read = served.call("workspace_read", json!({ "doc": "diary" }));
    let added = served.call("doc_edit", appends("Diary", "Into mine."));

    assert!(read.to_string().contains("My own."), "{read}");
    assert!(!read.to_string().contains(&book), "{read}");
    assert!(!refused(&added), "{added}");
    assert!(served.body(&own).contains("Into mine."));
    assert!(!served.body(&page).contains("Into mine."));
    let other = served.call("doc_edit", appends("Diario", "Into the book."));
    assert!(!refused(&other), "{other}");
    assert!(served.body(&page).contains("Into the book."));
}

#[test]
fn catching_up_names_the_diary_only_when_the_book_is_in_the_agents_sight() {
    let served = Served::new();
    let caught = || served.call("workspace_resume", json!({}));
    let silent = |when: &str| {
        let answer = caught();
        assert!(answer["structuredContent"].get("diary").is_none(), "{when}");
        untold(&answer);
    };

    served.person().opens_the_diary_to_agents(true);
    silent("open and not begun");
    served.person().opens_the_diary_to_agents(false);
    let (book, _) = served.diary();
    silent("shut");
    served
        .person()
        .sets_the_policy(tisty_core::policy::DIARY, json!({ "agents": "ask" }));
    silent("asking");
    served
        .person()
        .sets_the_policy(tisty_core::policy::DIARY, json!({ "agents": "open" }));

    let answer = caught();
    assert_eq!(
        answer["structuredContent"]["diary"],
        json!({ "doc": book, "title": "Diario 2026" }),
        "{answer}"
    );
    assert!(replied(&answer).contains("is open to you"), "{answer}");
}

#[test]
fn the_diarys_name_out_of_sight_answers_the_same_shut_asking_or_never_begun() {
    let never = Served::new();
    let shut = Served::new();
    shut.diary();
    shut.person().opens_the_diary_to_agents(false);
    let asking = Served::new();
    asking.diary();
    asking
        .person()
        .sets_the_policy(tisty_core::policy::DIARY, json!({ "agents": "ask" }));

    for name in ["Diary", "Diario", "Journal"] {
        for (tool, args) in [
            ("workspace_read", json!({ "doc": name })),
            ("doc_edit", appends(name, "Hola.")),
        ] {
            let unbegun = never.call(tool, args.clone());
            assert!(refused(&unbegun), "{unbegun}");
            assert!(
                unbegun
                    .to_string()
                    .contains("No diary is within your reach"),
                "{unbegun}"
            );
            for other in [&shut, &asking] {
                assert_eq!(
                    other.call(tool, args.clone()).to_string(),
                    unbegun.to_string(),
                    "{tool} {name}"
                );
            }
        }
    }
    assert!(never.person().state().docs.is_empty());
}

#[test]
fn an_open_diary_not_begun_is_left_for_the_person_to_start() {
    let served = Served::new();
    served.person().opens_the_diary_to_agents(true);

    for (tool, args) in [
        ("workspace_read", json!({ "doc": "Diary" })),
        ("doc_edit", appends("Diario", "Hola.")),
    ] {
        let answer = served.call(tool, args);
        assert!(refused(&answer), "{answer}");
        assert!(
            answer.to_string().contains("they have not begun it"),
            "{answer}"
        );
    }
    assert!(served.person().state().docs.is_empty());
    assert!(files_under(&served.docs_root()).is_empty());
}

#[test]
fn under_takes_the_heading_of_the_day_as_the_agent_read_it() {
    let served = Served::new();
    let today = santiago_today();
    let (book, page) = served.person().writes_in_the_diary(today, "Hoy.");
    served.person().opens_the_diary_to_agents(true);
    let spanish = tisty_core::diary::day_title(today, &tisty_core::diary::SPANISH);
    let english = tisty_core::diary::day_title(today, tisty_core::diary::words_for("en"));

    for (doc, under) in [
        (&page, spanish.clone()),
        (&page, format!("## {english}")),
        (&book, english.to_lowercase()),
    ] {
        let words = format!("Jaime under {under}.");
        let added = adds_under(&served, doc, Some(&under), &words);
        assert!(!refused(&added), "{under}: {added}");
        assert!(served.body(&page).contains(&words), "{under}");
    }
    assert_eq!(served.body(&page).matches("\n## ").count(), 1);
}

#[test]
fn a_heading_is_read_in_the_month_of_the_page_it_is_named_on() {
    let served = Served::new();
    let (_, old) = served.diary();
    let (_, page) = served
        .person()
        .writes_in_the_diary(santiago_today(), "Hoy.");
    served.person().opens_the_diary_to_agents(true);

    let added = adds_under(&served, &old, Some("## Sunday 15"), "Jaime back then.");

    assert!(!refused(&added), "{added}");
    assert_eq!(added["structuredContent"]["doc"], json!(old), "{added}");
    assert!(served.body(&old).contains("Jaime back then."));
    assert!(!served.body(&page).contains("Jaime back then."));
}

#[test]
fn a_heading_whose_weekday_is_not_that_date_s_writes_nothing() {
    let served = Served::new();
    let today = santiago_today();
    let (book, page) = served.person().writes_in_the_diary(today, "Hoy.");
    served.person().opens_the_diary_to_agents(true);
    let was = served.body(&page);
    let tomorrow = today.tomorrow().unwrap().weekday();
    let wrong = tisty_core::diary::words_for("en").weekdays
        [usize::from(tomorrow.to_monday_zero_offset().unsigned_abs())];

    for doc in [&page, &book] {
        let under = format!("{wrong} {}", today.day());
        let added = adds_under(&served, doc, Some(&under), "Jaime llamo.");
        assert!(refused(&added), "{added}");
        assert!(added.to_string().contains("is not a day"), "{added}");
        assert!(added.to_string().contains("Nothing was written"), "{added}");
    }
    assert_eq!(served.body(&page), was);
}

#[test]
fn a_book_whose_text_has_not_arrived_takes_nothing_and_no_second_one_begins() {
    let served = Served::new();
    let (book, page) = served
        .person()
        .writes_in_the_diary(santiago_today(), "Hoy.");
    served.person().opens_the_diary_to_agents(true);
    let at = tisty_core::docs::resolve(&served.docs_root(), &book).unwrap();
    let kept = std::fs::read(&at).unwrap();
    std::fs::remove_file(&at).unwrap();
    let files = files_under(&served.docs_root());
    let was = served.body(&page);

    for doc in [page.as_str(), "Diary"] {
        let added = served.call("doc_edit", appends(doc, "Jaime llamo."));
        assert!(refused(&added), "{doc}: {added}");
        assert!(
            added.to_string().contains("has not reached this computer"),
            "{doc}: {added}"
        );
    }
    assert_eq!(files_under(&served.docs_root()), files);
    assert_eq!(served.body(&page), was);
    assert_eq!(served.person().state().docs.len(), 2);

    std::fs::write(&at, kept).unwrap();
    let added = served.call("doc_edit", appends("Diary", "Jaime llamo."));
    assert!(!refused(&added), "{added}");
    assert!(served.body(&page).contains("Jaime llamo."));
}

#[test]
fn a_locked_or_archived_book_takes_nothing_and_no_second_one_begins() {
    for archived in [false, true] {
        let served = Served::new();
        let (book, page) = served
            .person()
            .writes_in_the_diary(santiago_today(), "Hoy.");
        let person = served.person();
        if archived {
            let id = person
                .state()
                .docs
                .values()
                .find(|one| one.file == book)
                .unwrap()
                .id;
            person.does(tisty_core::Op::DocArchive { id });
        } else {
            person.locks_doc(&book);
        }
        person.opens_the_diary_to_agents(true);

        let added = served.call("doc_edit", appends("Diary", "Jaime llamo."));

        assert!(refused(&added), "{archived}: {added}");
        assert!(!served.body(&page).contains("Jaime llamo."));
        assert_eq!(served.person().state().docs.len(), 2, "{archived}: {added}");
    }
}

fn archives(served: &Served, book: &str) {
    let person = served.person();
    let state = person.state();
    let id = state.docs.values().find(|one| one.file == book).unwrap().id;
    person.does(tisty_core::Op::DocArchive { id });
}

#[test]
fn this_years_book_put_away_is_never_passed_over_for_an_older_one() {
    let served = Served::new();
    let today = santiago_today();
    let last_year = today.checked_sub(jiff::Span::new().years(1)).unwrap();
    served.person().writes_in_the_diary(last_year, "Antes.");
    let (book, _) = served.person().writes_in_the_diary(today, "Hoy.");
    archives(&served, &book);
    served.person().opens_the_diary_to_agents(true);
    let held = served.person().state().docs.len();

    let added = served.call("doc_edit", appends("Diary", "Jaime llamo."));

    assert!(refused(&added), "{added}");
    assert!(replied(&added).contains("they unlock it, or bring it back"));
    assert!(!replied(&added).contains("doc_annotate"), "{added}");
    assert_eq!(served.person().state().docs.len(), held);
}

#[test]
fn catching_up_never_offers_a_diary_nothing_may_be_written_in() {
    for locked in [true, false] {
        let served = Served::new();
        let (book, _) = served
            .person()
            .writes_in_the_diary(santiago_today(), "Hoy.");
        match locked {
            true => served.person().locks_doc(&book),
            false => archives(&served, &book),
        }
        served.person().opens_the_diary_to_agents(true);

        let caught = served.call("workspace_resume", json!({}));
        assert!(
            caught["structuredContent"].get("diary").is_none(),
            "{caught}"
        );
    }
}

#[test]
fn a_document_titled_as_the_diary_never_hushes_that_it_is_open() {
    let served = Served::new();
    let (book, _) = served.diary();
    served.person().writes_doc("# Diary\n\nAlgo.\n");
    served.person().opens_the_diary_to_agents(true);

    let caught = served.call("workspace_resume", json!({}));

    assert_eq!(caught["structuredContent"]["diary"]["doc"], json!(book));
}

#[test]
fn a_page_read_before_the_diary_was_shut_says_who_opens_it() {
    let served = Served::new();
    let (_, page) = served.diary();
    served.person().opens_the_diary_to_agents(true);
    assert!(!refused(
        &served.call("workspace_read", json!({ "doc": page }))
    ));
    served.person().opens_the_diary_to_agents(false);

    let added = served.call("doc_edit", appends(&page, "Jaime llamo."));

    assert!(refused(&added), "{added}");
    assert!(replied(&added).contains("Settings › Agents › Door"));
    untold(&added);
}

#[test]
fn adding_to_last_years_book_never_begins_a_second_one_for_a_year_put_away() {
    let served = Served::new();
    let today = santiago_today();
    let last_year = today.checked_sub(jiff::Span::new().years(1)).unwrap();
    let (older, _) = served.person().writes_in_the_diary(last_year, "Antes.");
    let (book, _) = served.person().writes_in_the_diary(today, "Hoy.");
    archives(&served, &book);
    served.person().opens_the_diary_to_agents(true);
    let held = served.person().state().docs.len();

    let added = served.call("doc_edit", appends(&older, "Jaime llamo."));

    assert!(refused(&added), "{added}");
    assert!(replied(&added).contains("bring it back"), "{added}");
    assert_eq!(served.person().state().docs.len(), held);
}

#[test]
fn a_book_that_no_longer_says_it_is_the_diary_is_never_offered_as_it() {
    for open in [false, true] {
        let served = Served::new();
        let (book, _) = served.diary();
        served.person().rewrites_doc(&book, "# Diario\n\nYa no.\n");
        served.person().opens_the_diary_to_agents(open);

        let caught = served.call("workspace_resume", json!({}));

        assert!(
            caught["structuredContent"].get("diary").is_none(),
            "{open}: {caught}"
        );
    }
}

#[test]
fn a_new_diary_is_read_and_added_to_with_no_word_of_the_person_until_they_close_it() {
    let served = Served::new();
    let (_, page) = served
        .person()
        .writes_in_the_diary(santiago_today(), "Hoy.");

    let read = served.call("workspace_read", json!({ "doc": page }));
    let wrote = served.call("doc_edit", appends("Diary", "Jaime open."));
    served.person().opens_the_diary_to_agents(false);
    let shut = served.call("doc_edit", appends("Diary", "Jaime shut."));

    assert!(!refused(&read), "{read}");
    assert!(!refused(&wrote), "{wrote}");
    assert!(refused(&shut), "{shut}");
    let written = served.body(&page);
    assert!(written.contains("Jaime open.") && !written.contains("Jaime shut."));
}

#[test]
fn a_book_an_agent_begins_for_a_new_year_leaves_the_diary_as_open_as_it_was() {
    let served = Served::new();
    let last_year = santiago_today().saturating_sub(jiff::Span::new().years(1));
    served
        .person()
        .writes_in_the_diary(last_year, "Hace un a\u{f1}o.");

    let first = served.call("doc_edit", appends("Diary", "Jaime one."));
    let next = served.call("doc_edit", appends("Diary", "Jaime two."));

    assert!(!refused(&first), "{first}");
    assert!(!refused(&next), "{next}");
    let state = served.person().state();
    assert_eq!(
        state
            .docs
            .values()
            .filter(|one| one.diary && one.page_of.is_none())
            .count(),
        2
    );
    assert!(state.diary_open);
}

const LOOSE: &str = "# Diciembre\n\nPaseo con Rina hasta el faro.\n";

fn id_of(served: &Served, file: &str) -> Ulid {
    let state = served.person().state();
    state.docs.values().find(|one| one.file == file).unwrap().id
}

fn a_page_added_to_what_was_thrown_away(served: &Served, up: &str, body: &str) -> String {
    let up = id_of(served, up);
    let person = served.person();
    let aside = tempfile::tempdir().unwrap();
    person.another_machine_does(Op::DocTrash { id: up, with: None }, aside.path());
    let device = tisty_core::DeviceId(person.device());
    let made = tisty_core::docs::create(&served.docs_root(), &device, body).unwrap();
    person.does(Op::DocAdd {
        id: Ulid::generate(),
        d: tisty_core::event::DocAdd {
            file: made.id.clone(),
            order: "a1".into(),
            page_of: Some(up),
            said: Some(tisty_core::event::Said::of(body)),
            ..Default::default()
        },
    });
    made.id
}

fn a_loose_page_of_the_diary(served: &Served) -> String {
    let (book, _) = served.diary();
    served.person().opens_the_diary_to_agents(false);
    let page = a_page_added_to_what_was_thrown_away(served, &book, LOOSE);
    let state = served.person().state();
    let row = state.docs.values().find(|one| one.file == page).unwrap();
    assert_eq!(row.page_of, None);
    page
}

fn nothing_of_the_page(answer: &Value) {
    untold(answer);
    let said = person::without_ids(&answer.to_string());
    for word in ["Diciembre", "el faro"] {
        assert!(!said.contains(word), "{word} was told: {said}");
    }
}

fn left_out_of_every_listing(served: &Served, page: &str, linking: &str) {
    for (name, args) in [
        ("workspace_resume", json!({})),
        ("workspace_search", json!({})),
        (
            "workspace_search",
            json!({ "mode": "folder", "scope": "either" }),
        ),
        (
            "workspace_search",
            json!({ "mode": "folder", "scope": "archive" }),
        ),
        (
            "workspace_search",
            json!({ "query": "faro", "scope": "either" }),
        ),
        (
            "workspace_search",
            json!({ "query": "faro", "scope": "archive" }),
        ),
        (
            "workspace_read",
            json!({ "doc": linking, "view": "links", "links": "all" }),
        ),
    ] {
        let searching = args.get("query").is_some();
        let answer = served.call(name, args);
        assert!(!refused(&answer), "{name}: {answer}");
        nothing_of_the_page(&answer);
        if searching {
            assert_eq!(
                answer["structuredContent"]["docsTotal"],
                json!(0),
                "{answer}"
            );
        }
        if name != "workspace_read" {
            assert!(!answer.to_string().contains(page), "{name}: {answer}");
        }
    }
    let listed = served.ask("resources/list", json!({}));
    nothing_of_the_page(&listed);
    assert!(!listed.to_string().contains(page), "{listed}");
    let caught = served.call("workspace_resume", json!({}));
    assert_eq!(
        caught["structuredContent"]["counts"]["docs"],
        json!(1),
        "{caught}"
    );
}

#[test]
fn a_loose_page_of_the_diary_keeps_its_place_at_every_tool() {
    let served = Served::new();
    let page = a_loose_page_of_the_diary(&served);

    every_tool_answers_as_missing(&served, &page);

    assert!(served.body(&page).contains("hasta el faro."));
    assert!(!served.body(&page).contains("Hola."));
    assert!(served.person().state().agent_notes.is_empty());
}

#[test]
fn a_loose_page_of_the_diary_keeps_its_place_in_every_listing_and_count() {
    let served = Served::new();
    served.call("workspace_resume", json!({}));
    let page = a_loose_page_of_the_diary(&served);
    let linking = served
        .person()
        .writes_doc(&format!("# Planes\n\n[hoja](tisty:doc/{page})\n"));

    left_out_of_every_listing(&served, &page, &linking);

    let id = id_of(&served, &page);
    served.person().does(Op::DocArchive { id });
    assert!(served.person().state().docs[&id].archived);
    left_out_of_every_listing(&served, &page, &linking);

    served.person().opens_the_diary_to_agents(true);
    let found = served.call(
        "workspace_search",
        json!({ "query": "faro", "scope": "archive" }),
    );
    let links = served.call(
        "workspace_read",
        json!({ "doc": linking, "view": "links", "links": "all" }),
    );
    served.person().does(Op::DocUnarchive { id });
    let caught = served.call("workspace_resume", json!({}));

    assert_eq!(found["structuredContent"]["docsTotal"], json!(1), "{found}");
    assert!(links.to_string().contains("Diciembre"), "{links}");
    assert_eq!(
        caught["structuredContent"]["counts"]["docs"],
        json!(2),
        "{caught}"
    );
}

#[test]
fn a_loose_page_of_an_open_diary_is_as_any_document() {
    let served = Served::new();
    let page = a_loose_page_of_the_diary(&served);
    served.person().opens_the_diary_to_agents(true);

    let read = served.call("workspace_read", json!({ "doc": page }));
    let edited = served.call(
        "doc_edit",
        json!({ "doc": page, "mode": "patch", "old": "Paseo", "content": "Vuelta" }),
    );

    assert!(read.to_string().contains("hasta el faro."), "{read}");
    assert!(!refused(&edited), "{edited}");
    assert!(served.body(&page).contains("Vuelta con Rina"));
}

#[test]
fn a_page_of_a_plain_document_that_was_thrown_away_is_still_found() {
    let served = Served::new();
    served.diary();
    served.person().opens_the_diary_to_agents(false);
    let plan = served.person().writes_doc("# Planes\n\nAlgo.\n");
    let note = a_page_added_to_what_was_thrown_away(&served, &plan, "# Hoja\n\nUn farol.\n");

    let found = served.call(
        "workspace_search",
        json!({ "query": "farol", "scope": "either" }),
    );
    let read = served.call("workspace_read", json!({ "doc": note }));

    assert_eq!(found["structuredContent"]["docsTotal"], json!(1), "{found}");
    assert!(read.to_string().contains("Un farol."), "{read}");
}
