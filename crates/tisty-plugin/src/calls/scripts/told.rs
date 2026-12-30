use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{AT, BARRED, DENIED, FULL, INVALID, MISSING, NEXT};

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<ProcessesKeep>()?;
    made.method::<ProcessesList>()?;
    made.method::<ProcessesDrop>()?;
    made.method::<ProcessesListEarlier>()?;
    made.method::<ProcessesDropEarlier>()?;
    Ok(())
}

fn call(script: &str, line: Option<&str>) -> ScriptCall {
    let named = line.map(|one| format!(":{one}")).unwrap_or_default();
    let key = format!("notes-backup:{script}{named}");
    let rest = format!("run-script --name {key}");
    ScriptCall {
        line: line.map(str::to_owned),
        program: "/usr/bin/tisty".to_owned(),
        args: vec!["run-script".to_owned(), "--name".to_owned(), key],
        written: ScriptWritten {
            cmd: Some(format!("\"/usr/bin/tisty\" {rest}")),
            powershell: format!(
                "$global:LASTEXITCODE = 1; & '/usr/bin/tisty' {rest}; exit $LASTEXITCODE"
            ),
            sh: format!("'/usr/bin/tisty' {rest}"),
        },
    }
}

fn kept(script: &str, lines: &[Option<&str>]) -> ScriptsKept {
    ScriptsKept {
        answer: Outcome::Done,
        items: vec![ScriptCalls {
            script: script.to_owned(),
            lines: lines.iter().map(|line| call(script, *line)).collect(),
        }],
    }
}

impl Described for ProcessesKeep {
    const TEXT: Text = Text {
        summary: "Asks the person to approve scripts once, so another program can run them from then on.",
        description: "They read each one whole, with where it works and what it answers. If any of that changes they are asked again, and the approved one goes on running meanwhile. What was approved already is not asked again. Any program of the computer may use the lines it gives. They go on working while the plugin is off, unless the person stops them too. Without the permission, or once the plugin is removed, a line does nothing and ends well.",
        result: "kept",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or platform.wsl for a place inside a Linux distribution, or the person pressed nothing right before.",
            ),
            (
                Refused::Invalid,
                "An argument is not well formed: a name that does not say what runs the script, two of one name, or a variable that may not be set.",
            ),
            MISSING,
            BARRED,
            (
                Refused::Unfit,
                "Nothing on this computer runs that kind of script, it would not be shown as it runs, or its place is no folder.",
            ),
            (
                Refused::Changed,
                "Its place leads somewhere else now, so the person has to choose it again.",
            ),
            (
                Refused::NotRunning,
                "Its place is inside a Linux distribution that is not running.",
            ),
            (
                Refused::TooBig,
                "The scripts are longer than one question takes.",
            ),
            FULL,
        ],
        limits: &[
            ("scripts", MOST_SCRIPTS as u64),
            ("scriptsKept", MOST_KEPT as u64),
            ("scriptBytes", SCRIPTS_AT_MOST as u64),
            ("lines", MOST_LINES as u64),
            ("answers", MOST_ANSWERS as u64),
            ("rows", MOST_ROWS as u64),
            ("seconds", MOST_SECONDS as u64),
        ],
        ..NEXT
    };

    fn examples() -> Vec<Example<ScriptsKept>> {
        vec![
            Example {
                name: "A script that the system runs every night in a folder of the person's",
                args: json!({ "scripts": [{ "name": "backup.sh", "script": "tar czf backup.tgz notes", "place": "archive", "seconds": 300, "used": "The task scheduler, every night" }] }),
                value: kept("backup.sh", &[None]),
            },
            Example {
                name: "One script for two programs, each told in its own way that something is wrong",
                args: json!({ "scripts": [{ "name": "check.py", "script": "import check", "where": "caller", "keeps": ["PYTHONPATH"], "lines": [
                    { "line": "editor", "vars": { "STYLE": "short" }, "answers": [{ "rows": [{ "on": 1, "output": { "text": "{\"problem\":\"{{errors:json}}\"}", "trim": true }, "errors": { "text": "" }, "code": 0 }] }] },
                    { "line": "nightly", "answers": [{ "when": [{ "var": "HOLIDAY", "there": true }] }, { "rows": [{ "on": "late", "errors": { "text": "It took too long." }, "code": 1 }] }] },
                ] }] }),
                value: kept("check.py", &[Some("editor"), Some("nightly")]),
            },
        ]
    }
}

