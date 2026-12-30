use super::attack::{fastest, slow};
use super::*;

fn hides(desk: &mut Desk, title: &str) -> (TaskId, DocId) {
    let task = desk.task(title);
    desk.say(Op::TaskHide { id: task });
    let doc = desk.paged(task, None, "quokkafile-0001", "Nothing.\n");
    (task, doc)
}

fn told_in(desk: &Desk, body: &str) -> String {
    let mut desk = Desk {
        home: tempfile::tempdir().unwrap(),
        events: desk.events.clone(),
        clock: desk.clock,
    };
    std::fs::create_dir_all(desk.paths().docs()).unwrap();
    let doc = desk.doc("open-0001", "Open", body);
    everything(&desk.about(About::Doc(doc)).unwrap())
}

#[test]
fn an_author_named_as_their_own_document_is_told_without_going_round_forever() {
    let mut desk = Desk::new();
    for (file, name) in [
        ("loop-0001", "[[Loop]]"),
        ("loop-0002", "[x](tisty:doc/loop-0002)"),
        ("loop-0003", "[x][y]"),
    ] {
        let doc = desk.doc_by(file, "Loop", "[[Loop]] and more\n", Some(name));

        let said = desk.about(About::Doc(doc)).unwrap();

        assert!(said.words.starts_with("# Document by "), "{}", said.words);
    }
}

#[test]
fn what_is_hidden_is_not_named_however_a_link_to_it_is_written() {
    let mut desk = Desk::new();
    let (task, _) = hides(&mut desk, "Quokka plan");
    let file = "quokkafile-0001";
    for link in [
        format!("[Quokka plan](tisty:doc/{file})"),
        format!("[Quokka plan](TISTY:doc/{file})"),
        format!("[Quokka plan](<tisty:doc/{file}>)"),
        format!("[Quokka plan](\n  tisty:doc/{file})"),
        format!("[a](tisty:doc/{file} \"The quokka (March) quokka\")"),
        format!("![Quokka\nplan](tisty:doc/{file})"),
        format!("[Quokka plan][1]\n\n[1]: tisty:doc/{file} \"Quokka\""),
        format!(
            "[1][Quokka  Plan] [quokka plan] [Quokka plan][]\n\n[quokka plan]: <tisty:doc/{file}>"
        ),
        format!("[Quokka plan][1]\n\n> [1]:\n> tisty:task/{task}\n> 'Quokka'")
            .replace("\n> tisty", "\ntisty"),
        format!("<a href=\"tisty:doc/{file}\">Quokka plan</a>"),
        format!("<A class=x HREF = 'tisty:doc/{file}'>Quokka plan</A>"),
        format!("<a href=tisty:doc/{file}>Quokka plan</a>"),
        format!("<tisty:doc/{file}>"),
        format!("see tisty:doc/{file}, and"),
        format!("tisty://task/Quokka plan?id={task}"),
        format!("`tisty:doc/{file}`"),
    ] {
        let all = told_in(&desk, &format!("Before {link} after\n\nLast line\n"));
        let low = all.to_lowercase();

        assert!(!low.contains("quokka"), "{link}\n{all}");
        assert!(!all.contains(&task.to_string()), "{link}\n{all}");
        assert!(all.contains("something out of sight"), "{link}\n{all}");
        assert!(all.contains("Before "), "{link}\n{all}");
        assert!(all.contains("Last line"), "{link}\n{all}");
    }
}

#[test]
fn what_may_be_told_stays_as_it_was_written() {
    let mut desk = Desk::new();
    let task = desk.task("Shown");
    let body = format!(
        "[Shown](tisty:task/{task}) [Shown][1] <a href=\"tisty:task/{task}\">Shown</a>\n\n\
         [1]: tisty:task/{task} \"Shown\"\n\n\
         `[title](tisty:doc/)` tisty:task/{task}. [web](https://a.example/b_(c)) a[0][1] [ ] (x)\n"
    );
    let doc = desk.doc("open-0001", "Open", &body);

    let words = desk.about(About::Doc(doc)).unwrap().words;

    assert!(words.ends_with(&body), "{words}");
}

#[test]
fn a_link_to_another_persons_document_keeps_an_address_that_says_nothing() {
    let mut desk = Desk::new();
    let theirs = desk.doc_by("numbat-0001", "Numbat", "Hi.\n", Some("Ana"));

    let all = told_in(
        &desk,
        "[Numbat](tisty:doc/numbat-0001) and tisty:doc/numbat-0001 and [Numbat][n]\n\n[n]: tisty:doc/numbat-0001\n",
    );

    assert!(!all.to_lowercase().contains("numbat"), "{all}");
    let linked = format!("[something of another person](tisty:doc/{theirs})");
    assert!(all.contains(&linked), "{all}");
}

