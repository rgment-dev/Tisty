/// The id an agent gave one of its sessions, fit to be handed to a command: it can read as neither
/// an option, a path nor a second command. There is no other way to make one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(transparent)]
pub struct SessionId(String);

const NAMED_BY_UUID: [&str; 5] = [
    "claude-code",
    "codex",
    "gemini-cli",
    "copilot",
    "antigravity",
];

const AT_MOST: usize = 128;

impl SessionId {
    pub fn read(client: &str, said: &str) -> Option<Self> {
        let fits = match NAMED_BY_UUID.contains(&client) {
            true => is_uuid(said),
            false => is_plain(said) && !crate::agent::carries_a_prefix(said),
        };
        fits.then(|| Self(said.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_uuid(said: &str) -> bool {
    let lengths = [8, 4, 4, 4, 12];
    let mut parts = said.split('-');
    lengths.iter().all(|length| {
        parts.next().is_some_and(|part| {
            part.len() == *length && part.bytes().all(|one| one.is_ascii_hexdigit())
        })
    }) && parts.next().is_none()
}

fn is_plain(said: &str) -> bool {
    said.len() <= AT_MOST
        && said
            .bytes()
            .next()
            .is_some_and(|one| one.is_ascii_alphanumeric())
        && said
            .bytes()
            .all(|one| one.is_ascii_alphanumeric() || matches!(one, b'-' | b'_'))
}

#[cfg(test)]
#[path = "session_id_test.rs"]
mod tests;
