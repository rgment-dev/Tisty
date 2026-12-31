use crate::permission::Rule;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    /// Takes nothing from the person but time: when Tisty has no room it waits for one, and is never told to ask again.
    Reads,
    /// Written, or refused, however long it takes.
    Writes,
    /// May wait on the person, however long they take.
    Asks,
    /// Tisty makes it, and the plugin answers.
    Hears,
}

/// By where what a call does leaves Tisty. Only Tisty reads it: the contract never tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// It reads, or writes inside Tisty.
    Stays,
    Network,
    /// Another door than the network: a script, a file of the person's or what an agent reads.
    Beyond,
    /// Beyond too, and the person is asked once more in Tisty's window, in place of the question of the one that calls it.
    Runs,
    /// Beyond too, with nobody shown what, so a plugin that talked with an agent never makes it.
    Unseen,
}

impl Exit {
    pub const fn goes_beyond(self) -> bool {
        matches!(self, Self::Beyond | Self::Runs | Self::Unseen)
    }

    pub const fn sends(self) -> bool {
        !matches!(self, Self::Stays)
    }
}

/// One call of the next minor: who may make it, and whether Tisty already has what answers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Door {
    pub name: &'static str,
    pub does: Does,
    /// The permissions that open it, any of them, the least first. With none, it is open to every plugin.
    pub any: &'static [&'static str],
    /// Those only part of the call needs. Nobody looks at them before whoever answers.
    pub may: &'static [&'static str],
    /// Whether it hands over what something says and changes nothing, so it is judged again right before it does.
    pub gives: bool,
    /// Whether a read only gains: watched, it is told what came since and not all of it again.
    pub grows: bool,
    /// Whether a read looks past what Tisty holds, as in a folder of the person's: nothing says when that moves, so it is not watched.
    pub outside: bool,
    pub exit: Exit,
    /// A call that waits is not there for a plugin.
    pub ready: bool,
}

impl Door {
    pub const fn first(&self) -> &'static str {
        match self.any {
            [first, ..] => first,
            [] => "",
        }
    }

    pub const fn others(&self) -> &'static [&'static str] {
        match self.any {
            [_, others @ ..] => others,
            [] => &[],
        }
    }
}

/// A permission of the next minor. While it waits, no plugin that asks for it is let in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Promised {
    pub rule: Rule,
    pub ready: bool,
}

/// What one piece of the next minor adds, told in the file of that piece alone.
#[derive(Debug, Clone, Copy)]
pub struct Family {
    pub permissions: &'static [Promised],
    pub doors: &'static [Door],
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
pub const FAMILIES: &[Family] = &[];

#[cfg(tisty_flag = "plugin_api_next")]
mod making;
#[cfg(tisty_flag = "plugin_api_next")]
pub use making::FAMILIES;
#[cfg(tisty_flag = "plugin_api_next")]
pub(crate) use making::{asks, delicate, hears, narrowed, permission, reads, writes};

pub fn doors() -> impl Iterator<Item = &'static Door> {
    FAMILIES.iter().flat_map(|one| one.doors)
}

pub fn door(name: &str) -> Option<&'static Door> {
    doors().find(|one| one.name == name)
}

pub(crate) fn promised() -> impl Iterator<Item = &'static Promised> {
    FAMILIES.iter().flat_map(|one| one.permissions)
}

pub(crate) fn rules() -> impl Iterator<Item = &'static Rule> {
    promised().map(|one| &one.rule)
}

pub(crate) fn ready(name: &str) -> Option<&'static Door> {
    door(name).filter(|one| one.ready && one.does != Does::Hears)
}

pub(crate) fn waits(permission: &str) -> bool {
    #[cfg(any(test, feature = "testing"))]
    if testing::EARLY.get() {
        return false;
    }
    promised().any(|one| one.rule.id == permission && !one.ready)
}

#[cfg(any(test, feature = "testing"))]
pub mod testing {
    use std::cell::Cell;

    thread_local! {
        pub(super) static EARLY: Cell<bool> = const { Cell::new(false) };
    }

    /// No permission waits on this thread while what it gives is kept.
    #[must_use]
    pub struct Early(());

    pub fn early() -> Early {
        EARLY.set(true);
        Early(())
    }

    impl Drop for Early {
        fn drop(&mut self) {
            EARLY.set(false);
        }
    }
}

#[cfg(all(test, tisty_flag = "plugin_api_next"))]
#[path = "family_test.rs"]
mod tests;
