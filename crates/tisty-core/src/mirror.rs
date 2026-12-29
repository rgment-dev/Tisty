//! A document and a file kept the same, one way or both. Each way stands alone; what cannot be told apart from
//! someone else's words waits, and nothing here knows whose file it is nor what it is for.

mod batch;
mod book;
mod form;
mod judge;
mod round;
mod route;

pub use batch::{Left, Mended, Step, Stopped, land, mended};
pub use book::{Book, Pause, Row, Unread};
pub use form::{Endings, Finish, Form, Part, Unfit};
pub(crate) use form::{fenced, unfenced};
pub use judge::{Act, Answer, Case, Drift, Side, Ways, Why, decide, weigh};
pub use round::{Desk, Stood, Thing, round};
pub use route::{Astray, laid};
