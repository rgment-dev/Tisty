// Copied as they stood from v1.60.0 and from origin/main (standing for 1.61.0); only each VERSION is spelled out.
pub mod v1_60 {
    use std::path::Path;

    use crate::Trouble;

    pub const NAMED: &str = "tisty.toml";
    const SEALED: &str = "sealed";
    const SEALING: &str = "sealing";
    /// The oldest release that may write in a place this build arranges; a later change to the place raises it.
    pub const NEEDS: &str = "1.34.0";
    pub const SEALS: &str = "1.35.0";
    pub const TURNS: &str = "1.36.0";
    const COPYING_ON: &str = "copying:seal:";
    const COPYING_OFF: &str = "copying:unseal:";
    const CLOSED: &str = "closed:";

    mod tisty_core {
        pub const VERSION: &str = "1.60.0";
        pub mod diary {
            /// The first release that keeps the diary from agents; an older one hands it to them like any page.
            pub const SINCE: &str = "1.48.0";
        }
        pub fn released(said: &str) -> Option<(u64, u64, u64, bool)> {
            let said = said.split('+').next()?;
            let (core, finished) = match said.split_once('-') {
                Some((core, _)) => (core, false),
                None => (said, true),
            };
            let mut parts = core.split('.');
            let mut next = || parts.next()?.parse().ok();
            Some((next()?, next()?, next()?, finished))
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Turn {
        On,
        Off,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Sealing {
        Unsaid,
        Plain,
        Copying(Turn),
        Closed,
        Sealed(String),
    }

    fn said_in(line: &str, key: &str) -> Option<String> {
        let (name, said) = line.split_once('=')?;
        (name.trim() == key).then(|| said.trim().trim_matches('"').to_string())
    }

    /// A release this build cannot read is taken for a later one: guessing it older would write where it must not.
    pub fn needs_later(needs: &str) -> bool {
        let ours = [
            NEEDS,
            SEALS,
            TURNS,
            tisty_core::diary::SINCE,
            tisty_core::VERSION,
        ]
        .into_iter()
        .filter_map(tisty_core::released)
        .max();
        match (tisty_core::released(needs), ours) {
            (Some(needs), Some(ours)) => needs > ours,
            _ => true,
        }
    }

    pub fn sealing_of(dest: &Path) -> Sealing {
        match std::fs::read_to_string(dest.join(NAMED)) {
            Ok(text) => sealing_in(&text),
            Err(_) => Sealing::Unsaid,
        }
    }

    // A copy whose way this build cannot tell stops everyone, as a closed place does.
    pub fn sealing_in(text: &str) -> Sealing {
        let said = text.parse::<toml_edit::DocumentMut>().ok();
        let word = |key: &str| match &said {
            Some(said) => said
                .get(key)
                .and_then(toml_edit::Item::as_str)
                .map(str::to_string),
            None => text.lines().find_map(|line| said_in(line, key)),
        };
        match (word(SEALING), word(SEALED)) {
            (Some(phase), _) if phase.starts_with(COPYING_ON) => Sealing::Copying(Turn::On),
            (Some(phase), _) if phase.starts_with(COPYING_OFF) => Sealing::Copying(Turn::Off),
            (Some(_), _) => Sealing::Closed,
            (None, Some(cloud)) => Sealing::Sealed(cloud),
            (None, None) => Sealing::Plain,
        }
    }

    pub fn sealed_against(dest: &Path, reading: Option<&str>) -> Option<Trouble> {
        let at = || dest.display().to_string();
        match (sealing_of(dest), reading) {
            (Sealing::Closed, _) => Some(Trouble::Sealing(at())),
            (Sealing::Copying(Turn::On), Some(_)) | (Sealing::Copying(Turn::Off), None) => {
                Some(Trouble::Sealing(at()))
            }
            (Sealing::Unsaid | Sealing::Copying(_), _) | (Sealing::Plain, None) => None,
            (Sealing::Sealed(cloud), Some(ours)) if cloud == ours => None,
            (Sealing::Sealed(_), _) => Some(Trouble::Sealed(at())),
            (Sealing::Plain, Some(_)) => Some(Trouble::Unsealed(at())),
        }
    }

    fn phase_of(said: &toml_edit::DocumentMut) -> Option<&str> {
        said.get(SEALING).and_then(toml_edit::Item::as_str)
    }

    fn claim_of(phase: &str) -> Option<&str> {
        [COPYING_ON, COPYING_OFF, CLOSED]
            .into_iter()
            .find_map(|way| phase.strip_prefix(way))
    }

    pub fn claim_in(text: &str) -> Option<String> {
        let said = text.parse::<toml_edit::DocumentMut>().ok()?;
        phase_of(&said).and_then(claim_of).map(str::to_string)
    }
}

pub mod rc2 {
    use std::path::Path;

    use crate::Trouble;

    pub const NAMED: &str = "tisty.toml";
    const SEALED: &str = "sealed";
    const SEALING: &str = "sealing";
    /// The oldest release that may write in a place this build arranges; a later change to the place raises it.
    pub const NEEDS: &str = "1.34.0";
    pub const SEALS: &str = "1.35.0";
    pub const TURNS: &str = "1.36.0";
    const COPYING_ON: &str = "copying:seal:";
    const COPYING_OFF: &str = "copying:unseal:";
    const CLOSED: &str = "closed:";

    mod tisty_core {
        pub const VERSION: &str = "1.61.0";
        pub mod diary {
            /// The first release that keeps the diary from agents; an older one hands it to them like any page.
            pub const SINCE: &str = "1.48.0";
        }
        pub mod policy {
            pub const POLICY_SINCE: &str = "1.61.0";
        }
        pub fn released(said: &str) -> Option<(u64, u64, u64, bool)> {
            let said = said.split('+').next()?;
            let (core, finished) = match said.split_once('-') {
                Some((core, _)) => (core, false),
                None => (said, true),
            };
            let mut parts = core.split('.');
            let mut next = || parts.next()?.parse().ok();
            Some((next()?, next()?, next()?, finished))
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Turn {
        On,
        Off,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Sealing {
        Unsaid,
        Plain,
        Copying(Turn),
        Closed,
        Sealed(String),
    }

    fn said_in(line: &str, key: &str) -> Option<String> {
        let (name, said) = line.split_once('=')?;
        (name.trim() == key).then(|| said.trim().trim_matches('"').to_string())
    }

    /// A release this build cannot read is taken for a later one: guessing it older would write where it must not.
    pub fn needs_later(needs: &str) -> bool {
        let ours = [
            NEEDS,
            SEALS,
            TURNS,
            tisty_core::diary::SINCE,
            tisty_core::policy::POLICY_SINCE,
            tisty_core::VERSION,
        ]
        .into_iter()
        .filter_map(tisty_core::released)
        .max();
        match (tisty_core::released(needs), ours) {
            (Some(needs), Some(ours)) => needs > ours,
            _ => true,
        }
    }

    pub fn sealing_of(dest: &Path) -> Sealing {
        match std::fs::read_to_string(dest.join(NAMED)) {
            Ok(text) => sealing_in(&text),
            Err(_) => Sealing::Unsaid,
        }
    }

    // A copy whose way this build cannot tell stops everyone, as a closed place does.
    pub fn sealing_in(text: &str) -> Sealing {
        let said = text.parse::<toml_edit::DocumentMut>().ok();
        let word = |key: &str| match &said {
            Some(said) => said
                .get(key)
                .and_then(toml_edit::Item::as_str)
                .map(str::to_string),
            None => text.lines().find_map(|line| said_in(line, key)),
        };
        match (word(SEALING), word(SEALED)) {
            (Some(phase), _) if phase.starts_with(COPYING_ON) => Sealing::Copying(Turn::On),
            (Some(phase), _) if phase.starts_with(COPYING_OFF) => Sealing::Copying(Turn::Off),
            (Some(_), _) => Sealing::Closed,
            (None, Some(cloud)) => Sealing::Sealed(cloud),
            (None, None) => Sealing::Plain,
        }
    }

    pub fn sealed_against(dest: &Path, reading: Option<&str>) -> Option<Trouble> {
        let at = || dest.display().to_string();
        match (sealing_of(dest), reading) {
            (Sealing::Closed, _) => Some(Trouble::Sealing(at())),
            (Sealing::Copying(Turn::On), Some(_)) | (Sealing::Copying(Turn::Off), None) => {
                Some(Trouble::Sealing(at()))
            }
            (Sealing::Unsaid | Sealing::Copying(_), _) | (Sealing::Plain, None) => None,
            (Sealing::Sealed(cloud), Some(ours)) if cloud == ours => None,
            (Sealing::Sealed(_), _) => Some(Trouble::Sealed(at())),
            (Sealing::Plain, Some(_)) => Some(Trouble::Unsealed(at())),
        }
    }

    fn phase_of(said: &toml_edit::DocumentMut) -> Option<&str> {
        said.get(SEALING).and_then(toml_edit::Item::as_str)
    }

    fn claim_of(phase: &str) -> Option<&str> {
        [COPYING_ON, COPYING_OFF, CLOSED]
            .into_iter()
            .find_map(|way| phase.strip_prefix(way))
    }

    pub fn claim_in(text: &str) -> Option<String> {
        let said = text.parse::<toml_edit::DocumentMut>().ok()?;
        phase_of(&said).and_then(claim_of).map(str::to_string)
    }
}
