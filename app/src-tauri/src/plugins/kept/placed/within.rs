//! One file of a place, for whoever needs more of it than what it says now.

use std::path::{Path, PathBuf};

use tisty_core::api::sharing::veiled::{Hides, Seal, Stopped, says_more, text_of, veiled_while};
use tisty_core::api::syncing::linked;
use tisty_plugin::calls::files::PlaceKind;
use tisty_plugin::calls::{Cause, Refused};
use tisty_plugin::closed::{self, Shut};
use tisty_plugin::placed::Placed;

use super::reading::{Unasked, looking, reached, taken, unopened};
use super::standing::{Here, Stood, same, shown as shown_plain};
use crate::platform::{Current, Facts};

/// Where it is never reaches a plugin.
pub(crate) struct Within<'a> {
    here: &'a Here<'a>,
    pub(crate) place: &'a Placed,
    inside: Option<&'a str>,
    unasked: Unasked<'a>,
    stood: Stood,
}

/// Hands that file to `look`, there or not.
pub(crate) fn within<T>(
    private: &Path,
    place: &Placed,
    inside: Option<&str>,
    look: impl FnOnce(&Within<'_>) -> T,
) -> Result<T, Refused> {
    looking(private, place, |here, unasked| {
        Ok(look(&Within {
            here,
            place,
            inside,
            unasked,
            stood: here.stands(place),
        }))
    })
}

impl Within<'_> {
    /// Where the place is, as all that Tisty keeps of its files says it. One that does not open is not looked at.
    pub(crate) fn root(&self) -> PathBuf {
        let real = self.stood.real.as_deref().unwrap_or(&self.place.real);
        PathBuf::from(shown_plain(real))
    }

    pub(crate) fn at(&self) -> PathBuf {
        let steps = self.inside.into_iter().flat_map(|inside| inside.split('/'));
        steps.fold(self.root(), |at, step| at.join(step))
    }

    /// Why nothing of the place can be looked at now, if nothing can.
    pub(crate) fn away(&self) -> Option<Refused> {
        self.stood
            .real
            .is_none()
            .then(|| unopened(self.stood.state))
    }

    /// Whether it may be asked for, by its name and by where it is. One that is gone may.
    pub(crate) fn judged(&self) -> Result<(), Refused> {
        let folder = self.place.kind == PlaceKind::Folder;
        let named = self.inside.is_some();
        let stream = || self.inside.is_some_and(|one| one.contains(':'));
        if folder != named || (Current::BACKSLASH_PATHS && stream()) {
            return Err(match folder {
                true if !named => Refused::Unfit,
                _ => Refused::Missing,
            });
        }
        if closed::path(&self.at(), false) == Some(Shut::Keys) {
            return Err(Refused::Unfit);
        }
        if self.away().is_some() {
            return Ok(());
        }
        match reached(self.here, self.place, self.inside, self.unasked) {
            Ok(_) => Ok(()),
            Err(Refused::Missing) => self.gone_as_said(),
            Err(why) => Err(why),
        }
    }

    // What is there on its way has to be written in the only way it is judged by.
    fn gone_as_said(&self) -> Result<(), Refused> {
        let at = self.at();
        let there = at
            .ancestors()
            .find_map(|one| Some((one, one.canonicalize().ok()?)));
        match there.is_some_and(|(said, real)| same(Path::new(&shown_plain(&real)), said)) {
            true => Ok(()),
            false => Err(Refused::For(Cause::Link)),
        }
    }

    /// What it says now, or none when it is not there.
    pub(crate) fn says(&self) -> Result<Option<Vec<u8>>, Refused> {
        if let Some(why) = self.away() {
            return Err(why);
        }
        match taken(
            self.here,
            self.place,
            self.inside,
            linked::READ_AT_MOST,
            self.unasked,
        ) {
            Ok((_, bytes)) => Ok(Some(bytes)),
            Err(Refused::Missing) => self.gone_as_said().map(|()| None),
            Err(why) => Err(why),
        }
    }
}

/// The words of a file with all it hides under marks, and how many those are; nothing when they cannot be covered.
pub(crate) fn covered(
    name: &str,
    bytes: &[u8],
    seal: &Seal,
    stopped: Stopped<'_>,
) -> Result<(String, usize), Refused> {
    let text = text_of(bytes).ok_or(Refused::Unfit)?;
    let shown = veiled_while(&text, Hides::of(name), seal, stopped).ok_or(Refused::Cancelled)?;
    match says_more(bytes, Some(&shown.text), stopped).ok_or(Refused::Cancelled)? {
        true => Err(Refused::Unfit),
        false => Ok((shown.text, shown.found.len())),
    }
}
