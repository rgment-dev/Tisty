use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{AT, BARRED, DENIED, FULL, INVALID, MISSING, NEXT};

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<ProcessesKeep>()?;
    made.method::<ProcessesList>()?;
    made.method::<ProcessesDrop>()?;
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
                "The plugin lacks the permission, or platform.wsl for a place inside a Linux distribution, or what reading the file of from needs, or the person pressed nothing right before.",
            ),
            (
                Refused::Invalid,
                "An argument is not well formed: a name that does not say what runs the script, two of one name, a variable that may not be set, or not just one of script and from.",
            ),
            (
                Refused::Unapproved,
                "The place its file is in was not given to be read.",
            ),
            MISSING,
            BARRED,
            (
                Refused::Behind,
                "Its file is only in a cloud, and has not come down to this computer.",
            ),
            (
                Refused::Unfit,
                "Nothing on this computer runs that kind of script, it would not be shown as it runs, its place is no folder, or its file is no text, is behind a link or is one that keeps passwords.",
            ),
            (
                Refused::Changed,
                "Its place leads somewhere else now, so the person has to choose it again; or its file changed while it was read.",
            ),
            (
                Refused::NotRunning,
                "Its place is inside a Linux distribution that is not running.",
            ),
            (
                Refused::TooBig,
                "The scripts are longer than one question takes, or a file is longer than a script may be.",
            ),
            FULL,
            (
                Refused::Busy,
                "The plugin is asking already, or the person has another question in front.",
            ),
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
            Example {
                name: "One the person already keeps in a folder they gave",
                args: json!({ "scripts": [{ "name": "backup.sh", "from": { "place": "archive", "file": "tools/backup.sh" }, "place": "archive" }] }),
                value: kept("backup.sh", &[None]),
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
