//! The passwords of what a plugin hears, covered before it hears them.

/// Whether what covers can tell a password from any other word. Until it can, no call of these may be let in.
#[cfg(test)]
pub const TELLS_THEM_APART: bool = false;

const ALL_OF_IT: &str = "••••••••";

pub struct Cover {
    off: bool,
    #[cfg(test)]
    tells: Option<fn(&str) -> String>,
}

impl Cover {
    /// Off only for a plugin the person let have them.
    pub fn new(off: bool) -> Self {
        Self {
            off,
            #[cfg(test)]
            tells: None,
        }
    }

    /// As one that can tell them apart will do.
    #[cfg(test)]
    pub fn telling(tells: fn(&str) -> String) -> Self {
        Self {
            off: false,
            tells: Some(tells),
        }
    }

    pub fn is_off(&self) -> bool {
        self.off
    }

    /// The text of that piece with what is secret covered, and how many were.
    pub fn over(&self, _piece: &str, text: &str) -> (String, u32) {
        #[cfg(test)]
        if let Some(tells) = self.tells {
            let covered = tells(text);
            let many = u32::from(covered != text);
            return (covered, many);
        }
        match self.off || text.is_empty() {
            true => (text.to_owned(), 0),
            false => (ALL_OF_IT.to_owned(), 1),
        }
    }
}
