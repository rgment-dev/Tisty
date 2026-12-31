pub(in crate::mcp) fn counted(many: usize) -> String {
    match many / 1_000 {
        0 => many.to_string(),
        thousands => format!("{thousands},{:03}", many % 1_000),
    }
}

pub(in crate::mcp) fn size(said: &str) -> String {
    format!("{} characters", counted(said.chars().count()))
}

// A model reads about four characters as one token.
pub(in crate::mcp) fn weight(said: &str) -> String {
    let chars = said.chars().count();
    format!(
        "{} characters, about {} tokens",
        counted(chars),
        counted(chars / 4)
    )
}
