use super::RUNS;

// By itself PowerShell says 1 for any code but 0. With the program not there, the last code is of whatever ran before it.
const BEGINS: &str = "$global:LASTEXITCODE = 1";
const ENDS: &str = "exit $LASTEXITCODE";

/// The call to an approved script, written whole for each kind of shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// None when no line of cmd says that path: it swaps what goes between two `%`, inside quotes too.
    pub cmd: Option<String>,
    pub powershell: String,
    pub sh: String,
}

/// What the program is started with, each as it goes.
pub fn args(key: &str) -> Vec<String> {
    [RUNS, "--name", key].map(str::to_owned).to_vec()
}

// A key holds nothing a shell reads as its own, so only the path of the program is quoted.
pub fn written(program: &str, key: &str) -> Written {
    let rest = format!("{RUNS} --name {key}");
    Written {
        cmd: in_cmd(program).map(|program| format!("{program} {rest}")),
        powershell: format!("{BEGINS}; & {} {rest}; {ENDS}", in_powershell(program)),
        sh: format!("'{}' {rest}", program.replace('\'', r"'\''")),
    }
}

/// The same call for going among other words: one command that they may pipe into, chain or assign, and that leaves its
/// code to them.
pub fn written_within(program: &str, key: &str) -> Written {
    let whole = written(program, key);
    let program = in_powershell(program);
    Written {
        // What comes after may have quotes of its own.
        cmd: (whole.cmd).map(|line| format!("@{}", line.trim_start_matches('@'))),
        powershell: format!("& $({BEGINS}; {program}) {RUNS} --name {key}"),
        sh: whole.sh,
    }
}

// Handed one line, cmd may take off its first and last quote, unless the line starts with something else.
fn in_cmd(program: &str) -> Option<String> {
    if program.contains(['%', '"']) || program.chars().any(char::is_control) {
        return None;
    }
    let plain = |one: char| one.is_alphanumeric() || r" \/:._-~".contains(one);
    let start = if program.chars().all(plain) { "" } else { "@" };
    Some(format!("{start}\"{program}\""))
}

// It takes the curly ones for a quote too.
fn in_powershell(program: &str) -> String {
    let mut said = String::from("'");
    for one in program.chars() {
        if matches!(one, '\'' | '\u{2018}'..='\u{201b}') {
            said.push(one);
        }
        said.push(one);
    }
    said.push('\'');
    said
}

#[cfg(test)]
#[path = "shells_test.rs"]
mod tests;
