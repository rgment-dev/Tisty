#[derive(Clone, Copy)]
pub(in crate::mcp) enum Ended {
    Ok,
    Refused(&'static str),
    Failed(&'static str),
    Protocol(i32),
}
