use super::*;

fn home() -> PathBuf {
    std::env::temp_dir().join("home")
}

fn unset(_: &str) -> Option<PathBuf> {
    None
}

fn leads(said: &str, env: &dyn Fn(&str) -> Option<PathBuf>) -> Option<Leads> {
    Suggested::read(said).expect(said).leads(&home(), env)
}

fn placed(id: &str, at: PathBuf, uses: &[PlaceUse]) -> Placed {
    Placed {
        id: id.to_owned(),
        title: "Notes".to_owned(),
        kind: PlaceKind::Folder,
        uses: uses.to_vec(),
        real: at.clone(),
        at,
        suggested: None,
        distro: None,
        endings: Vec::new(),
    }
}

#[test]
fn a_suggestion_starts_at_home_or_at_what_a_variable_says() {
    let elsewhere = std::env::temp_dir().join("elsewhere");
    let set = |name: &str| (name == "CODEX_HOME").then(|| elsewhere.clone());
    let to = |at: PathBuf| Some(Leads::To(at));

    assert_eq!(leads("{home}", &unset), to(home()));
    assert_eq!(leads("{home}/.codex", &unset), to(home().join(".codex")));
    let codex = "{env:CODEX_HOME|{home}/.codex}/skills";
    assert_eq!(
        leads(codex, &unset),
        to(home().join(".codex").join("skills"))
    );
    assert_eq!(leads(codex, &set), to(elsewhere.join("skills")));
    assert_eq!(
        leads("{env:GEMINI_CLI_HOME|{home}}/.gemini", &unset),
        to(home().join(".gemini"))
    );
    assert_eq!(leads("{env:NOWHERE}/x", &unset), None);
    let relative = |_: &str| Some(PathBuf::from("not/whole"));
    assert_eq!(leads(codex, &relative), leads(codex, &unset));
}

#[test]
fn a_star_ends_the_last_name_and_has_letters_before_it() {
    assert_eq!(
        leads("{home}/.copilot-*", &unset),
        Some(Leads::Among(home(), ".copilot-".to_owned()))
    );
    for no in [
        "{home}/*",
        "{home}/.*",
        "{home}/a*/b",
        "{home}/a*b",
        "{home}/a**",
        "{env:X|{home}/a*}",
        "{env:X|{home}/a*}/b",
    ] {
        assert_eq!(Suggested::read(no), None, "{no}");
    }
}

#[test]
fn a_suggestion_that_goes_up_or_elsewhere_is_none() {
    for no in [
        "",
        "home",
        "/etc",
        "C:/x",
        "{home}x",
        "{home}/",
        "{home}//x",
        "{home}/../x",
        "{home}/./x",
        "{home}/x.",
        "{home}/x ",
        "{home}/a\\b",
        "{home}/a:b",
        "{home}/~",
        "{home}/{home}",
        "{home}/a\u{202e}b",
        "{env:}",
        "{env:low}",
        "{env:1A}",
        "{env:A",
        "{env:A|}",
        "{env:A|/etc}",
        "{env:A|{env:B}}",
        "{env:A|{home}/../x}",
    ] {
        assert_eq!(Suggested::read(no), None, "{no}");
    }
}

#[test]
fn a_name_is_the_plugins_and_an_id_says_where_it_was_found() {
    for yes in ["codex", "a", "my-notes-2"] {
        assert!(names(yes), "{yes}");
    }
    let long = "a".repeat(33);
    for no in ["", "Codex", "2a", "-a", "a-", "a_b", "a@b", "ñ", &long] {
        assert!(!names(no), "{no}");
    }
    assert_eq!(id_of("codex", None, None), "codex");
    assert_eq!(id_of("codex", Some("Ubuntu"), None), "codex@Ubuntu");
    assert_eq!(
        id_of("copilot", None, Some(".copilot-work")),
        "copilot@.copilot-work"
    );
    let far = id_of("codex", Some(&"x".repeat(90)), None);
    assert!(far.chars().count() <= LONGEST_ID && far.starts_with("codex@"));
    assert_ne!(
        far,
        id_of("codex", Some(&format!("{}y", "x".repeat(90))), None)
    );
}

