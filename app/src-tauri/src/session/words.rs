use tisty_core::event::{Provenance, Way};

use super::Session;
use tisty_core::api::documents::docs;

impl Session {
    /// Where the words `run` writes come from. Whoever said it first stands: a sheet's words stay a sheet's all the
    /// way down, and one that converses with an agent is never lost inside another that does not. Only `Typed` gives
    /// way, to a write that finds words nobody told of.
    pub fn words_from<T>(&mut self, provenance: Provenance, run: impl FnOnce(&mut Self) -> T) -> T {
        let was = self.store.provenance().cloned();
        let said = match was.clone() {
            Some(first) if first.way != Some(Way::Typed) || provenance.way.is_some() => {
                first.talking(provenance.talks)
            }
            first => provenance.talking(first.is_some_and(|one| one.talks)),
        };
        self.store.words_from(Some(said));
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(self)));
        self.store.words_from(was);
        done.unwrap_or_else(|broke| std::panic::resume_unwind(broke))
    }

    /// Words the person typed into a document that read as `over`, which approves nothing of what was there.
    pub fn retell_typed(
        &mut self,
        file: &str,
        body: &str,
        hand: Option<String>,
        over: &str,
    ) -> bool {
        self.words_from(self.typed_over(file, Some(over)), |now| {
            now.retell(file, body, hand)
        })
    }

    pub fn print_here(&self, file: &str) -> String {
        docs::read(&self.paths.docs(), file)
            .map(|body| docs::print_of_text(&body))
            .unwrap_or_default()
    }

    // Typed over words the log never told of, nobody can say whose those were.
    pub(super) fn typed_over(&self, file: &str, over: Option<&str>) -> Provenance {
        let known = self
            .state
            .docs
            .values()
            .any(|one| one.file == file && one.print.is_some() && one.print.as_deref() == over);
        match known {
            true => Provenance::by(Way::Typed),
            false => Provenance::default(),
        }
    }
}
