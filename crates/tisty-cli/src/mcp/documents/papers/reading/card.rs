use serde_json::{Value, json};
use tisty_core::api::documents::docs::{self, Heading};
use tisty_core::api::links::{links, refs};
use tisty_core::{Paths, State};

use super::super::{alike, pointed_from, still_arriving, tongues};
use super::outline::{outline_into, outline_said};
use crate::mcp::documents::gists::{A_GIST_IN_A_LINE, gist_of, gist_told};
use crate::mcp::documents::listed::{A_SUMMARY_IN_A_LIST, shortened};
use crate::mcp::documents::named::{named_all, named_as};
use crate::mcp::kept::doc_names::{doc_named, named_doc, title_of};
use crate::mcp::kept::mistaken::no_document_called;
use crate::mcp::kept::newest::NEWEST_SHOWN;
use crate::mcp::kept::refused::Refused;
use crate::mcp::kept::shown::said;
use crate::mcp::kept::sights::in_sight;
use crate::mcp::kept::telling::mirrored;

pub(in crate::mcp) fn walked(
    paths: &Paths,
    state: &State,
    which: &str,
    at: usize,
) -> Result<Value, Refused> {
    let Some(kept) = state.docs.values().find(|one| one.file == which) else {
        return Err(Refused::Missing(no_document_called(state, which)));
    };
    in_sight(state, kept, which)?;
    let held = tisty_core::cache::Cache::open(paths.cache()).ok().flatten();
    let Some(card) = docs::card_of(&paths.docs(), held.as_ref(), which) else {
        return Err(still_arriving(state, which));
    };
    let Some(head) = card.outline.iter().find(|one| one.at == at) else {
        return Err(Refused::Tool(format!(
            "{} has no heading at {at}: its card numbers them from 0 to {}.",
            doc_named(state, which),
            card.outline.len().saturating_sub(1)
        )));
    };
    let under: Vec<Heading> = card
        .outline
        .iter()
        .filter(|one| one.line >= head.line && one.to <= head.to)
        .cloned()
        .collect();
    let mut kept_of = serde_json::Map::new();
    kept_of.insert("doc".into(), json!(which));
    kept_of.insert("print".into(), json!(card.print));
    let (outline, left) = outline_into(&under, &mut kept_of);
    let shown = outline_said(&outline, head.level);
    Ok(mirrored(format!("{shown}{left}"), Value::Object(kept_of)))
}

