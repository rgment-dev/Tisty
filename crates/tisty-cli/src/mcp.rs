#[macro_use]
mod kept;

mod documents;
use documents::cards::{Held, Spot, card_alone, card_moved, carried_off, line_of};
use documents::echoed::{by_how_much, with_echo};
use documents::listed::{A_SUMMARY_IN_A_LIST, LISTED_AT_MOST, shortened};
use documents::loose::{left_loose, loose_words, named_twice, twice_words};
use documents::matched::{nearest, raw};
use documents::named::{
    holder, link_for_the_person, named_all, named_as, up_named, written_name, written_title,
};
use documents::told::{UNSETTLED, reread, retold, wrote};
use documents::wrapped::{room_for_a_notice, wrapped};

use documents::{
    attaching, diary, gists, guards, held_prints, ideas, papers, placed, refoldering, spoken,
    unflagging,
};

mod links;
use links::{both_ways, referencing};

mod programs;
use programs::{agents_kept, drafting, memory_reading, proposing};

mod tasks;
use tasks::left_undone::unticked;
use tasks::{
    chores, days, dropped, layered_reading, layered_writes, leading, left_open, mending, moving,
    note_files, owning, records, reference_items, reference_reading, saying, step_order,
    task_notes, task_reading, task_state, task_trail, tending,
};

pub(crate) use kept::own_task::ONE_OWNER;
pub(crate) use kept::titled_task::open_task_titled;

use kept::admitting::{admitted, seen_by, turned_away};
use kept::asked::scoped;
use kept::cause::CAUSE;
use kept::doc_names::{doc_named, doc_titled, linked_task, named_doc, page_task, title_of};
use kept::doc_placed::for_the_person;
use kept::folders::{as_path, folder_found, folder_named, trail};
use kept::newest::NEWEST_SHOWN;
use kept::own_task::INBOX_TAG;
use kept::refused::{Refused, moved};
use kept::shown::{grew, said, when};
use kept::store_opened::{opened, writing};
use kept::{
    asked, each, ended, hitching, layer_refs, lists, mistaken, parting, placing, quoting, read_as,
    sectioned, unpathing, worded,
};

mod door;
#[cfg(tisty_flag = "relay")]
use door::relayed;
use door::{jsonrpc, masking, serving, surface, tool_list, witnessed};

use door::calling::outline_of;
#[cfg(test)]
use door::calling::{answered, written_or_read};
use door::serving::{TOOLS_STAY_FRESH, VERSIONS};

mod turns;
use turns::{noted_session, open_task, opening, outside, published};

mod workspace;
pub(crate) use workspace::plugin_guides;
use workspace::{brain, catalogue, guide, helping, looking, pressing, recipes, resuming};

use ended::{history, named};

use asked::{Takes, only_what_it_takes, short_and_plain, text, what_it_takes, without_nulls};

use catalogue::{instructions, tools};
use gists::{A_GIST_IN_A_LINE, gist_of, gist_told};
use hitching::hitch;
use looking::{gone, how_it_ended};
use parting::{Part, WHOLE_UP_TO, nothing_between, part_asked};
use tisty_core::api::tasks::sourced::{alike, already};

pub(crate) use catalogue::{is_tool, writes};
pub(crate) use noted_session::{Working, plan, task_titled, write_down};
pub(crate) use open_task::{TURN_LEFT_UNWRITTEN, ready_to_say_done};
pub(crate) use opening::{Ours, opening};
pub(crate) use outside::{
    BRING_IT_IN, CARD_LEFT_OUTSIDE, COMMAND_LEAVES_OUTSIDE, COMMAND_LEAVES_OUTSIDE_FOR_AN_AGENT,
    FILE_LEFT_OUTSIDE, FILE_LEFT_OUTSIDE_FOR_AN_AGENT, FILES_LEFT_OUTSIDE, FILES_LEFT_THEN,
    HAND_IT_OVER, LEFT_OUTSIDE_UNASKED, WRITE_IT_IN,
};
pub(crate) use published::{Did, Notice, Seen, noticed, told_together};

use jsonrpc::{Tally, speaking_through};

use std::process::ExitCode;

use tisty_core::{Paths, order};

pub fn serve(paths: Paths) -> anyhow::Result<ExitCode> {
    let mut tally = Tally::default();
    let ended = serving::served(&paths, &mut tally);
    tally.closed();
    ended
}

#[cfg(test)]
#[path = "mcp_test.rs"]
mod tests;
