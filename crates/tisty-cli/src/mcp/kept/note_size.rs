pub(in crate::mcp) const NOTE_AT_MOST: usize = 4_000;

pub(in crate::mcp) fn note_length(body: &str) -> usize {
    body.trim().chars().count()
}
