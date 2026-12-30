use tisty_core::model::FlaggedIdea;
use tisty_plugin::calls::Change as Put;
use tisty_plugin::calls::docs::{EntryNow, NoteHue};

use super::*;
use crate::plugin_bridge::json;

pub(in crate::plugin_docs) fn named(hue: NoteHue) -> Result<String, Fault> {
    let said = json(&hue)?.as_str().map(str::to_owned);
    said.ok_or_else(|| Fault::invalid("hue"))
}

fn idea_at(body: &str, by: By, at: At) -> Option<Idea> {
    let entry = entries::entries(body, by).into_iter().nth(at.entry)?;
    // A note is an entry of its own only on a sheet of notes. Anywhere else it is one of the pieces of another.
    let whole = by == By::Notes && entry.heading.is_some();
    let nth = at.piece.or(whole.then_some(0))?;
    let piece = entry.pieces.into_iter().nth(nth)?;
    piece.idea
}

impl Asked<'_> {
    pub(super) fn changed_in_place(
        &self,
        of: Of<'_>,
        asked: &DocsUpdateEntry,
    ) -> Result<Written, Fault> {
        let hue = match asked.hue {
            Put::Keep => None,
            Put::Clear => Some(None),
            Put::Set(hue) => Some(Some(named(hue)?)),
        };
        let text = match asked.text.0.as_deref() {
            Some(said) if said.trim().is_empty() => Some(""),
            Some(said) => Some(body(said)?),
            None => None,
        };
        let lifts = asked.mark.0.is_some();
        // One made for 1.0 is refused what 1.0 does not take.
        if !self.record.speaks_next() {
            for (given, field) in [(hue.is_some(), "hue"), (lifts, "mark")] {
                if given {
                    return Err(Fault::invalid(field));
                }
            }
            body(text.unwrap_or_default())?;
        }
        if text.is_none() && hue.is_none() && !lifts {
            return Err(Fault::invalid("text"));
        }
        let to = Changed {
            text,
            hue: hue.as_ref().map(Option::as_deref),
            titled: self.record.speaks_next(),
        };
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        let mut from = None;
        let mut passing = None;
        let change = self.changing(&now, of, |was, by, at| {
            from = Some((by, at));
            // Its name and its words never change at once in what the ids are told by, or it would be another note.
            if to.text.is_some() && to.hue.is_some() {
                passing = Some(entries::changed(
                    was,
                    by,
                    at,
                    &Changed { text: None, ..to },
                )?);
            }
            entries::changed(was, by, at, &to)
        });
        let change =
            change.map_err(|why| match hue.is_some() && why == Fault::invalid("text") {
                true => Fault::invalid("hue"),
                false => why,
            })?;
        let (by, at) = from.ok_or(Refused::Failed)?;
        let idea = idea_at(&change.was, by, at);
        if lifts && idea.is_none() {
            return Err(Fault::invalid("mark"));
        }
        let mark = idea.and_then(|idea| {
            let kept = doc_named(&now.state, of.id)?;
            let on = kept.ideas_flagged.iter().find(|one| one.idea == idea)?;
            Some((kept.id, on.clone()))
        });
        let whose = self.whose(shown_as(change.class, &change.was), &change.file);
        let (file, whole) = (change.file.clone(), change.will.clone());
        let mut written = match change.was == change.will {
            true => crate::plugin_docs::written(&file, &change.was, &change.was, whose.told())?,
            false => {
                if let Some(passing) = passing {
                    self.signing(&mut now, whose, |now| now.entries_passing(&file, &passing));
                }
                self.rewrite(&mut now, &alone, change, whose, Keeps::AsAlways)?
            }
        };
        if let Some((id, FlaggedIdea { idea, mark })) = mark {
            let will = idea_at(&whole, by, at).filter(|_| !lifts && to.text.is_none());
            // One that says the same as the note that changed goes on with its mark.
            let twin = !lifts
                && entries::entries(&whole, by)
                    .iter()
                    .flat_map(|one| &one.pieces)
                    .any(|one| one.idea.as_ref() == Some(&idea));
            let on = will.filter(|will| *will != idea).map(|idea| Op::IdeaFlag {
                id,
                idea,
                d: Flag {
                    body: mark.body,
                    at: Some(mark.at),
                    by: Some(mark.by),
                    via: mark.via,
                    reason: mark.reason,
                    instead: mark.instead,
                },
            });
            // It is still the mark of whoever left it, so nobody else signs it as it goes with the note. The words are
            // written by now, so one that cannot follow them is no reason to say they were not.
            if let Some(on) = on {
                let off = (!twin).then_some(Op::IdeaUnflag { id, idea });
                let _ = now.commit_all(std::iter::once(on).chain(off).collect());
            } else if lifts {
                self.signing(&mut now, whose, |now| {
                    now.commit(Op::IdeaUnflag { id, idea })
                })
                .map_err(|why| refused(why.into()))?;
            }
        }
        let entry = doc_named(&now.state, &file).and_then(|kept| {
            let read = now.entries_as_they_are(kept, &whole, by);
            let now = read.found(of.entry).filter(|_| entries::is_id(of.entry))?;
            Some(EntryNow {
                entry: now.id.clone(),
                print: now.print.clone(),
            })
        });
        written.said["entry"] = json(&entry)?;
        Ok(written)
    }
}
