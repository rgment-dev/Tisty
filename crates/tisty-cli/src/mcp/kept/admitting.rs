use tisty_core::{Paths, State};

use super::cause::CAUSE;
use super::hitching::{self, hitch};
use super::refused::Refused;
use super::sights;
use super::telling::speaking_through;
use crate::mcp::kept::call_ended::Ended;

pub(in crate::mcp) fn turned_away(paths: &Paths) -> Refused {
    CAUSE.set(Some(Ended::Refused("noAgent")));
    let _ = tisty_core::api::mcp::agent::knock(paths, speaking_through().as_deref());
    Refused::Unable(
        "no agent is registered on this machine. The person turns one on in Tisty's settings, \
         under Agents."
            .into(),
    )
}

pub(in crate::mcp) fn admitted(
    paths: &Paths,
) -> Result<Option<(State, tisty_core::DeviceId)>, Refused> {
    let config = hitching::whole_here(paths)?;
    let Some(agent) = config.agent_id else {
        return Ok(None);
    };
    seen_by(paths, agent)
}

pub(in crate::mcp) fn seen_by(
    paths: &Paths,
    agent: tisty_core::DeviceId,
) -> Result<Option<(State, tisty_core::DeviceId)>, Refused> {
    let mut state = tisty_core::cache::project(&paths.store(), paths.cache()).map_err(hitch)?;
    sights::out_of_sight(paths, &mut state, Some(&agent));
    state.hung_out_of_sight();
    // The log says who may write, not the settings file an agent could edit itself.
    Ok(state.agents.contains(&agent).then_some((state, agent)))
}
