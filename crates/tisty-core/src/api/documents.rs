//! Documents: bodies, versions, attachments, folders, the diary, the trash and what comes in from elsewhere.

pub use crate::{
    address, arriving, attach, awaiting, beside, diary, diary_day, docs, guide_seal, history,
    keepers, kinds, merge, policy, selecting, tidy, trash, untouched,
};

pub mod forgotten {
    pub use crate::forgotten::{Forgotten, at_random, forgotten, opened, opened_here};
}

pub mod joining {
    pub use crate::joining::{Candidate, keeper, relinked_all, shelved};
}

pub mod places {
    pub use crate::places::{Making, PLACES, Place, Places, Ruled, Rules};
}

pub mod tongues {
    pub use crate::tongues::TRANSLATION_KEY;
}

pub mod attached_text {
    pub use crate::attached_text::{Part, kind_of, part, read_as_text};
}

pub mod doubled {
    pub use crate::doubled::{Repeated, doubled, repeated};
}

pub mod entries {
    pub use crate::entries::{By, Entry, Piece, PieceKind, bytes, entries};
    pub use crate::entries_changed::{
        At, Changed, Unchanged, changed, corrected, put, shown, shown_words, without,
        without_words, words, woven,
    };
    pub use crate::entries_placed::{From, New, Placed, Unplaced, added, back, moved, taken};
    pub use crate::entry_names::{
        Known, Led, Named, Names, Reading, Seen, is_id, keep, named, place_of, print_at, seen,
        telling, telling_known,
    };
}

pub mod reached_since {
    pub use crate::reached_since::{as_it_went, as_they_went, reached_since};
}

pub mod dressing {
    pub use crate::dressing::dressed;
}

pub mod guarded {
    pub use crate::guarded::guarded;
}

pub mod leaving_word {
    pub use crate::leaving_word::{Dateline, drawn_key, to_word_drawn};
}

pub mod mending {
    pub use crate::mending::{Mend, mends};
}

pub mod out_of_sight {
    pub use crate::out_of_sight::{OUT_OF_SIGHT, in_sight, masked, unmasked};
}
