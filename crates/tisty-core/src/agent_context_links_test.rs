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
        "[[Quokka plan]] and [[ quokka PLAN ]]".to_owned(),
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
    let begun = std::time::Instant::now();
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
            part.repeat(300_000 / part.len())
        );
        let gated = desk.asked(|asking| {
            let gate = Gate::new(asking, About::Doc(Ulid::generate()));
            gate.whole(&body)
        });
        assert!(!gated.contains("quokkafile"), "{part}");
        assert!(begun.elapsed().as_secs() < 60, "{part}");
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
