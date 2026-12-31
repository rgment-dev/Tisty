use serde_json::{Value, json};
use tisty_core::api::documents::{attach, docs};
use tisty_core::api::tasks::view;
use tisty_core::{Paths, State};

use super::{FOUND_AT_MOST, FOUND_BY_DEFAULT};
use crate::mcp::kept::asked::{how_many, text};
use crate::mcp::kept::doc_names::doc_named;
use crate::mcp::kept::hitching::hitch;
use crate::mcp::kept::mistaken::no_document_called;
use crate::mcp::kept::parting::WHOLE_UP_TO;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::said;
use crate::mcp::kept::telling::mirrored;
use crate::mcp::kept::{each, quoting};

const AROUND_A_HIT: usize = 1;
const AROUND_AT_MOST: usize = 10;
const HIT_AT_MOST: usize = 1_000;

pub(super) fn inside_a_doc(
    paths: &Paths,
    state: &State,
    which: &str,
    args: &Value,
) -> Result<Value, Refused> {
    let Some(query) = text(args, "query") else {
        return Err(Refused::Tool(
            "looking inside a document needs a `query` to look for.".into(),
        ));
    };
    // A hidden task's words stay out of sight here as they do in `read`.
    let seen = state
        .docs
        .values()
        .find(|one| one.file == which)
        .filter(|one| state.doc_in_sight(one));
    if seen.is_none() {
        return Err(Refused::Tool(no_document_called(state, which)));
    }
    let named = doc_named(state, which);
    let body = docs::read(&paths.docs(), which).map_err(hitch)?;
    let most = how_many(args, FOUND_BY_DEFAULT, FOUND_AT_MOST);
    let past = args.get("after").and_then(Value::as_u64).unwrap_or(0) as usize;

    let terms = tisty_core::text::terms(&query);
    if terms.is_empty() {
        return Err(Refused::Tool(
            "looking inside a document needs a `query` with a word in it.".into(),
        ));
    }
    let lines: Vec<&str> = body.lines().collect();
    let mut longer = 0usize;
    let at: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, one)| {
            let flat = tisty_core::text::folded(one);
            let held = terms.iter().all(|term| holds(&flat, term));
            longer += usize::from(!held && terms.iter().all(|term| flat.contains(term.as_str())));
            held
        })
        .map(|(n, _)| n)
        .collect();
    let all = at.len();

    let outline = docs::outlined(&body);
    let section_of = |line: usize| {
        outline
            .iter()
            .rev()
            .find(|one| one.line <= line && line <= one.to)
            .map(|one| json!({ "at": one.at, "title": one.title }))
    };
    let reach = args
        .get("around")
        .and_then(Value::as_u64)
        .map_or(AROUND_A_HIT, |asked| (asked as usize).min(AROUND_AT_MOST));
    let shown: Vec<usize> = at.iter().copied().skip(past).take(most).collect();
    let mut room = 0usize;
    let found: Vec<Value> = neighbourhoods(&shown, reach, lines.len())
        .into_iter()
        .map(|(n, around)| {
            let mut hit = serde_json::Map::new();
            hit.insert("line".into(), json!(n + 1));
            hit.insert(
                "text".into(),
                json!(docs::cut_around(lines[n].to_string(), &terms, HIT_AT_MOST)),
            );
            if around
                .clone()
                .any(|at| at != n && !lines[at].trim().is_empty())
            {
                let around: Vec<String> = around
                    .map(|at| match at == n {
                        true => format!("(line {})", n + 1),
                        false => view::clipped(lines[at]),
                    })
                    .collect();
                hit.insert("around".into(), json!(around.join("\n")));
            }
            if let Some(section) = section_of(n + 1) {
                hit.insert("section".into(), section);
            }
            Value::Object(hit)
        })
        .take_while(|one| {
            let first = room == 0;
            room += said(one, "text").chars().count() + said(one, "around").chars().count();
            first || room <= WHOLE_UP_TO
        })
        .collect();

    let cited = quoting::clip(&query);
    let whole_names = match longer {
        0 => String::new(),
        many => format!(
            "\n{many} more line(s) hold it only inside a longer name: a word with a digit or `_` \
             is matched whole."
        ),
    };
    let next = (past + found.len() < all).then(|| {
        format!(
            "`after` {} brings the next of the {all} lines; or narrow the words, or read on \
             with `workspace_read` `from` a line.",
            past + found.len()
        )
    });
    let said = match all {
        0 => format!("Nothing in {named} says {cited:?}.{whole_names}"),
        _ if found.is_empty() => format!(
            "{all} line(s) of {named} say {cited:?}; nothing past {past}, so `after` goes below \
             {all}.{whole_names}"
        ),
        _ => {
            format!(
                "{all} line(s) of {named} say {cited:?}; showing {}.\n{}{}",
                found.len(),
                found
                    .iter()
                    .map(|one| {
                        let head = match one["section"].is_object() {
                            true => format!(
                                "line {} (section {}, {}) — {}",
                                one["line"],
                                one["section"]["at"],
                                said(&one["section"], "title"),
                                said(one, "text")
                            ),
                            false => format!("line {} — {}", one["line"], said(one, "text")),
                        };
                        match said(one, "around") {
                            "" => head,
                            around => format!("{head}\n  around it:\n{}", indented(around)),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                next.as_ref()
                    .map_or_else(String::new, |on| format!("\n{on}"))
            ) + &whole_names
        }
    };
    let mut kept = json!({
        "doc": which,
        "lines": found,
        "total": all,
        "print": attach::printed(body.as_bytes()),
    });
    if longer > 0 {
        kept["longer"] = json!(longer);
    }
    if let Some(on) = next {
        kept["next"] = json!(on);
    }
    if all > 0 && found.is_empty() {
        kept["past_end"] = json!(true);
    }
    each::said_once(&mut kept, &["lines"]);
    Ok(mirrored(said, kept))
}

// A name such as `PYPI_TOKEN_14` is sought whole, so it does not find `PYPI_TOKEN_140`; plain words still find their plurals.
fn holds(flat: &str, term: &str) -> bool {
    if !term.chars().any(|one| one.is_numeric() || one == '_') {
        return flat.contains(term);
    }
    flat.char_indices().any(|(at, _)| {
        flat[at..].starts_with(term)
            && flat[at + term.len()..]
                .chars()
                .next()
                .is_none_or(|next| !next.is_alphanumeric())
    })
}

// A line two hits share is shown once, with the earlier of them, so hits close together do not pay for it twice.
fn neighbourhoods(
    hits: &[usize],
    reach: usize,
    lines: usize,
) -> Vec<(usize, std::ops::RangeInclusive<usize>)> {
    let mut free_from = 0;
    hits.iter()
        .enumerate()
        .map(|(nth, &hit)| {
            let first = hit.saturating_sub(reach).max(free_from);
            let reached = (hit + reach).min(lines.saturating_sub(1));
            let last = hits
                .get(nth + 1)
                .map_or(reached, |next| reached.min(next - 1));
            free_from = last + 1;
            (hit, first..=last)
        })
        .collect()
}

fn indented(lines: &str) -> String {
    lines
        .lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}