#[test]
fn a_text_of_nothing_but_openings_is_read_to_its_end() {
    let mut desk = Desk::new();
    hides(&mut desk, "Quokka plan");
    for part in [
        "](",
        "[",
        "[](",
        "[a]:",
        "[x](tisty:doc/quokkafile-0001",
        "<a ",
        "<a href=\"tisty:doc/quokkafile-0001\">",
        "tisty:",
        "tisty://doc/",
        "[a][b]",
    ] {
        let body = format!(
            "{}\n\n[a]: tisty:doc/quokkafile-0001\n",
            part.repeat(60_000 / part.len())
        );
        let gated = desk.asked(|asking| {
            let gate = Gate::new(asking, About::Doc(Ulid::generate()));
            gate.whole(&body)
        });
        assert!(!gated.contains("quokkafile"), "{part}");
    }
}

#[test]
fn a_copy_the_person_hid_is_not_told_through_the_one_that_shows_it() {
    let mut desk = Desk::new();
    let shown = desk.task("Shown");
    let copy = desk.task("Quokka copy");
    let doc = desk.doc(
        "open-0001",
        "Open",
        &format!("[Quokka copy](tisty:task/{copy})\n"),
    );
    let (paths, mut state) = (desk.paths(), desk.state());
    let ask = |state: &State, about| {
        let asking = Asking {
            paths: &paths,
            state,
            me: &me(),
            zone: &TimeZone::UTC,
        };
        context(&asking, about)
    };
    state.tasks.get_mut(&copy).unwrap().twin_of = Some(shown);
    assert!(ask(&state, About::Task(copy)).is_ok());

    state.tasks.get_mut(&copy).unwrap().hidden = true;

    assert_eq!(
        ask(&state, About::Task(copy)).unwrap_err(),
        Refused::KeptFromAgents
    );
    let all = everything(&ask(&state, About::Doc(doc)).unwrap());
    assert!(!all.contains("Quokka"), "{all}");
}

#[test]
fn a_task_said_not_to_be_done_is_neither_done_nor_open() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    let doc = desk.doc("open-0001", "Open", &format!("[Work](tisty:task/{task})\n"));
    let entry = desk.note(task, "It is no longer needed.");
    let mut said = crate::event::Resolve::new(entry);
    said.drop = true;
    desk.say(Op::TaskResolve { id: task, d: said });

    let told = desk.about(About::Doc(doc)).unwrap();

    let index = told.index.unwrap();
    assert!(index.contains("\"Work\", said not to be done"), "{index}");
    let memory = told.memory.unwrap();
    assert!(memory.contains("did: \"said not to be done\""), "{memory}");
    assert!(!memory.contains("\nopen:"), "{memory}");
}

#[test]
fn a_kind_cut_from_the_trail_to_make_room_is_told_as_the_last_of_its_kind() {
    let mut desk = Desk::new();
    let task = desk.task("Work");
    desk.refers(
        task,
        "ticket",
        "https://acme.atlassian.net/browse/PAY-120",
        "PAY-120",
    );
    for nth in 0..10 {
        desk.note(task, &format!("Note {nth} {}", "word ".repeat(18)));
    }
    for nth in 0..8 {
        desk.decides(task, &format!("Decision {nth} {}", "word ".repeat(45)));
        desk.step(task, &format!("Step {nth} {}", "word ".repeat(18)));
    }

    let memory = desk.about(About::Task(task)).unwrap().memory.unwrap();

    assert!(chars(&memory) <= MEMORY_AT_MOST, "{memory}");
    assert!(section(&memory, "trail").len() < 11, "{memory}");
    assert!(memory.contains("last:\n  ticket: "), "{memory}");
}

#[test]
fn the_outline_of_a_huge_document_gives_the_lines_it_has_on_the_disk() {
    let mut desk = Desk::new();
    hides(&mut desk, "Quokka plan");
    let key = format!(
        "-----BEGIN PRIVATE KEY-----\n{}-----END PRIVATE KEY-----\n",
        "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC7\n".repeat(20)
    );
    let body = format!(
        "# First\n\n{key}\n[Quokka\nplan](tisty:doc/quokkafile-0001)\n\n## Second\n\n{}\n# Third\n\nEnd\n",
        "A line of words.\n".repeat(3_000)
    );
    let at = |title: &str| body.lines().position(|one| one == title).unwrap() + 1;
    let doc = desk.doc("huge-0001", "Huge", &body);

    let words = desk.about(About::Doc(doc)).unwrap().words;

    for title in ["## Second", "# Third"] {
        let named = title.trim_start_matches(['#', ' ']);
        let line = format!("- {named} (lines {}-", at(title));
        assert!(words.contains(&line), "{line}\n{words}");
    }
    assert!(!words.contains("MIIEvQ") && !words.contains("Quokka"));
}

