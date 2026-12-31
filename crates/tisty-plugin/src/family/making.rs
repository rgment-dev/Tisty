use super::{Does, Door, Exit, Family, Promised};
use crate::calls;
use crate::permission::{Class, Narrowing, Rule, rule};

pub const FAMILIES: &[Family] = &[
    calls::activity::FAMILY,
    calls::clock::FAMILY,
    calls::device::FAMILY,
    calls::drafts::FAMILY,
    calls::files::FAMILY,
    calls::filing::FAMILY,
    calls::history::FAMILY,
    calls::live::FAMILY,
    calls::mirror::FAMILY,
    calls::network::FAMILY,
    calls::noticed::FAMILY,
    calls::reviews::FAMILY,
    calls::scripts::FAMILY,
    calls::secrets::FAMILY,
    calls::store::FAMILY,
    #[cfg(tisty_flag = "plugin_talks")]
    calls::talks::FAMILY,
    calls::tending::FAMILY,
    calls::texts::FAMILY,
    calls::views::FAMILY,
];

const fn door(name: &'static str, does: Does, any: &'static [&'static str]) -> Door {
    Door {
        name,
        does,
        any,
        may: &[],
        gives: matches!(does, Does::Reads),
        grows: false,
        outside: false,
        exit: Exit::Stays,
        ready: false,
    }
}

pub(crate) const fn reads(name: &'static str, any: &'static [&'static str]) -> Door {
    door(name, Does::Reads, any)
}

pub(crate) const fn writes(name: &'static str, any: &'static [&'static str]) -> Door {
    door(name, Does::Writes, any)
}

pub(crate) const fn asks(name: &'static str, any: &'static [&'static str]) -> Door {
    door(name, Does::Asks, any)
}

pub(crate) const fn hears(name: &'static str, any: &'static [&'static str]) -> Door {
    door(name, Does::Hears, any)
}

impl Door {
    pub(crate) const fn may(self, may: &'static [&'static str]) -> Self {
        Self { may, ..self }
    }

    /// Of one that may ask the person first, as over a password, and then only tells.
    pub(crate) const fn gives(self) -> Self {
        Self {
            gives: true,
            ..self
        }
    }

    /// Of a read whose items never go nor move: one may only be said anew, in its place.
    #[allow(dead_code)]
    pub(crate) const fn grows(self) -> Self {
        Self {
            grows: true,
            ..self
        }
    }

    pub(crate) const fn outside(self) -> Self {
        Self {
            outside: true,
            ..self
        }
    }

    pub(crate) const fn leaves(self, exit: Exit) -> Self {
        Self { exit, ..self }
    }

    /// Said by whoever writes what answers it.
    #[allow(dead_code)]
    pub(crate) const fn ready(self) -> Self {
        Self {
            ready: true,
            ..self
        }
    }
}

pub(crate) const fn permission(id: &'static str, class: Class) -> Promised {
    narrowed(id, class, Narrowing::Nothing)
}

pub(crate) const fn narrowed(id: &'static str, class: Class, by: Narrowing) -> Promised {
    Promised {
        rule: rule(id, class, by),
        ready: false,
    }
}

/// No plugin may need it to be installed: always optional.
pub(crate) const fn delicate(id: &'static str, class: Class) -> Promised {
    Promised {
        rule: Rule {
            optional_only: true,
            ..rule(id, class, Narrowing::Nothing)
        },
        ready: false,
    }
}

impl Promised {
    // Only talking asks for it, and it may be held back.
    #[allow(dead_code)]
    pub(crate) const fn reviewed(self) -> Self {
        Self {
            rule: Rule {
                reviewed_only: true,
                ..self.rule
            },
            ..self
        }
    }

    /// Said once Tisty has what it opens.
    #[allow(dead_code)]
    pub(crate) const fn ready(self) -> Self {
        Self {
            ready: true,
            ..self
        }
    }
}
