//! A document and a file kept the same, one way or both. Each way stands alone; what cannot be told apart from
//! someone else's words waits, and nothing here knows whose file it is nor what it is for.

mod asking;
mod batch;
mod book;
mod born;
mod calls;
mod came;
mod earlier;
mod filed;
mod form;
mod judge;
mod keys;
mod letting;
mod owned;
mod parted;
mod released;
mod round;
mod route;
mod shaped;
mod sides;
mod union;
mod waiting;

pub use crate::pieces::{Against, Does, Kind, Piece, does, runs_in};
pub use asking::Asking;
pub use batch::{Left, Mended, Step, Stopped, land, mended};
pub(crate) use book::kept_files;
pub use book::{Book, Grant, Parted, Pause, Row, Spot, Unread};
pub use calls::{Called, Given, Half, Line, MOST_CALLS, Shell};
pub use came::{Comes, Lands, Outside, Texts, born_of, settling, words_of};
pub use earlier::{Calling, Earlier, EarlierHere};
pub use filed::FILED;
pub use form::{Born, Endings, Finish, Form, Part, Shape, Taken, Unfit};
pub(crate) use form::{fenced, unfenced};
pub use judge::{Act, Answer, Case, Drift, Side, Ways, Why, decide, weigh};
pub use keys::{Arriving, Keys, KeysSaid, Leaving};
pub use letting::{Agreed, Halted, LetsGo, foresee_let_go, let_go, let_go_agreed};
pub use owned::{Of, Owned};
pub use released::{RELEASED, Released};
pub use round::{Desk, Foreseen, Stood, Thing, foresee, round};
pub use route::{Astray, laid};
pub use shaped::{Formed, Gives, Shaped, Unformed, unformed};
pub use sides::{Sides, read_as, sides, still, would, would_all};
pub use union::{
    Calls, DRAWER, Due, Held, Here, Laid, Lets, MOST_AT_ONCE, MOST_TARGETS, Owns, Place, Set,
    Target, Union, Unset, due, named, signed, unsigned,
};
pub use waiting::{Waiting, waiting, waits};