#[test]
fn a_link_that_is_told_leads_to_nothing_kept_from_agents() {
    let mut desk = Desk::new();
    let (task, doc) = hides(&mut desk, "Quokka plan");
    let shown = desk.doc("shown-0001", "Shown", "Nothing.\n");
    let file = "quokkafile-0001";
    for at in [
        format!("tisty:doc/{file}"),
        format!("tisty:doc/{file}#part"),
        format!("tisty:doc/{doc}"),
        format!("tisty:task/{task}"),
        format!("tisty://doc/Any words?id={file}"),
        format!("tisty://task?id={task}"),
        "tisty:doc/quokkafile&#45;0001".to_owned(),
        "tisty&#58;doc/quokkafile%2D0001".to_owned(),
    ] {
        let body = format!(
            "[a]({at}) ![b](<{at}>) [c][1] <{at}> {at} <a href=\"{at}\">d</a> [[{file}]] \
             [e](tisty:doc/shown-0001)\n\n[1]: {at}\n"
        );
        let told = desk.asked(|asking| {
            let told = Gate::new(asking, About::Doc(shown)).whole(&body);
            (attack_again::leads_away(asking, &told), told)
        });
        assert!(!told.0, "{at}\n{}", told.1);
    }
    let kept = "[e](tisty:doc/shown-0001) [[shown-0001]]\n";
    let told = desk.asked(|asking| Gate::new(asking, About::Doc(shown)).whole(kept));
    assert_eq!(told, kept);
}

#[test]
fn the_id_and_the_file_of_what_is_kept_from_agents_are_nowhere_in_what_is_told() {
    let mut desk = Desk::new();
    let (task, doc) = hides(&mut desk, "Quokka plan");
    for mark in [
        task.to_string(),
        doc.to_string(),
        "quokkafile-0001".to_owned(),
    ] {
        for around in [
            "X",
            "aXb",
            "%20X",
            "x_X_x",
            "`X`",
            "[[X|words]]",
            "https://example.com/?next=%20X&b",
            "éXé",
            "[X](https://example.com/X)",
        ] {
            for mark in [mark.clone(), mark.to_uppercase(), mark.to_lowercase()] {
                let line = around.replace('X', &mark);
                let all = told_in(&desk, &format!("Before\n\n{line}\n\nLast line\n"));
                let low = all.to_lowercase();

                assert!(!low.contains(&mark.to_lowercase()), "{line}\n{all}");
                assert!(all.contains("Last line"), "{line}\n{all}");
            }
        }
    }
}

#[test]
fn a_hidden_file_written_in_two_pieces_is_not_joined_where_it_is_told() {
    let mut desk = Desk::new();
    hides(&mut desk, "Quokka plan");
    let task = desk.task("Seen");
    for name in [
        "quokka\u{200b}file-0001",
        "[quokka](https://a.b/)file-0001",
        "quokka**file-0001",
        "quokka<b>file-0001",
    ] {
        let text = format!("See {name} and password: {PASSWORD}");
        desk.note(task, &text);
        desk.decides(task, &text);
        desk.step(task, &text);
        desk.describes(task, &text);

        let all = everything(&desk.about(About::Task(task)).unwrap());

        assert!(!all.contains("quokkafile-0001"), "{name}\n{all}");
        assert!(!all.contains(PASSWORD), "{name}\n{all}");
    }
}

#[test]
fn the_rest_of_a_paragraph_that_names_a_hidden_file_is_told() {
    let mut desk = Desk::new();
    hides(&mut desk, "Quokka plan");

    let all = told_in(
        &desk,
        "This replaces quokkafile-0001, and the total goes at the bottom.\n",
    );

    let told = "This replaces something out of sight and the total goes at the bottom.\n";
    assert!(all.contains(told), "{all}");
}

#[test]
fn a_file_whose_name_begins_as_a_hidden_one_is_still_told() {
    let mut desk = Desk::new();
    let task = desk.task("Quokka plan");
    desk.say(Op::TaskHide { id: task });
    desk.paged(task, None, "dev_a-1000", "Nothing.\n");
    desk.doc("dev_a-10001", "Shown", "Nothing.\n");
    let line = "[Shown](tisty:doc/dev_a-10001)";

    let all = told_in(&desk, &format!("{line}\n"));

    assert!(all.contains(line), "{all}");
}

#[test]
fn what_the_person_wrote_in_their_own_words_is_told_as_they_wrote_it() {
    let mut desk = Desk::new();
    hides(&mut desk, "Quokka merger");
    let body = "Quokka merger closes in May. See [[Quokka merger]].\n";

    let doc = desk.doc("open-0001", "About the Quokka merger", body);
    let said = desk.about(About::Doc(doc)).unwrap();

    assert!(said.words.ends_with(body), "{}", said.words);
    assert!(
        said.words
            .starts_with("# Document: About the Quokka merger\n")
    );
    assert_eq!(said.index, None);
}

