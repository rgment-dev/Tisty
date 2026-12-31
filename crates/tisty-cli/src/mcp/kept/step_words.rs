pub(in crate::mcp) fn word_waiting(said: usize) -> String {
    match said {
        0 => String::new(),
        said => format!(", {said} said done and waiting on the person"),
    }
}

pub(in crate::mcp) fn set_aside(discarded: usize) -> String {
    match discarded {
        0 => String::new(),
        discarded => format!(", {discarded} discarded"),
    }
}
