use std::path::Path;

use tisty_core::witness::{self, channel};
use tisty_sync::{MARKER, NAMED, STORE, SealedAs, Sealing};

use super::index::Index;
use super::ruling::{Rules, Ruling, word};
use super::{Cloud, forget_shape, mirror, sealing, standing};
use crate::{Here, Hitch, Remote, Seen};

impl Cloud {
    /// With no `.store-id` a sealed place holds no store anyone knows, and every machine stops there. Its word names that
    /// store, so one that just proved its key puts it back, after the word where that went too.
    pub(super) fn id_put_back(
        &self,
        here: &Here,
        tree: &Path,
        index: &mut Index,
        remote: &dyn Remote,
    ) -> Result<(), Hitch> {
        let id = format!("{STORE}/{MARKER}");
        let Some(sealed) = crate::sealed::reading(&self.root)
            .filter(|sealed| !index.tree.contains_key(&id) && self.is_home_to(here, sealed))
        else {
            return Ok(());
        };
        let Some(word_there) = self.missed_only(&id, &sealed, remote)? else {
            return Ok(());
        };
        let broke = |e: std::io::Error| Hitch::Broke(e.to_string());
        if !word_there {
            forget_shape(&here.data, tree);
            tisty_sync::raise_place(tree);
            tisty_sync::seal_word(tree, &sealed).map_err(broke)?;
            if tisty_sync::sealing_of(tree) != Sealing::Sealed(sealed.clone())
                || !mirror::sent(remote, tree, index, NAMED)?
            {
                return Ok(());
            }
        }
        let at = tree.join(STORE).join(MARKER);
        std::fs::create_dir_all(tree.join(STORE)).map_err(broke)?;
        tisty_core::store::write_atomic(&at, sealed.cloud.as_bytes())
            .map_err(|e| Hitch::Broke(e.to_string()))?;
        let sent = mirror::sent(remote, tree, index, &id);
        if !matches!(sent, Ok(true)) {
            let _ = std::fs::remove_file(&at);
        }
        if sent? {
            witness::note(
                channel::CLOUD,
                "the encrypted cloud had lost which store it holds, so it was said again",
                &[],
            );
        }
        Ok(())
    }

    fn is_home_to(&self, here: &Here, sealed: &SealedAs) -> bool {
        let ours = tisty_core::store::peek_identity(here.data.join(STORE));
        ours.is_some_and(|ours| ours.trim() == sealed.cloud)
            && standing::cloud_joined(&self.home, here)
            && sealing::Turning::left(&self.home).is_none()
    }

    /// Whether the word is still there, where all else is as a cloud in use: at rest, with nobody gone, its key the one in
    /// use, and a file that opens with it. None where any of that fails.
    fn missed_only(
        &self,
        id: &str,
        sealed: &SealedAs,
        remote: &dyn Remote,
    ) -> Result<Option<bool>, Hitch> {
        let Some(plain) = self.beneath() else {
            return Ok(None);
        };
        let left = |one: &Seen| one.name == id || one.name == tisty_core::moved::NAMED;
        if plain.list("")?.iter().any(left) {
            return Ok(None);
        }
        let text = word(&plain)?.map(|(text, _)| text);
        let rests = |text: &String| tisty_sync::sealing_in(text) == Sealing::Sealed(sealed.clone());
        if !text.as_ref().is_none_or(rests) {
            return Ok(None);
        }
        let ruling = Ruling::over(&plain, &self.home, &sealed.cloud);
        let (Rules::Key(turned) | Rules::NoKey { next: turned }) =
            ruling.rules(text.as_deref().unwrap_or_default())?;
        if turned != sealed.turned || !self.mark_stood(&plain, sealed, remote)? {
            return Ok(None);
        }
        let folds = remote.limits().folds_case;
        let all = remote.list("")?;
        let copies: Vec<&Seen> = all
            .iter()
            .filter(|one| !crate::sealed::stays_plain(&one.name, folds))
            .collect();
        let opens = sealing::opens_one(remote, &copies)? == Some(true);
        Ok(opens.then_some(text.is_some()))
    }

    // One missing or damaged is written again by whoever has the key, which proves nothing.
    fn mark_stood(
        &self,
        plain: &dyn Remote,
        sealed: &SealedAs,
        remote: &dyn Remote,
    ) -> Result<bool, Hitch> {
        let at = crate::marks::at(sealed.turned);
        let said = || -> Result<Option<Vec<u8>>, Hitch> {
            Ok(crate::marks::read(plain, &at)?.and_then(|found| found.said))
        };
        let before = said()?;
        if before.is_none() {
            return Ok(false);
        }
        remote.mark_up()?;
        Ok(said()? == before)
    }
}
