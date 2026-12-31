use tisty_core::Task;

pub(in crate::mcp) enum Refused {
    Protocol(i32, String),
    Tool(String),
    Unable(String),
    Missing(String),
}

pub(in crate::mcp) fn moved(task: &Task) -> Refused {
    Refused::Tool(format!(
        "{:?} moved while you were writing — the person, or another agent. `workspace_read` it \
         again before saying anything.",
        task.title
    ))
}
