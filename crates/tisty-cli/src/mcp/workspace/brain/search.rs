mod by_source;
mod due;
mod inside_a_doc;
mod notices;
mod papers_found;
mod sifting;
mod whereabouts;

use serde_json::{Value, json};
use tisty_core::Paths;
use tisty_core::model::Task;

use tisty_core::api::tasks::view::Scope;

use super::super::looking::brief;
use super::ranking::newest_paper_line;
use super::tally::Tally;
use crate::mcp::kept::asked::{how_many, scoped, text};
use crate::mcp::kept::naming_tasks::{UNPATHED, kept_here, placed};
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::said;
use crate::mcp::kept::store_opened::opened;
use crate::mcp::kept::telling::mirrored;
use crate::mcp::kept::{doc_names, dropped_tasks, each, folders, quoting};
use crate::mcp::tasks::dropped;
use by_source::filed_from;
pub(super) use due::due_today;
use due::{in_their_order, standing_said};
use inside_a_doc::inside_a_doc;
use notices::{Page, found_nothing, paged, short_of_every_word};
use papers_found::{Here, papers_here, papers_matching, tagged_papers};
use sifting::{Sifted, sifted_but_said};
use tisty_core::api::links::search;
use whereabouts::{REACH, Where, quoted, wheres_of};

