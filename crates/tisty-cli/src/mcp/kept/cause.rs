use super::super::witnessed;

thread_local! {
    // Why the store turned the call away, as a code: the refusal's own text carries the person's words.
    pub(in crate::mcp) static CAUSE: std::cell::Cell<Option<witnessed::Ended>> = const { std::cell::Cell::new(None) };
}
