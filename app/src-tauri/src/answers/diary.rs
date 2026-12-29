use std::sync::Mutex;

use jiff::civil::{Date, DateTime};
use tisty_core::api::documents::diary::{self, Words};
use tisty_core::witness::channel;

use crate::{Answer, Refusal, Session, blamed, held, signing};
use tisty_core::api::documents::docs;
use tisty_core::api::links::brainstorm;
use tisty_core::event::{Provenance, Way};

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Today {
    pub book: String,
    pub page: String,
}

fn words(session: &Session) -> &'static Words {
    diary::words_for(&tisty_core::model::spoken(session.locale.as_deref()))
}

fn now() -> DateTime {
    jiff::ZonedDateTime::now().datetime()
}

#[tauri::command(async)]
pub fn diary_today(session: tauri::State<'_, Mutex<Session>>) -> Answer<Today> {
    let mut session = held(&session);
    let root = session.paths.docs();
    opening(&mut session, &root, now().date())
}

pub fn opening(
    session: &mut Session,
    door: &(impl docs::Door + ?Sized),
    today: Date,
) -> Answer<Today> {
    let root = session.paths.docs();
    let writer = session.writer();
    let maker = diary::Maker {
        root: &root,
        device: &session.config.device_id,
        by: signing(&session.state),
        writer: &writer,
    };
    let opened =
        diary::opened(&maker, &session.state, today, words(session)).map_err(|e| {
            match e.held_open() {
                true => super::papers::unwritten(e),
                false => blamed(channel::WINDOW, "the diary could not be opened", e),
            }
        })?;
    let mut opening = match opened {
        diary::Opened::Ready(opening) => opening,
        diary::Opened::Locked { .. } => return Err(Refusal::of("documentLocked")),
        diary::Opened::Waiting { behind } => {
            let named: Vec<String> = behind
                .iter()
                .map(|device| format!("«{}»", session.state.called(device)))
                .collect();
            return Err(Refusal::about("diaryBehind", named.join(", ")));
        }
    };
    let made = !opening.ops.is_empty();
    if made {
        session.words_from(Provenance::by(Way::Typed), |now| {
            now.commit_all_new(opening.ops.clone())
        })?;
    }
    opening.page_made |= session.month_unnamed.as_ref() == Some(&opening.page);
    let over = session.print_here(&opening.book);
    let named =
        diary::named(door, &session.writer(), &opening).map_err(|e| match e.held_open() {
            true => {
                session.month_unnamed = Some(opening.page.clone());
                super::papers::unwritten(e)
            }
            false => blamed(
                channel::WINDOW,
                "the diary's book could not name its month",
                e,
            ),
        })?;
    session.month_unnamed = None;
    if let Some(whole) = named {
        let hand = signing(&session.state);
        session.retell_typed(&opening.book, &whole, hand, &over);
    }
    Ok(Today {
        book: opening.book,
        page: opening.page,
    })
}

pub fn writing(
    session: &mut Session,
    alone: docs::Alone,
    text: &str,
    today: Date,
) -> Answer<Today> {
    if text.trim().is_empty() {
        return Err(Refusal::of("untitled"));
    }
    written_today(session, alone, today, |_| text.to_string())
}

pub fn sticking(
    session: &mut Session,
    alone: docs::Alone,
    note: &str,
    at: DateTime,
    roll: u32,
) -> Answer<Today> {
    if note.trim().is_empty() {
        return Err(Refusal::of("untitled"));
    }
    if note.trim().chars().count() > brainstorm::IDEA_AT_MOST {
        return Err(Refusal::about(
            "ideaTooLong",
            brainstorm::IDEA_AT_MOST.to_string(),
        ));
    }
    written_today(session, alone, at.date(), |was| {
        brainstorm::stuck_beside(was, note, at, roll)
    })
}

pub fn filing(
    session: &mut Session,
    alone: docs::Alone,
    idea: &str,
    heading: &str,
    today: Date,
) -> Answer<Today> {
    if idea.trim().is_empty() {
        return Err(Refusal::of("untitled"));
    }
    written_today(session, alone, today, |_| brainstorm::filed(idea, heading))
}

fn written_today(
    session: &mut Session,
    alone: docs::Alone,
    today: Date,
    said: impl FnOnce(&str) -> String,
) -> Answer<Today> {
    let opened = opening(session, &alone, today)?;
    super::papers::writable(&session.state, &opened.page)?;
    let words = words(session);
    let mut over = String::new();
    let whole = docs::amend_unkept(&alone, &session.writer(), &opened.page, |was| {
        over = docs::print_of_text(was);
        Some(diary::written_on(was, today, words, &said(was)))
    })
    .map_err(super::papers::unwritten)?
    .unwrap_or_default();
    drop(alone);
    session.corpus.forget(&opened.page);
    let hand = signing(&session.state);
    session.retell_typed(&opened.page, &whole, hand, &over);
    Ok(opened)
}

#[cfg(test)]
#[path = "diary_test.rs"]
mod tests;
