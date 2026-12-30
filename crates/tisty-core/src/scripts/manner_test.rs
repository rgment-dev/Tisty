use super::super::answers::{On, Repeat, Row, Times};
use super::*;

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
