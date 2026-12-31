use super::super::answers::{On, Repeat, Row, Times};
use super::*;
use crate::agents::hook_run::{AGENT_VAR, EVENT_VAR};
use std::path::Path;

fn line(name: &str) -> Line {
    Line {
        name: name.to_string(),
        vars: BTreeMap::new(),
        answers: Vec::new(),
        about: None,
    }
}

fn of(lines: Vec<Line>) -> Manner {
    Manner {
        lines,
        ..Manner::default()
    }
}

#[test]
fn every_line_has_a_plain_name_of_its_own() {
    assert!(of(vec![line("first"), line("second-2")]).fits());
    assert!(!of(vec![line("first"), line("first")]).fits());
    for name in ["", "-a", "A", "a b", "a:b", "a/b", "a.b"] {
        assert!(!of(vec![line(name)]).fits(), "{name:?}");
    }
}

#[test]
fn no_variable_says_where_code_is_loaded_from_unless_the_person_sees_it_kept() {
    let with = |name: &str| {
        let mut one = line("a");
        one.vars.insert(name.to_string(), "x".to_string());
        of(vec![one]).fits()
    };
    assert!(with("APP_EVENT"));
    for name in [
        "PATH",
        "NODE_OPTIONS",
        "BASH_ENV",
        "LD_PRELOAD",
        "DYLD_INSERT_LIBRARIES",
        "PSModulePath",
        "GIT_SSH",
        "TISTY_PLUGIN",
        "TISTY_SCRIPTS",
        "PATHEXT",
        "WINDIR",
        "PERL5OPT",
        "RUBYLIB",
        "JAVA_TOOL_OPTIONS",
        "OPENSSL_CONF",
        "PYTHONBREAKPOINT",
        "NPM_CONFIG_SCRIPT_SHELL",
        "LUA_INIT",
        "SSH_ASKPASS",
        "LESSOPEN",
        "MAKEFLAGS",
        "GCONV_PATH",
        "GOFLAGS",
        "PHP_INI_SCAN_DIR",
        "BUN_OPTIONS",
        "COMPLUS_PROFILER",
        "R_PROFILE_USER",
        "1A",
        "a=b",
        "",
    ] {
        assert!(!with(name), "{name:?}");
    }

    let keeps = |name: &str| {
        Manner {
            keeps: [name.to_string()].into(),
            ..Manner::default()
        }
        .fits()
    };
    assert!(keeps("NODE_PATH"));
    assert!(!keeps("PATH"));
}

#[test]
fn a_kept_line_leaves_alone_the_names_tistys_programs_read() {
    let with = |name: &str| {
        let mut one = line("a");
        one.vars.insert(name.to_string(), "x".to_string());
        of(vec![one]).amiss()
    };
    for name in TISTY_READS {
        assert_eq!(with(name), Some("vars"), "{name}");
    }
    for name in [EVENT_VAR, AGENT_VAR, "TISTY_STYLE", "APP_EVENT"] {
        assert_eq!(with(name), None, "{name}");
    }
}

#[test]
fn a_table_names_each_end_once_and_goes_by_something_when_it_repeats() {
    let row = |on| Row {
        on,
        output: Answer::Nothing,
        errors: Answer::Nothing,
        code: None,
        repeat: None,
        stops: false,
    };
    let with = |rows| {
        let mut one = line("a");
        one.answers.push(Table {
            when: Vec::new(),
            rows: Some(rows),
        });
        of(vec![one]).fits()
    };
    assert!(with(vec![
        row(On::Code(0)),
        row(On::Code(2)),
        row(On::Late)
    ]));
    assert!(!with(vec![row(On::Code(2)), row(On::Code(2))]));
    let mut again = row(On::Code(2));
    again.repeat = Some(Repeat {
        times: Times::Once,
        by: Vec::new(),
        told: None,
    });
    assert!(!with(vec![again]));
    let named = |name: String| {
        let mut again = row(On::Late);
        again.repeat = Some(Repeat {
            times: Times::Once,
            by: vec![name],
            told: None,
        });
        with(vec![again])
    };
    let mut about = line("a");
    about.about = Some(String::new());
    assert_eq!(of(vec![about]).amiss(), Some("about"));
    assert!(named("ñ".repeat(NAME_AT_MOST)) && !named("ñ".repeat(NAME_AT_MOST + 1)));
    let mut long = row(On::Late);
    long.output = Answer::Text {
        text: "x".repeat(TEXT_AT_MOST + 1),
        silent: String::new(),
        trim: false,
    };
    assert!(!with(vec![long]));
}

// The code of the programs, without their tests nor what is built or brought from elsewhere.
fn read_by_programs(under: &Path, found: &mut BTreeSet<String>) {
    const APART: [&str; 6] = [
        "target",
        "node_modules",
        "tests",
        "benches",
        "examples",
        "binaries",
    ];
    for leaf in std::fs::read_dir(under).unwrap().flatten() {
        let (at, name) = (leaf.path(), leaf.file_name().into_string().unwrap());
        if at.is_dir() {
            if !APART.contains(&name.as_str()) {
                read_by_programs(&at, found);
            }
            continue;
        }
        let tests = ["_test.rs", "_tests.rs", ".test.mjs"];
        let code = [".rs", ".mjs", ".kts"];
        if code.iter().any(|end| name.ends_with(end))
            && !tests.iter().any(|end| name.ends_with(end))
        {
            named_in(&std::fs::read_to_string(&at).unwrap(), found);
        }
    }
}

// Written as a text or as a variable of a shell or of Node, which tells it from a name of the code.
fn named_in(code: &str, found: &mut BTreeSet<String>) {
    let before = ["\"", "'", "$", "${", "%", "env:", "env."];
    for (at, _) in code.match_indices(GIVEN_BEGINS) {
        let plain = |one: char| one.is_ascii_uppercase() || one.is_ascii_digit() || one == '_';
        let rest = &code[at..];
        let name = &rest[..rest.find(|one| !plain(one)).unwrap_or(rest.len())];
        if name != GIVEN_BEGINS && before.iter().any(|one| code[..at].ends_with(one)) {
            found.insert(name.to_string());
        }
    }
}

#[test]
fn no_name_a_program_of_tistys_reads_may_be_given() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = BTreeSet::new();
    for part in [
        "crates",
        "app/src-tauri",
        "app/mobile/src-tauri",
        "npm/create-plugin/template",
    ] {
        read_by_programs(&root.join(part), &mut found);
    }
    // Set for a script to read, and read by no program.
    for given in [EVENT_VAR, AGENT_VAR] {
        assert!(found.remove(given) && may_be_given(given), "{given}");
    }
    for known in ["TISTY_DATA", "TISTY_VERSION_CODE", "TISTY_SEEN"] {
        assert!(found.contains(known), "{known} was not looked for");
    }
    let open: Vec<_> = found.iter().filter(|name| may_be_given(name)).collect();
    assert!(open.is_empty(), "add them to TISTY_READS: {open:?}");
}
