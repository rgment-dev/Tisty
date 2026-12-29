//! The command that takes up an agent's session again, for the person to read before running it.

use crate::agent::client_id;
use crate::session_id::SessionId;

/// Each agent's way, as its public guide gives it.
struct Way {
    client: &'static str,
    program: &'static str,
    asked: Asked,
    in_its_folder: bool,
}

enum Asked {
    Apart(&'static str),
    Joined(&'static str),
}

const WAYS: [Way; 5] = [
    Way {
        client: "claude-code",
        program: "claude",
        asked: Asked::Apart("--resume"),
        in_its_folder: false,
    },
    Way {
        client: "codex",
        program: "codex",
        asked: Asked::Apart("resume"),
        in_its_folder: false,
    },
    Way {
        client: "gemini-cli",
        program: "gemini",
        asked: Asked::Apart("--resume"),
        in_its_folder: true,
    },
    // Its value is optional, so a space would leave the id as an argument of its own.
    Way {
        client: "copilot",
        program: "copilot",
        asked: Asked::Joined("--resume="),
        in_its_folder: false,
    },
    Way {
        client: "antigravity",
        program: "agy",
        asked: Asked::Apart("--conversation"),
        in_its_folder: true,
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resume {
    pub program: &'static str,
    pub args: Vec<String>,
    /// The agent finds the session only from the folder it was held in, which no reference carries.
    pub in_its_folder: bool,
}

impl Resume {
    /// The line to paste in a terminal: nothing in it needs quotes, in any shell.
    pub fn line(&self) -> String {
        std::iter::once(self.program)
            .chain(self.args.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// `None` for an agent whose way back is not known, and for an id that is not one of its own.
pub fn resume(client: &str, session: &str) -> Option<Resume> {
    let client = client_id(client).unwrap_or(client);
    let way = WAYS.iter().find(|one| one.client == client)?;
    let session = SessionId::read(client, session)?;
    let id = session.as_str();
    Some(Resume {
        program: way.program,
        args: match way.asked {
            Asked::Apart(asked) => vec![asked.to_string(), id.to_string()],
            Asked::Joined(asked) => vec![format!("{asked}{id}")],
        },
        in_its_folder: way.in_its_folder,
    })
}

/// The agents a session can be resumed in.
pub fn clients() -> impl Iterator<Item = &'static str> {
    WAYS.iter().map(|one| one.client)
}

/// The agent and the session that a line made by `resume` names, to paste it back as a reference.
pub fn read(line: &str) -> Option<(&'static str, SessionId)> {
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let said = line.rsplit([' ', '=']).next()?;
    WAYS.iter().find_map(|way| {
        let told = resume(way.client, said)?;
        (told.line() == line).then_some(())?;
        Some((way.client, SessionId::read(way.client, said)?))
    })
}

#[cfg(test)]
#[path = "resuming_test.rs"]
mod tests;