const PASSWORD: &str = "Tr0ub4dor9xQz7Lm";

#[test]
fn a_secret_goes_with_the_hidden_name_that_told_it_apart() {
    let mut desk = Desk::new();
    hides(&mut desk, "Quokka password");
    let link = "[Quokka password](tisty:doc/quokkafile-0001)";
    for body in [
        format!("{link}: |\n  {PASSWORD}\n"),
        format!("[password](tisty:doc/quokkafile-0001):\n{PASSWORD}\n"),
        format!("{link}: {PASSWORD}, api_key=sk-live-51Hq8ZtKe9vRb2Xn7Wp4Lm\n"),
        format!("{link}: {PASSWORD}\n"),
    ] {
        let all = told_in(&desk, &format!("Before\n\n{body}\nLast line\n"));

        assert!(!all.contains(PASSWORD), "{body}\n{all}");
        assert!(all.contains("Last line"), "{body}\n{all}");
    }
}

#[test]
fn a_secret_only_a_page_would_show_is_hidden_beside_another_or_a_lone_mark() {
    let desk = Desk::new();
    for line in [
        format!("pass<b>word</b>: {PASSWORD} (a < b)"),
        format!(
            "<i title=\"api_key=sk-live-51Hq8ZtKe9vRb2Xn7Wp4Lm\">x</i> pass<b></b>word: {PASSWORD}"
        ),
    ] {
        let all = told_in(&desk, &format!("Before\n\n{line}\n"));

        assert!(!all.contains(PASSWORD), "{line}\n{all}");
        assert!(!all.contains("51Hq8ZtKe9"), "{line}\n{all}");
    }
}

#[test]
fn a_link_as_a_tag_ends_where_its_own_tag_closes() {
    let mut desk = Desk::new();
    hides(&mut desk, "Quokka merger");
    let body = "<a href=\"tisty:doc/quokkafile-0001\"><abbr>Quokka</abbr> merger</a> after\n";

    let all = told_in(&desk, body);

    assert!(!all.contains("merger"), "{all}");
    assert!(all.contains(" after"), "{all}");

    let body = "<audio src=\"files/a.mp3\"> between <a href=\"https://example.com/\">b</a>\n";
    assert_eq!(labels::bare(body), " between b\n");
}

#[test]
fn an_address_ends_where_the_text_around_it_goes_on() {
    let mut desk = Desk::new();
    desk.doc("shown-0001", "Shown", "Nothing.\n");
    for around in ["«X»", "“X”", "X…", "_X_", "~~X~~", "X, y", "X、次"] {
        let line = around.replace('X', "tisty:doc/shown-0001");
        let all = told_in(&desk, &format!("Look {line}\n"));

        assert!(all.contains(&line), "{line}\n{all}");
        assert!(all.contains("Shown"), "{line}\n{all}");
        assert!(!all.contains("something out of sight"), "{line}\n{all}");
    }
}

#[test]
fn a_web_address_keeps_the_bracket_it_opened() {
    let desk = Desk::new();
    let at = "https://en.wikipedia.org/wiki/Rust_(language)";

    let mut desk = desk;
    let doc = desk.doc("open-0001", "Open", &format!("Read ({at}).\n"));
    let index = desk.about(About::Doc(doc)).unwrap().index.unwrap();

    assert!(index.contains(at), "{index}");
    assert!(!index.contains(&format!("{at})")), "{index}");
}

#[test]
fn a_secret_below_its_name_is_hidden_within_a_quote_too() {
    let desk = Desk::new();
    for body in [
        format!("> password:\n> {PASSWORD}\n"),
        format!("**password**:\n{PASSWORD}\n"),
        format!("> **password**: |\n>   {PASSWORD}\n"),
    ] {
        let all = told_in(&desk, &body);

        assert!(!all.contains(PASSWORD), "{body}\n{all}");
    }
}

#[test]
fn what_is_read_grows_as_the_text_does() {
    let desk = Desk::new();
    let mut all = Vec::new();
    for part in ["](", "[", "[[", "<", "< ", "</a>", "tisty:", "&", "[a][b]"] {
        let said = slow([40_000, 160_000], |size| {
            let body = format!("{}>\n", part.repeat(size / part.len()));
            desk.asked(|asking| {
                let gate = Gate::new(asking, About::Doc(Ulid::generate()));
                fastest(|| drop(gate.whole(&body)))
            })
        });
        all.extend(said.map(|said| format!("{part:?}: {said}")));
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}
