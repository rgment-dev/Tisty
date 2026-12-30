//! A document and a file kept the same, one way or both. Each way stands alone; what cannot be told apart from
//! someone else's words waits, and nothing here knows whose file it is nor what it is for.

mod batch;
mod book;
mod form;
mod judge;
mod owned;
mod round;
mod route;
mod union;

pub use batch::{Left, Mended, Step, Stopped, land, mended};
pub(crate) use book::kept_files;
pub use book::{Book, Grant, Pause, Row, Unread};
pub use form::{Born, Endings, Finish, Form, Part, Shape, Taken, Unfit};
pub(crate) use form::{fenced, unfenced};
pub use judge::{Act, Answer, Case, Drift, Side, Ways, Why, decide, weigh};
pub use owned::{Of, Owned};
pub use round::{Desk, Foreseen, Stood, Thing, foresee, let_go, round};
pub use route::{Astray, laid};
pub use union::{
    DRAWER, Due, Held, Here, Laid, Lets, MOST_AT_ONCE, MOST_TARGETS, Owns, Place, Set, Target,
    Union, Unset, due, named, signed, unsigned,
};
