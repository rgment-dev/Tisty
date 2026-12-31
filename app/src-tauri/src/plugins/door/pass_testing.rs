use super::*;

#[allow(
    dead_code,
    reason = "only the calls of the next minor are tried with a pass"
)]
pub fn pass(record: &Installed, call: &str) -> Pass {
    let_in(record.clone(), Method::named(call).unwrap()).unwrap()
}
