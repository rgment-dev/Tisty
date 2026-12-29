const LOOSE_AT_MOST: usize = 128;
const UUID_CLIENTS: [&str; 5] = [
    "claude-code",
    "codex",
    "gemini-cli",
    "copilot",
    "antigravity",
];
const UUID_LEN: usize = 36;
const UUID_DASHES: [usize; 4] = [8, 13, 18, 23];

/// The id an agent gave its own session. It never starts with a dash nor holds what a shell reads,
/// so it cannot pass for another argument, and a key pasted in its place is none.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(transparent)]
pub struct SessionId(String);

impl SessionId {
    pub fn read(client: &str, said: &str) -> Option<Self> {
        let holds = match UUID_CLIENTS.contains(&client) {
            true => is_uuid(said),
            false => is_plain(said) && !crate::agent::carries_a_prefix(said),
        };
        holds.then(|| Self(said.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_uuid(said: &str) -> bool {
    said.len() == UUID_LEN
        && said
            .bytes()
            .enumerate()
            .all(|(at, one)| match UUID_DASHES.contains(&at) {
                true => one == b'-',
                false => one.is_ascii_hexdigit(),
            })
}

fn is_plain(said: &str) -> bool {
    said.len() <= LOOSE_AT_MOST
        && said.starts_with(|one: char| one.is_ascii_alphanumeric())
        && said
            .bytes()
            .all(|one| one.is_ascii_alphanumeric() || one == b'-' || one == b'_')
}

#[cfg(test)]
#[path = "session_id_test.rs"]
mod tests;