pub(in crate::mcp) fn outlined(
    paths: &Paths,
    state: &State,
    which: &str,
    base: Option<&links::Brain>,
) -> Result<Value, Refused> {
    let which = which.to_string();
    let Some(kept) = state.docs.values().find(|one| one.file == which) else {
        return Err(Refused::Missing(no_document_called(state, &which)));
    };
    in_sight(state, kept, &which)?;
    let held = tisty_core::cache::Cache::open(paths.cache()).ok().flatten();
    let Some(card) = docs::card_of(&paths.docs(), held.as_ref(), &which) else {
        return Err(still_arriving(state, &which));
    };
    let whole = docs::read(&paths.docs(), &which).unwrap_or_default();
    let pages = state.pages_read(kept.id, &whole);
    let told_of = refs::papers(&whole);
    let names: Vec<String> = pages.iter().map(|one| one.file.clone()).collect();
    let cards = docs::cards_of(&paths.docs(), held.as_ref(), &names);
    let rows: Vec<Value> = pages
        .iter()
        .map(|one| {
            let mut row = serde_json::Map::new();
            row.insert("doc".into(), json!(one.file));
            alike::signed(state, one, &mut row);
            if let Some(card) = cards.get(&one.file) {
                row.insert("title".into(), json!(card.title));
                row.insert("words".into(), json!(card.words));
                if !card.outline.is_empty() {
                    row.insert("sections".into(), json!(card.outline.len()));
                }
                if !card.keywords.is_empty() {
                    row.insert("about".into(), json!(card.keywords));
                }
                if let Some(said) = gist_of(paths, state, held.as_ref(), one, &card.print) {
                    row.insert("gist".into(), shortened(said));
                }
            }
            if state.held_away(one) {
                row.insert("archived".into(), json!(true));
            }
            if one.archived {
                row.insert("apart".into(), json!(true));
            }
            let marked = one.flagged.is_some() && !state.held_away(one);
            if marked {
                row.insert("flagged".into(), json!(true));
            }
            if !told_of.contains(&one.file) && !marked {
                row.insert("loose".into(), json!(true));
            }
            Value::Object(row)
        })
        .collect();

    let pointing = pointed_from(paths, state, &which, base);
    // A page marked old waits to be deleted, so it is no sign the document wants compacting.
    let page_cards: Vec<(&str, &docs::Card)> = pages
        .iter()
        .filter(|one| one.flagged.is_none() || state.held_away(one))
        .filter_map(|one| cards.get(&one.file).map(|card| (one.file.as_str(), card)))
        .collect();
    let alike = alike::alike(state, kept, &pages);
    let repeated = alike::repeated((which.as_str(), &card), &page_cards);
    let bodies: Vec<(&str, String)> = std::iter::once((which.as_str(), whole.clone()))
        .chain(pages.iter().map(|one| {
            (
                one.file.as_str(),
                docs::read(&paths.docs(), &one.file).unwrap_or_default(),
            )
        }))
        .collect();
    let dead = alike::dead(paths, state, &bodies);
    let mislabeled = alike::mislabeled(&whole, &page_cards);
    let mut kept_of = serde_json::Map::new();
    kept_of.insert("doc".into(), json!(which));
    kept_of.insert(
        "title".into(),
        json!(title_of(state, &which, card.title.clone())),
    );
    alike::signed(state, kept, &mut kept_of);
    if !alike.is_empty() {
        kept_of.insert("alike".into(), json!(alike));
    }
    if !repeated.is_empty() {
        kept_of.insert("repeated".into(), json!(repeated));
    }
    if !dead.is_empty() {
        kept_of.insert("dead".into(), json!(dead));
    }
    if !mislabeled.is_empty() {
        kept_of.insert("mislabeled".into(), json!(mislabeled));
    }
    kept_of.insert("chars".into(), json!(card.chars));
    kept_of.insert("lines".into(), json!(card.lines));
    kept_of.insert("words".into(), json!(card.words));
    kept_of.insert("print".into(), json!(card.print));
    let (outline, left) = outline_into(&card.outline, &mut kept_of);
    if !pointing.is_empty() {
        kept_of.insert("pointed_at".into(), json!(pointing));
    }
    if !card.keywords.is_empty() {
        kept_of.insert("about".into(), json!(card.keywords));
    }
    if card.pictures > 0 {
        kept_of.insert("pictures".into(), json!(card.pictures));
    }
    if card.links > 0 {
        kept_of.insert("links".into(), json!(card.links));
    }
    if let Some(said) = gist_of(paths, state, held.as_ref(), kept, &card.print) {
        kept_of.insert("gist".into(), json!(said));
    }
    if let Some(up) = kept.page_of.and_then(|up| named_doc(state, up)) {
        kept_of.insert("page_of".into(), json!(up));
    }
    tongues::tongued_into(state, kept, &mut kept_of);
    if !rows.is_empty() {
        kept_of.insert("pages".into(), json!(rows));
    }
    if state.held_away(kept) {
        kept_of.insert("archived".into(), json!(true));
    }
    if state.shut(kept.id) {
        kept_of.insert("locked".into(), json!(true));
    }

    let mut shown = outline_said(&outline, 1);
    if shown.is_empty() {
        shown = format!(
            "{} holds no headings — {} words in all.",
            named_as(state, &which, &card.title),
            card.words
        );
    }
    shown.push_str(&left);
    if !rows.is_empty() {
        shown.push_str(&pages_told(&rows));
    }
    if let Some(told) = kept_of
        .get("gist")
        .map(|one| gist_told(one, usize::MAX, A_SUMMARY_IN_A_LIST))
        .filter(|one| !one.is_empty())
    {
        shown.push_str(&format!("\n\n{told}"));
    }
    if !alike.is_empty() {
        shown.push_str(&format!(
            "\n\nElsewhere under the same subject: {}.",
            alike
                .iter()
                .map(|one| format!(
                    "{} [{}], like {:?}",
                    one["title"],
                    said(one, "doc"),
                    said(one, "like")
                ))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    if !repeated.is_empty() {
        shown.push_str(&format!(
            "\n\nHeadings written in more than one page: {}.",
            repeated
                .iter()
                .map(|one| format!(
                    "{} ({})",
                    one["heading"],
                    one["in"].as_array().map_or(0, Vec::len)
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    shown.push_str(&alike::told_dead(&dead));
    shown.push_str(&alike::told_mislabeled(&mislabeled));
    if !pointing.is_empty() {
        let few: Vec<String> = pointing.iter().take(NEWEST_SHOWN).cloned().collect();
        shown.push_str(&format!(
            "\n\nPointing at it: {}{}. Putting it away leaves those pointing into the archive.",
            named_all(state, &few),
            match pointing.len() > few.len() {
                true => format!(" and {} more", pointing.len() - few.len()),
                false => String::new(),
            }
        ));
    }
    Ok(mirrored(shown, Value::Object(kept_of)))
}

fn pages_told(rows: &[Value]) -> String {
    let mut shown = String::new();
    let away = rows
        .iter()
        .filter(|row| row["apart"] == json!(true))
        .count();
    let marked = rows
        .iter()
        .filter(|row| row["flagged"] == json!(true))
        .count();
    let adrift = rows
        .iter()
        .filter(|row| row["loose"] == json!(true))
        .count();
    shown.push_str(&format!(
        "\n\nPages, in the order they are read ({}{}{}{}):",
        rows.len(),
        match away {
            0 => String::new(),
            _ => format!(", {away} of them put away on their own"),
        },
        match marked {
            0 => String::new(),
            _ => format!(", {marked} an agent gave up for old"),
        },
        match adrift {
            0 => String::new(),
            _ => format!(", {adrift} no line in the document names"),
        }
    ));
    let waiting: Vec<String> = rows
        .iter()
        .filter(|row| row["flagged"] == json!(true) && row["archived"] != json!(true))
        .map(|row| format!("{} — {}", said(row, "doc"), said(row, "title")))
        .collect();
    for row in rows
        .iter()
        .filter(|row| row["flagged"] != json!(true) || row["archived"] == json!(true))
    {
        let holds = match (row["words"].as_u64(), row["sections"].as_u64()) {
            (Some(words), Some(sections)) => format!(" ({words} words, {sections} sections)"),
            (Some(words), None) => format!(" ({words} words)"),
            _ => String::new(),
        };
        let state_of = match (row["archived"] == json!(true), row["apart"] == json!(true)) {
            (true, true) => " — in the archive on its own, read-only",
            (true, false) => " — in the archive with the document, read-only",
            (false, _) => "",
        };
        let adrift = match row["loose"] == json!(true) {
            true => " — loose: no line names it, so the window gives it no place",
            false => "",
        };
        let gist = match row
            .get("gist")
            .map(|one| gist_told(one, A_GIST_IN_A_LINE, A_GIST_IN_A_LINE))
        {
            Some(told) if !told.is_empty() => format!("\n  · {told}"),
            _ => String::new(),
        };
        shown.push_str(&format!(
            "\n  {} — {}{holds}{state_of}{adrift}{gist}",
            said(row, "doc"),
            said(row, "title")
        ));
    }
    if !waiting.is_empty() {
        shown.push_str(&format!(
            "\n  Marked old by an agent and waiting for the person to delete, put away or unmark: {}.",
            waiting.join("; ")
        ));
    }
    shown
}
