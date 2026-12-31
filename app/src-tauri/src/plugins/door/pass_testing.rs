use super::*;

pub fn pass(record: &Installed, call: &str) -> Pass {
    let_in(record.clone(), Method::named(call).unwrap()).unwrap()
}
