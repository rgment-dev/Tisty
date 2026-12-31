use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::api::documents::docs;

use crate::mcp::documents::matched::raw;
use crate::mcp::documents::papers::editing::{edited, kept_as_sent};
use crate::mcp::documents::spoken::{heard, near_named, said_in_tisty, turned, unknown_icons};
use crate::mcp::kept::asked::text;
use crate::mcp::kept::refused::Refused;
use crate::mcp::links::{both_ways, referencing};

/// Markdown from anywhere is taken: it is turned into the Tisty language first, what it names
/// exactly is linked, and what that changed rides back on the answer so the person can hear it.
pub(in crate::mcp) fn spoken(
    paths: &Paths,
    tool: &str,
    args: &Value,
    field: &str,
    write: impl FnOnce(&Value) -> Result<Value, Refused>,
) -> Result<Value, Refused> {
    let mut sent = args.clone();
    let mut changed = Vec::new();
    let mut strays = Vec::new();
    unknown_icons(&sent, field, &mut strays);
    turned(&mut sent, field, &mut changed);
    let referenced = referencing::link_all(paths, tool, &mut sent, field);
    let before = both_ways::before(paths, tool, &sent, field);
    let answer = write(&sent)?;
    let backs = before.map_or_else(Vec::new, |one| both_ways::after(paths, tool, &answer, one));
    let answer = heard(answer, &changed);
    Ok(referenced.owing(backs).told(near_named(answer, &strays)))
}

/// A passage inside a fence is code, and one inside the front matter is the document's own
/// fields: `new` goes in as sent, never read as prose, so a `with_task:` id stays an id.
pub(in crate::mcp) fn edit_doc(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let body = text(args, "doc").and_then(|which| docs::read(&paths.docs(), &which).ok());
    if body.is_some_and(|body| kept_as_sent(&body, args)) {
        return edited(paths, args, None);
    }
    let old_as_kept = old_as_kept(paths, args);
    spoken(paths, "doc_edit", args, "new", |args| {
        edited(paths, args, Some(old_as_kept))
    })
}

fn old_as_kept(paths: &Paths, args: &Value) -> Option<String> {
    let old = raw(args, "old")?;
    let mut changed = Vec::new();
    let arrived = said_in_tisty(old, &mut changed);
    let mut asked = json!({ "doc": args.get("doc"), "old": arrived });
    referencing::link_all(paths, "doc_edit", &mut asked, "old");
    asked["old"]
        .as_str()
        .map(tisty_core::speaking::turned)
        .filter(|kept| kept != old)
}
