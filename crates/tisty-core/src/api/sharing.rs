//! Sharing: what the core guarantees before anything leaves, and the way it leaves; Folio lives behind its gate in `tisty-carrier`.

pub mod secrets_out {
    pub use crate::secrets_out::{Cut, REMOVED, all_cut, links_cut};
}

pub mod shaped {
    pub use crate::shaped::{Seals, Shaped, Unshaped, bare, data, events, table};
}

pub mod veiled {
    pub use crate::veil_key::VeilKey;
    pub use crate::veiled::{
        Found, Hides, Seal, Stopped, Told, Veiled, Veiler, holds_a_mark, missing, prints,
        says_more, text_of, told, told_while, told_whole, unnumbered, veiled, veiled_while, words,
    };
}

pub mod share_ways {
    pub use crate::share_ways::{Chosen, Offered, Route, Sent, Way, Ways};
}
