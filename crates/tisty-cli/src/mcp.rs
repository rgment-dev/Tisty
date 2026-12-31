#[macro_use]
mod kept;

mod documents;
mod links;
mod programs;
mod tasks;

mod door;
mod turns;
mod workspace;

pub(crate) use kept::titled_task::open_task_titled;
pub(crate) use turns::noted_session::{Working, plan, task_titled, write_down};
pub(crate) use turns::open_task::{TURN_LEFT_UNWRITTEN, ready_to_say_done};
pub(crate) use turns::opening::{Ours, opening};
pub(crate) use turns::outside::{
    BRING_IT_IN, CARD_LEFT_OUTSIDE, COMMAND_LEAVES_OUTSIDE, COMMAND_LEAVES_OUTSIDE_FOR_AN_AGENT,
    FILE_LEFT_OUTSIDE, FILE_LEFT_OUTSIDE_FOR_AN_AGENT, FILES_LEFT_OUTSIDE, FILES_LEFT_THEN,
    HAND_IT_OVER, LEFT_OUTSIDE_UNASKED, WRITE_IT_IN,
};
pub(crate) use turns::published::{Did, Notice, Seen, noticed, told_together};
pub(crate) use workspace::catalogue::{is_tool, writes};
pub(crate) use workspace::plugin_guides;

use door::jsonrpc::Tally;
use door::serving;

use std::process::ExitCode;

use tisty_core::Paths;

pub fn serve(paths: Paths) -> anyhow::Result<ExitCode> {
    let mut tally = Tally::default();
    let ended = serving::served(&paths, &mut tally);
    tally.closed();
    ended
}

#[cfg(test)]
#[path = "mcp_test.rs"]
mod tests;
