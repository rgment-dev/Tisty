//! Sharing: what the core guarantees before anything leaves, and the way it leaves; Folio lives behind its gate in `tisty-carrier`.

pub mod secrets_out {
    pub use crate::secrets_out::{Cut, REMOVED, all_cut, links_cut};
}

pub mod shaped {
    pub use crate::shaped::{Seals, Shaped, Unshaped, data, events, table};
    pub use crate::strokes::draws_too_much;
}

pub mod veiled {
    pub use crate::veil_key::VeilKey;
    pub use crate::veiled::{
        Found, Hides, Seal, Told, Veiled, Veiler, holds_a_mark, told, told_whole, unnumbered,
        veiled, words,
    };
}

pub mod share_ways {
    pub use crate::share_ways::{Chosen, Offered, Route, Sent, Way, Ways};
}
