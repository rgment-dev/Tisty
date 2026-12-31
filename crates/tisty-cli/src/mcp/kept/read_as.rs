use std::cell::RefCell;

use serde_json::{Value, json};

thread_local! {
    // What a call said that only one reading fits, and how it was read; told back with its answer.
    static READ: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub(in crate::mcp) fn afresh() {
    READ.with(|read| read.borrow_mut().clear());
    super::super::leading::afresh();
}

pub(in crate::mcp) fn note(how: String) {
    READ.with(|read| {
        let mut read = read.borrow_mut();
        if !read.contains(&how) {
            read.push(how);
        }
    });
}

pub(in crate::mcp) fn onto(answer: Value) -> Value {
    let mut answer = super::super::leading::taken_onto(answer);
    let read = READ.with(|read| std::mem::take(&mut *read.borrow_mut()));
    if read.is_empty() {
        return answer;
    }
    let said = format!("Read as: {}.", read.join("; "));
    if let Some(text) = answer["content"][0]["text"].as_str() {
        answer["content"][0]["text"] = json!(format!("{said} {text}"));
    }
    if let Some(fields) = answer["structuredContent"].as_object_mut() {
        fields.insert("read_as".into(), json!(read));
    }
    answer
}
