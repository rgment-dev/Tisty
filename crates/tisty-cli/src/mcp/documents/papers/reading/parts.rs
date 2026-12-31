use serde_json::{Value, json};
use tisty_core::api::documents::docs;

use super::outline::{outline_into, outline_said};
use crate::mcp::kept::parting::{Part, part_asked};
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::telling::mirrored;

pub(in super::super) struct Reading<'a> {
    pub body: &'a str,
    pub title: String,
    pub warned: String,
    /// A version kept from before: nothing edits it, and each part asks for it by `version` again.
    pub past: bool,
}

pub(in super::super) fn by_parts(
    reading: Reading,
    args: &Value,
    mut kept_of: serde_json::Map<String, Value>,
) -> Result<Value, Refused> {
    let Reading {
        body,
        title,
        warned,
        past,
    } = reading;
    match part_asked(body, args)? {
        Part::PastEnd { from, last } => {
            kept_of.insert("body".into(), json!(""));
            kept_of.insert("from".into(), json!(from));
            kept_of.insert("past_end".into(), json!(true));
            kept_of.insert("last".into(), json!(last));
            kept_of.insert("whole".into(), json!(false));
            let said =
                format!("The page ends at line {last}, so there is nothing from line {from} on.");
            kept_of.insert("said".into(), json!(said));
            Ok(mirrored(format!("{warned}{said}"), Value::Object(kept_of)))
        }
        Part::Outline => {
            kept_of.insert("whole".into(), json!(false));
            let all = docs::outlined(body);
            let (held, left) = outline_into(&all, &mut kept_of);
            let shown = match held.is_empty() {
                true => {
                    "It has no headings, so it reads only by lines or by characters.".to_string()
                }
                false => format!(
                    "Its outline, each heading with the `at` that `section` takes:\n\n{}",
                    outline_said(&held, 1)
                ),
            };
            let how = match past {
                true => {
                    "Ask for a part with `section`, with `from` and `to`, or with `chars`, \
                     sending `version` again."
                }
                false => {
                    "Ask for a part with `section`, with `from` and `to`, or with `chars`. To \
                     change a passage, `doc_edit` (`mode: \"patch\"`) takes the words to replace \
                     and the ones to put there: reading it whole to send it back whole costs many \
                     times more, and risks writing over what the person did meanwhile."
                }
            };
            let size = format!(
                "This one holds {} characters, so here is what is in it rather than the whole of it.",
                body.chars().count()
            );
            kept_of.insert("said".into(), json!(format!("{size} {how}")));
            Ok(mirrored(
                format!("{warned}{title}\n\n{size} {shown}{left}\n\n{how}"),
                Value::Object(kept_of),
            ))
        }
        Part::Held {
            body: part,
            from,
            to,
            next,
            cut,
        } => {
            kept_of.insert("body".into(), json!(part));
            kept_of.insert("from".into(), json!(from));
            kept_of.insert("to".into(), json!(to));
            let mut more = String::new();
            if cut {
                kept_of.insert("cut".into(), json!(true));
                kept_of.insert("whole".into(), json!(false));
                more = format!(
                    "\n\n(Line {to} runs past what one read holds, so it ends cut where the … \
                     stands{}.)",
                    match past {
                        true => "",
                        false =>
                            ": change it with `doc_edit` (`mode: \"patch\"`) by the words you see",
                    }
                );
            }
            if let Some(next) = next {
                kept_of.insert("next".into(), json!(next));
                kept_of.insert("whole".into(), json!(false));
                more += &match (past, kept_of.contains_key("brainstorm")) {
                    (true, _) => format!(
                        "\n\n(More from line {next}: `workspace_read` with this `version` and \
                         `from` {next}.)"
                    ),
                    (false, true) => format!(
                        "\n\n(More ideas from line {next}: `workspace_read` with `chars`, `cursor` \
                         {next} and this `print`.)"
                    ),
                    (false, false) => {
                        format!("\n\n(More from line {next}: `workspace_read` with `from` {next}.)")
                    }
                };
            }
            more += &section_over_lines(args, &mut kept_of);
            Ok(mirrored(
                format!("{warned}{part}{more}"),
                Value::Object(kept_of),
            ))
        }
    }
}

fn section_over_lines(args: &Value, kept_of: &mut serde_json::Map<String, Value>) -> String {
    let aside: Vec<&str> = ["from", "to"]
        .into_iter()
        .filter(|key| args.get(*key).is_some_and(|one| !one.is_null()))
        .collect();
    if args.get("section").is_none_or(Value::is_null) || aside.is_empty() {
        return String::new();
    }
    kept_of.insert("left_aside".into(), json!(aside));
    format!(
        "\n\n(`section` names this part, so {} {} left aside. To read by lines, send `from` and \
         `to` without `section`.)",
        aside
            .iter()
            .map(|key| format!("`{key}`"))
            .collect::<Vec<_>>()
            .join(" and "),
        match aside.len() {
            1 => "was",
            _ => "were",
        }
    )
}
