use super::{Body, LONGEST_BODY};
use crate::calls::Mark;

pub fn cut(text: String) -> Body {
    cut_at(text, LONGEST_BODY)
}

pub fn cut_at(text: String, longest: usize) -> Body {
    match text.char_indices().nth(longest) {
        Some((at, _)) => Body {
            text: text[..at].to_owned(),
            cut: true,
        },
        None => Body { text, cut: false },
    }
}

pub fn cut_from(whole: &str, from: usize) -> (Body, Option<String>) {
    let start = whole
        .char_indices()
        .nth(from)
        .map_or(whole.len(), |(at, _)| at);
    let body = cut(whole[start..].to_owned());
    let next = body.cut.then(|| Mark(from + LONGEST_BODY).to_string());
    (body, next)
}
