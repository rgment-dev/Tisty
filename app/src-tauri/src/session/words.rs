use tisty_core::event::{Telling, Way, Whence};
use tisty_core::model::Kept;

use super::Session;
use tisty_core::api::documents::docs;

impl Session {
    /// Where the words `run` writes come from. Whoever said it first stands: a sheet's words stay a sheet's all the
    /// way down, and one that converses with an agent is never lost inside another that does not. Only `Typed` gives
    /// way, to a write that finds words nobody told of.
    pub fn words_from<T>(&mut self, whence: Whence, run: impl FnOnce(&mut Self) -> T) -> T {
        let was = self.store.whence().cloned();
        let said = match was {
            Some(first) if first.way != Some(Way::Typed) || whence.way.is_some() => {
                first.talking(whence.talks)
            }
            first => whence.talking(first.is_some_and(|one| one.talks)),
        };
        self.writing_from(said, run)
    }

    fn writing_from<T>(&mut self, said: Whence, run: impl FnOnce(&mut Self) -> T) -> T {
        let was = self.store.words_from(Some(said));
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(self)));
        self.store.words_from(was);
        done.unwrap_or_else(|broke| std::panic::resume_unwind(broke))
    }

    /// As `words_from`, for words Tisty takes out of `file`: the mark of an agent goes along, and nothing else.
    pub fn taken_from<T>(&mut self, file: &str, run: impl FnOnce(&mut Self) -> T) -> T {
        self.telling(self.state.telling_of(file), run)
    }

    pub fn telling<T>(&mut self, which: Telling, run: impl FnOnce(&mut Self) -> T) -> T {
        let was = self.store.telling(Telling::None);
        self.store.telling(was.clone().and(which));
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(self)));
        self.store.telling(was);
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

    /// A document where Tisty wrote the new name of a page: its words stay of whoever wrote them, not of who named it.
    pub(crate) fn relabelled(
        &mut self,
        file: &str,
        body: &str,
        hand: Option<String>,
        over: &str,
    ) -> bool {
        let mut all = self.state.docs.values();
        let whose = all.find(|one| one.file == file).and_then(Kept::whose);
        self.words_from(self.typed_over(file, Some(over)), |now| {
            let mut said = now.store.whence().cloned().unwrap_or_default();
            said.worded = whose;
            now.writing_from(said, |now| now.retell(file, body, hand))
        })
    }

    /// What Tisty keeps read of its own documents, for whoever only looks them up in it. It holds nothing of a plugin's.
    pub(crate) fn index_of(paths: &tisty_core::Paths) -> Option<tisty_core::cache::Cache> {
        tisty_core::cache::Cache::open(paths.cache()).ok().flatten()
    }

    pub fn print_here(&self, file: &str) -> String {
        docs::read(&self.paths.docs(), file)
            .map(|body| docs::print_of_text(&body))
            .unwrap_or_default()
    }

    // Typed over words the log never told of, nobody can say whose those were.
    pub(super) fn typed_over(&self, file: &str, over: Option<&str>) -> Whence {
        let known = self
            .state
            .docs
            .values()
            .any(|one| one.file == file && one.print.is_some() && one.print.as_deref() == over);
        match known {
            true => Whence::by(Way::Typed),
            false => Whence::default(),
        }
    }
}