#[test]
fn it_moved_when_its_variable_came_changed_or_went() {
    let one = std::env::temp_dir().join("one");
    let set = |_: &str| Some(one.clone());
    let told = |at: &str| {
        Some(Told {
            name: "codex".to_owned(),
            at: at.to_owned(),
            inside: false,
        })
    };
    let usual = Placed {
        suggested: told("{env:CODEX_HOME|{home}/.codex}"),
        ..placed("codex", home().join(".codex"), &[])
    };
    assert!(!usual.moved(&home(), &unset));
    assert!(usual.moved(&home(), &set));

    let said = Placed {
        suggested: told("{env:CODEX_HOME}"),
        ..placed("codex", one.clone(), &[])
    };
    assert!(!said.moved(&home(), &set));
    assert!(said.moved(&home(), &unset));

    let found = Placed {
        suggested: told("{home}/.copilot-*"),
        ..placed("copilot@.copilot-work", home().join(".copilot-work"), &[])
    };
    assert!(!found.moved(&home(), &unset));
    assert!(!placed("x", one.clone(), &[]).moved(&home(), &set));
}

#[test]
fn what_a_place_may_do_grows_only_in_the_same_folder() {
    let mut all = Places::default();
    let (here, there) = (home().join("a"), home().join("b"));
    all.keep(placed("notes", here.clone(), &[PlaceUse::Read]));
    all.keep(placed("notes", here, &[PlaceUse::Out]));
    assert_eq!(
        all.get("notes").unwrap().uses,
        [PlaceUse::Out, PlaceUse::Read]
    );
    all.keep(placed("notes", there, &[PlaceUse::Out]));
    assert_eq!(all.get("notes").unwrap().uses, [PlaceUse::Out]);
    assert_eq!(all.iter().count(), 1);

    // Files the person let it write, and then a folder of that same name.
    let there = all.get("notes").unwrap().clone();
    all.keep(Placed {
        kind: match there.kind {
            PlaceKind::Folder => PlaceKind::Files,
            PlaceKind::Files => PlaceKind::Folder,
        },
        uses: vec![PlaceUse::Read],
        ..there
    });
    assert_eq!(all.get("notes").unwrap().uses, [PlaceUse::Read]);
    assert!(all.forget("notes") && !all.forget("notes"));
}

#[test]
fn there_is_an_end_to_how_many_and_one_kept_anew_takes_no_room() {
    let mut all = Places::default();
    for one in 0..MOST_PLACES {
        all.keep(placed(&format!("p{one}"), home(), &[]));
    }
    assert!(all.fits(&[placed("p1", home(), &[])]));
    assert!(!all.fits(&[placed("more", home(), &[])]));
}

fn of(said: &[&str]) -> Vec<String> {
    endings(said.iter().copied()).unwrap()
}

#[test]
fn endings_are_kept_small_without_their_dot_and_once_and_an_odd_one_is_none() {
    assert_eq!(of(&["MD", ".md", "tar.gz"]), ["md", "tar.gz"]);
    assert_eq!(of(&[]), [""; 0]);
    for odd in [
        "",
        ".",
        "md, and nothing else",
        "*",
        "a/b",
        "m\u{202e}d",
        "m\nd",
    ] {
        assert_eq!(endings(["md", odd]), None, "{odd:?}");
    }
}

#[test]
fn a_file_has_an_ending_whatever_its_letters_and_a_name_that_is_only_that_has_none() {
    let all = of(&["md", "tar.gz"]);
    for name in ["One.md", "ONE.MD", "a.b.md", "x.tar.gz"] {
        assert!(ends_in(&all, name), "{name}");
    }
    for name in ["One.txt", "amd", "md", ".md", "x.gz", "One.md.bak"] {
        assert!(!ends_in(&all, name), "{name}");
    }
    assert!(ends_in(&[], "One.txt"));
}

#[test]
fn a_place_brings_what_the_person_read_last_and_one_of_before_brings_any() {
    let at = home().join("notes");
    let with = |uses: &[PlaceUse], said: &[&str]| Placed {
        endings: of(said),
        ..placed("notes", at.clone(), uses)
    };
    let mut all = Places::default();
    all.keep(with(&[PlaceUse::In], &["md"]));
    all.keep(with(&[PlaceUse::Read], &[]));
    let now = all.get("notes").unwrap();
    assert_eq!(now.endings, ["md"], "to read it says nothing of what comes");
    assert!(now.brings(&of(&["md"])));
    assert!(!now.brings(&of(&["md", "txt"])) && !now.brings(&[]));

    all.keep(with(&[PlaceUse::In], &["txt"]));
    assert_eq!(all.get("notes").unwrap().endings, ["txt"]);

    let before =
        r#"{"id":"notes","title":"Notes","kind":"folder","uses":["in"],"at":"/n","real":"/n"}"#;
    let before: Placed = serde_json::from_str(before).unwrap();
    assert!(before.brings(&[]) && before.brings(&of(&["md"])));
    let kept = serde_json::to_string(&before).unwrap();
    assert!(!kept.contains("endings"), "{kept}");
}