pub(in crate::mcp) fn found(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    let (state, _) = opened(paths)?;
    let today = jiff::ZonedDateTime::now().date();

    if let Some(source) = text(args, "source") {
        if text(args, "query").is_some() {
            return Err(Refused::Tool(
                "`workspace_search` takes a `source` or a `query`, not both: one checks whether \
                 this exact source already has a task, the other searches. Send one."
                    .into(),
            ));
        }
        return Ok(filed_from(&state, &source, today));
    }

    if let Some(which) = text(args, "doc") {
        return inside_a_doc(paths, &state, &which, args);
    }

    let sifted = Sifted::asked(args, &state)?;
    let query = text(args, "query");
    if query.is_none() && sifted.none() {
        return Err(Refused::Tool(
            "`workspace_search` searches with words in `query`, or filters with `due`, `for`, \
             `tag`, `list`, `by_agent`, `said_done`, `part_of`, `from_source`, `date_from`, or \
             `date_to`; these came empty."
                .into(),
        ));
    }
    let scope = scoped(args)?;
    let most = how_many(args, FOUND_BY_DEFAULT, FOUND_AT_MOST);
    let with_lines = args.get("lines").and_then(Value::as_bool) != Some(false);
    let terms = query
        .as_deref()
        .map(tisty_core::text::terms)
        .unwrap_or_default();
    let past = args.get("after").and_then(Value::as_u64).unwrap_or(0) as usize;
    let within = match text(args, "folder") {
        Some(said) => Some(folders::folder_found(&state, &said)?),
        None => None,
    };
    let docs_too = sifted.none() || sifted.only_tag();
    let here = match docs_too {
        true => papers_here(&state, scope, within, sifted.tag.as_deref()),
        false => Here::new(),
    };

    // Counting what it cannot see would still say the thing exists.
    let keeps = |one: &Task| scope.keeps(one) && !one.folded() && sifted.keeps(one, &state);
    let paper_kept = |file: &str| docs_too && here.contains_key(file);
    let search::Found {
        tasks: hits,
        lined,
        papers: seen,
        every_word,
        at_least,
        under_half,
    } = match &query {
        Some(query) => search::search(
            &state,
            &mut search::Carded::open(&paths.docs(), paths.cache()),
            &search::Asked {
                query,
                scope,
                order: search::Order::Agent,
                papers_most: usize::MAX,
                task_readable: &keeps,
                doc_readable: &paper_kept,
            },
        ),
        None => {
            let mut all: Vec<&Task> = state.tasks.values().filter(|one| keeps(one)).collect();
            in_their_order(
                &mut all,
                text(args, "scope").is_none(),
                sifted.due.is_some(),
            );
            search::Found {
                tasks: all,
                papers: tagged_papers(&state, &here, sifted.only_tag()),
                ..search::Found::empty()
            }
        }
    };
    let all = hits.len();
    let tally = query.is_none().then(|| {
        // What `said_done` false sets aside is still counted, so the person's confirmations are not lost.
        let left_out = match sifted.said_done {
            Some(false) => sifted_but_said(&state, &sifted, scope),
            _ => 0,
        };
        Tally::of(&hits, left_out, today)
    });
    let hits: Vec<&Task> = hits.into_iter().skip(past).take(most).collect();
    let mut hid = false;
    let wheres = wheres_of(&hits, &lined, &terms, with_lines, &mut hid);
    let found: Vec<Value> = hits
        .iter()
        .zip(&wheres)
        .map(|(task, said)| {
            let mut one = brief(task, &state, today);
            if let Some(said) = said {
                said.put(&mut one);
            }
            one
        })
        .collect();
    let (papers, papers_all) = papers_matching(&seen, &here, past, most);
    let papers: Vec<Value> = papers
        .into_iter()
        .map(|mut one| {
            let shown = match with_lines && !said(&one, "line").is_empty() {
                true => {
                    let line = newest_paper_line(
                        paths,
                        &state,
                        said(&one, "doc"),
                        &terms,
                        Some(said(&one, "line")),
                    )
                    .unwrap_or_default();
                    let (shown, unpathed) = quoted(&line, kept_here(&line), &terms);
                    hid |= unpathed;
                    shown
                }
                false => String::new(),
            };
            one["line"] = json!(shown);
            one
        })
        .collect();
    let mut lines: Vec<String> = hits
        .iter()
        .zip(&wheres)
        .map(|(task, said)| match said {
            Some(said) => format!(
                "{:?} {} ({}) [{}]\n  {}: {}",
                task.title,
                placed(&state, task),
                standing_said(task, today),
                task.id,
                said.label(),
                said.line
            ),
            None => format!(
                "{:?} {} ({}) [{}]",
                task.title,
                placed(&state, task),
                standing_said(task, today),
                task.id
            ),
        })
        .collect();
    lines.extend(papers.iter().map(|one| {
        let put_away = if one["archived"] == json!(true) {
            ", put away"
        } else {
            ""
        };
        let what = match one["page_of"].as_str() {
            Some(up) => format!("a page of {}", doc_names::doc_titled(&state, up)),
            None => "document".into(),
        };
        let marked = match one["marked"].as_str() {
            Some(how) => format!(", marked as {how}, waiting for the person"),
            None => String::new(),
        };
        let line = match said(one, "line") {
            "" => String::new(),
            line => format!("\n  line: {line}"),
        };
        format!(
            "{:?} ({what}{put_away}{marked}) [{}]{line}",
            said(one, "title"),
            said(one, "doc")
        )
    }));
    let asked = quoting::clip(&query.clone().unwrap_or_else(|| sifted.said()));
    if hid {
        lines.push(UNPATHED.to_string());
    }
    let reaches = wheres.iter().flatten().any(Where::reaches);
    if reaches {
        lines.push(REACH.to_string());
    }
    let mut whole = json!({
        "matches": found,
        "total": all,
        "docs": papers,
        "docsTotal": papers_all,
    });
    short_of_every_word(&mut lines, &mut whole, every_word, at_least, under_half);
    if let Some(tally) = tally.filter(|one| one.worth_saying(found.len())) {
        whole["counts"] = tally.counts();
        lines.insert(0, tally.told());
    }
    let let_go = match &query {
        Some(query) if sifted.none() && past == 0 && !matches!(scope, Scope::Open) => {
            dropped::matching(&state, query)
        }
        _ => Vec::new(),
    };
    if !let_go.is_empty() {
        let cards: Vec<Value> = let_go
            .iter()
            .take(dropped::SHOWN_AT_MOST)
            .map(|task| dropped_tasks::card(&state, task))
            .collect();
        lines.push(DECIDED_NOT_TO_DO.to_string());
        lines.extend(cards.iter().map(|card| {
            format!(
                "  {} [{}]",
                dropped_tasks::told(card),
                card["id"].as_str().unwrap_or_default()
            )
        }));
        whole["dropped"] = json!(cards);
    }
    if all == 0 && papers_all == 0 {
        for (key, hint) in found_nothing(&state, &sifted, scope, query.is_none()) {
            whole[key] = json!(hint);
            lines.push(hint);
        }
    }
    paged(
        &mut lines,
        &mut whole,
        Page {
            past,
            most,
            shown: (found.len(), papers.len()),
            of: (all, papers_all),
        },
    );
    if hid {
        whole["unpathed"] = json!(UNPATHED);
    }
    if reaches {
        whole["reach"] = json!(REACH);
    }
    each::said_once(&mut whole, &["matches", "docs"]);
    Ok(mirrored(
        format!(
            "{all} task(s) and {papers_all} document(s) match {asked:?}; showing {} and {}.
{}",
            found.len(),
            papers.len(),
            lines.join(
                "
"
            )
        ),
        whole,
    ))
}

const FOUND_BY_DEFAULT: u64 = 10;
const FOUND_AT_MOST: u64 = 100;

const DECIDED_NOT_TO_DO: &str = "Decided not to do, or dropped by an agent — each says which; \
propose them again only if the person asks:";
