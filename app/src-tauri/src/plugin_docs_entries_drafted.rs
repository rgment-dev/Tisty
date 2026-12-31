use super::*;

/// What an entry says, by the id it goes by now.
pub struct Said {
    pub id: String,
    pub words: String,
    /// Names what it says, heading and all.
    pub print: String,
    /// Names what its whole document says.
    pub whole: String,
    pub by: By,
    at: At,
}

/// What puts words over those of an entry.
pub type Make<'a> = dyn Fn(&Said) -> Result<String, Fault> + 'a;
/// Told what its document is to say, and the print the entry goes by in it, right before it is written.
pub type Sends<'a> = dyn Fn(&str, &str) -> Result<(), Fault> + 'a;

/// The entry that id leads to in those words, or none rather than another one.
pub fn said(now: &Session, kept: &Kept, body: &str, entry: &str) -> Option<Said> {
    if !entries::is_id(entry) {
        return None;
    }
    let by = By::of(policy::class_unread(&now.state, kept), body);
    let read = now.entries_as_they_are(kept, body, by);
    let found = read.found(entry)?;
    Some(Said {
        words: entries::words(body, by, found.at).ok()?,
        id: found.id.clone(),
        print: found.print.clone(),
        whole: docs::print_of_text(body),
        by,
        at: found.at,
    })
}

/// The page of a year only holds its months.
pub fn holds_none(now: &Session, kept: &Kept) -> bool {
    kept.page_of.is_none() && policy::class_unread(&now.state, kept) == policy::DIARY
}

impl Asked<'_> {
    fn put_in(
        &self,
        now: &Session,
        (id, entry): (&str, &str),
        make: &Make<'_>,
        about: &Sends<'_>,
    ) -> Result<Change, Fault> {
        let kept = doc_named(&now.state, id).ok_or(Refused::Missing)?;
        if holds_none(now, kept) {
            return Err(Refused::Unfit.into());
        }
        self.judged(now, id, Ideas::InPlace, |was| {
            let one = said(now, kept, was, entry).ok_or(Refused::Missing)?;
            let words = make(&one)?;
            let whole = entries::woven(was, one.by, one.at, &words).map_err(unchanged)?;
            let will = docs::settled(&whole);
            let print = entries::print_at(&will, one.by, one.at).ok_or(Refused::Unfit)?;
            about(&will, &print)?;
            Ok(whole)
        })
    }

    /// What its document would say, with nothing written.
    pub fn would_say(&self, of: (&str, &str), make: &Make<'_>) -> Option<String> {
        let now = crate::held(self.session);
        let change = self.put_in(&now, of, make, &|_, _| Ok(())).ok()?;
        Some(change.will)
    }

    pub fn put_drafted(
        &self,
        of: (&str, &str),
        make: &Make<'_>,
        about: &Sends<'_>,
    ) -> Result<Written, Fault> {
        let (mut now, alone) = held_alone(self.session).map_err(refused)?;
        let change = self.put_in(&now, of, make, about)?;
        let whose = self.whose(shown_as(change.class, &change.was), &change.file);
        if change.was == change.will {
            return crate::plugin_docs::written(
                &change.file,
                &change.was,
                &change.was,
                whose.told(),
            );
        }
        self.rewrite(&mut now, &alone, change, whose, Keeps::AsAlways)
    }
}
