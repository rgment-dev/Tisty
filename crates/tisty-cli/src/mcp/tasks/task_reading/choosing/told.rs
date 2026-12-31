use serde_json::{Value, json};

use super::super::{
    ASKED_AT_MOST, NOTE_ASKED_UP_TO, NOTE_CLIPPED_AT, NOTES_ASKED_AT_MOST, PAST_CAP_NAMED,
};
use super::{Mode, Shown, Window};
use crate::mcp::kept::shown::when;

impl Window<'_> {
    fn line(&self, shown: &Shown) -> Value {
        let mut note = json!({
            "id": shown.one.id.to_string(),
            "at": when(shown.one.at),
        });
        match self.mode {
            Mode::Outline { .. } => {
                note["line"] = json!(shown.kept);
                note["chars"] = json!(shown.one.body.chars().count());
            }
            _ => note["body"] = json!(shown.kept),
        }
        if let Some(by) = &shown.by {
            note["by"] = json!(by);
        }
        if let Some(step) = &shown.step {
            note["step"] = json!(step);
        }
        if shown.key {
            note["important"] = json!(true);
        }
        if shown.cut && !matches!(self.mode, Mode::Outline { .. }) {
            note["cut"] = json!(true);
        }
        if let Some(old) = shown.one.replaces {
            note["replaces"] = json!(old.to_string());
        }
        if shown.replaced {
            note["replaced"] = json!(true);
        }
        note
    }

    pub(in crate::mcp) fn structured(&self, whole: &mut Value) {
        if self.notes.is_empty() {
            return;
        }
        let key = match self.mode {
            Mode::Outline { .. } => "journal_outline",
            _ => "journal",
        };
        whole[key] = json!(
            self.notes
                .iter()
                .map(|shown| self.line(shown))
                .collect::<Vec<_>>()
        );
    }

    pub(in crate::mcp) fn counted(&self, whole: &mut Value, unpathed: &str) {
        match self.mode {
            Mode::Outline { left, chars, .. } => {
                whole["journal_notes"] = json!(self.notes.len() + left);
                whole["journal_chars"] = json!(chars);
                if left > 0 {
                    whole["outline_left"] = json!(left);
                }
            }
            Mode::Part { from, next, of } => {
                whole["journal_notes"] = json!(of);
                whole["journal_from"] = json!(from);
                if let Some(next) = next {
                    whole["next"] = json!(next);
                }
            }
            _ => {}
        }
        if self.earlier > 0 {
            whole["earlier"] = json!(self.earlier);
        }
        if !self.past_cap.is_empty() {
            whole["past_cap"] = json!(
                self.past_cap
                    .iter()
                    .rev()
                    .take(PAST_CAP_NAMED)
                    .map(|one| json!({ "id": one.id.to_string(), "at": when(one.at) }))
                    .collect::<Vec<_>>()
            );
            if self.past_cap.len() > PAST_CAP_NAMED {
                whole["past_cap_left"] = json!(self.past_cap.len() - PAST_CAP_NAMED);
            }
        }
        if self.hid {
            whole["unpathed"] = json!(unpathed);
        }
    }

    fn about(&self, shown: &Shown) -> String {
        let mut about = vec![when(shown.one.at), format!("note {}", shown.one.id)];
        if let Some(by) = &shown.by {
            about.push(format!("by {by}"));
        }
        if let Some(step) = &shown.step {
            about.push(format!("on step {step}"));
        }
        if shown.key {
            about.push("important".into());
        }
        if shown.replaced {
            about.push(match self.mode {
                Mode::Whole | Mode::Part { .. } => "replaced: its first line".into(),
                _ => "replaced".into(),
            });
        }
        about.join(", ")
    }

    pub(in crate::mcp) fn told(&self, unpathed: &str) -> String {
        let mut told = match self.mode {
            Mode::Outline {
                left,
                chars,
                at_most,
            } => self.outline_told(left, chars, at_most),
            Mode::Part { of, .. } if self.notes.is_empty() => format!(
                "\n\nNo notes from there: the journal holds {of}; `cursor` counts them from the \
                 oldest, 0 first."
            ),
            Mode::Part { from, next, of } => {
                let mut told = format!(
                    "\n\nNotes {} to {} of {of}, whole, from the oldest",
                    from + 1,
                    from + self.notes.len()
                );
                told.push_str(&match next {
                    Some(next) => format!(
                        "; `cursor: {next}` with the same `notes` and `chars` brings the next:"
                    ),
                    None => ", to the last:".into(),
                });
                for shown in &self.notes {
                    told.push_str(&format!("\n\n({}) {}", self.about(shown), shown.kept));
                }
                told
            }
            _ => self.window_told(),
        };
        if self.notes.iter().any(|shown| shown.replaced)
            && matches!(self.mode, Mode::Whole | Mode::Part { .. })
        {
            told.push_str(
                "\n\nA replaced note reads by its first line; `ref` with its id brings it whole.",
            );
        }
        if self.hid {
            told.push_str(&format!("\n\n{unpathed}"));
        }
        told
    }

    fn outline_told(&self, left: usize, chars: usize, at_most: usize) -> String {
        let all = self.notes.len() + left;
        let mut told = format!(
            "\n\nIts {all} notes hold {chars} characters, past the {at_most} a read brings whole, \
             so here is one line each: `ref` with a note's id brings that one whole, and `notes: \
             0` with `chars` (up to {ASKED_AT_MOST}) brings them whole in parts, from the oldest."
        );
        if left > 0 {
            told.push_str(&format!(
                " The {left} oldest are not listed here; `cursor: 0` with `chars` starts with them."
            ));
        }
        for shown in &self.notes {
            told.push_str(&format!(
                "\n- {} «{}» ({} characters)",
                self.about(shown),
                shown.kept,
                shown.one.body.chars().count()
            ));
        }
        told
    }

    fn window_told(&self) -> String {
        let asked = self.mode != Mode::Standing;
        let mut told = String::new();
        if !self.past_cap.is_empty() {
            let named: Vec<String> = self
                .past_cap
                .iter()
                .rev()
                .take(PAST_CAP_NAMED)
                .map(|one| format!("{} ({})", one.id, when(one.at)))
                .collect();
            let left = match self.past_cap.len().saturating_sub(PAST_CAP_NAMED) {
                0 => String::new(),
                n => format!(" and {n} older"),
            };
            told.push_str(&format!(
                "\n\n{} older note(s) past the {NOTES_ASKED_AT_MOST} characters notes are brought \
                 to; `ref` with a note's id brings it whole, newest first: {}{left}.",
                self.past_cap.len(),
                named.join(", ")
            ));
            if self.earlier > self.past_cap.len() {
                told.push_str(&format!(
                    " {} earlier note(s) before them were left out by the count.",
                    self.earlier - self.past_cap.len()
                ));
            }
        } else if self.earlier > 0 && (self.stated || !self.notes.is_empty()) {
            told.push_str(&match self.stated && !asked {
                true => format!(
                    "\n\n{} note(s) from before its state, or replaced since, left out; `notes` \
                     with a count brings the latest, 0 all of them.",
                    self.earlier
                ),
                false => format!(
                    "\n\n{} earlier note(s) left out; `notes` 0 brings them all.",
                    self.earlier
                ),
            });
        }
        for shown in &self.notes {
            told.push_str(&format!("\n\n({}) {}", self.about(shown), shown.kept));
        }
        let past_the_cap = self
            .notes
            .iter()
            .any(|shown| shown.cut && shown.one.body.chars().count() > NOTE_ASKED_UP_TO);
        if self.notes.iter().any(|shown| shown.cut) {
            told.push_str(&match (asked, past_the_cap) {
                (false, false) => format!(
                    "\n\nNotes past {NOTE_CLIPPED_AT} characters are cut; `ref` with a note's id \
                     brings that one whole, and `notes` with a count the latest."
                ),
                (false, true) => format!(
                    "\n\nNotes past {NOTE_CLIPPED_AT} characters are cut; `ref` with a note's id \
                     brings that one whole, and `notes` with a count brings the latest up to \
                     {NOTE_ASKED_UP_TO} characters each."
                ),
                (true, _) => format!(
                    "\n\nNotes past {NOTE_ASKED_UP_TO} characters are cut; `ref` with a note's \
                     id brings that one whole."
                ),
            });
        }
        told
    }
}