impl Described for ProcessesList {
    const TEXT: Text = Text {
        summary: "Lists the scripts of the plugin the person approved, and whether each would run now.",
        description: "Nothing is started to tell it. A script the person took back is not here any more.",
        result: "scripts",
        refusals: &[DENIED, INVALID, MISSING],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<ScriptCard>>> {
        vec![Example {
            name: "One that would run",
            args: json!({}),
            value: Listed::whole(vec![ScriptCard {
                script: "backup.sh".to_owned(),
                lines: vec![call("backup.sh", None)],
                of: None,
                place: Some("archive".to_owned()),
                works: Some(ScriptWhere::Place),
                seconds: Some(300),
                at: Some(AT.to_owned()),
                state: ScriptState::Ready,
            }]),
        }]
    }
}

impl Described for ProcessesDrop {
    const TEXT: Text = Text {
        summary: "Takes back the approval of a script of the plugin.",
        description: "From then on its lines do nothing and end well, and one that is running is stopped. To use it again the person has to approve it again.",
        result: "dropped",
        refusals: &[DENIED, INVALID, MISSING],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Settled>> {
        vec![Example {
            name: "One that is not used any more",
            args: json!({ "script": "backup.sh" }),
            value: Settled {
                answer: Outcome::Done,
                things: vec![],
                print: None,
                review: None,
            },
        }]
    }
}

impl Described for ProcessesListEarlier {
    const TEXT: Text = Text {
        summary: "Lists the scripts the person approved before 1.1, which other programs still run.",
        description: "They are of no plugin, so any that holds the permission sees them. Without platform.wsl, those inside a Linux distribution are left out. Nothing is started to tell it.",
        result: "scripts",
        refusals: &[DENIED, INVALID],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<EarlierScript>>> {
        vec![Example {
            name: "One an editor runs",
            args: json!({}),
            value: Listed::whole(vec![EarlierScript {
                earlier: "check.sh".to_owned(),
                script: "check.sh".to_owned(),
                distro: None,
                programs: vec!["Editor".to_owned()],
                seconds: Some(20),
                state: ScriptState::Ready,
            }]),
        }]
    }
}

impl Described for ProcessesDropEarlier {
    const TEXT: Text = Text {
        summary: "Asks the person to take back scripts they approved before 1.1.",
        description: "It always asks, since nobody kept which plugin they were approved for. The question tells each one, the programs it runs in and the files that change. If one of them changed between the question and the yes, nothing is done and the call is refused as changed.",
        result: "dropped",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or platform.wsl for one inside a Linux distribution, or the person pressed nothing right before.",
            ),
            INVALID,
            MISSING,
            (
                Refused::Unfit,
                "With replaced, a program of this computer still calls one of them, or its file cannot be read.",
            ),
            (
                Refused::Changed,
                "One of them changed while the person looked at the question.",
            ),
        ],
        limits: &[("scripts", MOST_EARLIER as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<EarlierDropped>> {
        vec![
            Example {
                name: "One the person does not want any more",
                args: json!({ "scripts": ["check.sh"] }),
                value: EarlierDropped {
                    answer: Outcome::Done,
                    items: vec![EarlierEnd {
                        earlier: "check.sh".to_owned(),
                        dropped: true,
                    }],
                },
            },
            Example {
                name: "One whose place another script already took, and the person says no",
                args: json!({ "scripts": ["check.sh"], "replaced": true }),
                value: EarlierDropped {
                    answer: Outcome::Declined,
                    items: vec![],
                },
            },
        ]
    }
}
