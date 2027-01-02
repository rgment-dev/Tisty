pub(crate) mod brought;
pub(crate) mod called;
pub(crate) mod calls;
pub(crate) mod deciding;
mod fits;
mod told;
mod words;

use crate::plugins::Pass;
use crate::plugins::asking::LetsIn;
use tisty_plugin::bridge::Method;
use tisty_plugin::calls::things::{Outcome, Settled};
use tisty_plugin::record::Installed;

pub(crate) use brought::{became, made, made_of_draft, proposed_as};
pub(crate) use called::{files, goes_into, leave, reads, sent, shown_to, take_back, waits};
pub(crate) use fits::{assistants_run, fits_a_change, fits_something_new};
pub(crate) use told::{
    Place, follows, is_own, may_read, place_of, shown, told_print, told_there, with_agents, within,
};
pub(crate) use words::{headers_told, readable, words};

pub(crate) const READ: &str = "reviews.read";
pub(crate) const PROPOSE: &str = "reviews.propose";
pub(crate) const DOCS: &str = "docs.read";
/// Either of them lets a plugin follow what it proposed itself.
const OF_ITS_OWN: [&str; 2] = [READ, PROPOSE];

/// What it may reach by what it was granted now, for a yes of the person or what they are told of it.
pub(crate) fn judging(lets_in: LetsIn, record: &Installed) -> Option<Pass> {
    lets_in(record, Method::named("reviews.open")?).ok()
}

pub(crate) fn settled(answer: Outcome, review: Option<String>) -> Settled {
    Settled {
        answer,
        things: Vec::new(),
        print: None,
        review,
    }
}
