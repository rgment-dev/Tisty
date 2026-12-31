use tisty_core::{Paths, State, Store};

use super::admitting::{admitted, turned_away};
use super::hitching::hitch;
use super::refused::Refused;
use super::telling::speaking_through;

pub(in crate::mcp) fn writing(paths: &Paths) -> tisty_core::api::documents::history::Writer<'_> {
    tisty_core::api::documents::history::Writer::now(paths.data(), speaking_through())
}

pub(in crate::mcp) fn opened(paths: &Paths) -> Result<(State, Store), Refused> {
    let Some((state, agent)) = admitted(paths)? else {
        return Err(turned_away(paths));
    };
    let key = tisty_core::signing::mine(paths, &agent);
    let store = Store::open(paths.store(), agent)
        .map_err(hitch)?
        .signing_with(key)
        .speaking_through(speaking_through());
    Ok((state, store))
}
