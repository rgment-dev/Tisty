mod agreeing;
mod aside;
mod builtin;
mod card;
mod carried;
mod draft;
mod found;
mod gate;
mod header;
mod header_fault;
mod homes;
pub mod hook_client;
pub mod hook_run;
pub mod hook_script;
mod hook_yes;
pub mod hooks_went;
mod joined;
mod kept;
mod ledger;
mod lent;
mod proposal;
mod rooted;
mod shown;
mod standing;
mod subs;
mod switched;
mod trigger;
mod went;

pub use agreeing::{Agreeing, Approved, Hand, agreeing, hand};
pub use aside::put_aside;
pub use builtin::{BUILTIN, Bundled, builtin, shipped, shipped_skills, skill_of, taught};
pub(crate) use card::disguises;
pub use card::{
    Card, Endings, GLOBAL, KEY, Kind, brought, card_split, claimed, doc_of, hook_doc, invisible,
    leveled, meant_for, new_name, recarded, rendered, script_split,
};
pub use carried::{Carried, Links, Old, Room, carried, links, switch};
pub use draft::{
    COPILOT_ENVELOPE, DRAFT_BYTES_AT_MOST, DRAFT_FILES_AT_MOST, DRAFTS_WAITING_AT_MOST, MEMORY,
    Making, ONE_FILE_AT_MOST, ONE_FILE_MEMORY, SKILL_FILE, Undrafted, Whom, documents, draft_print,
    drafted, holds_memory, making_of, memory_section, suggested, taken_by, tisty_memory,
    trigger_of, whoms,
};
pub use found::{Found, Place, Skip, brought_in, found};
pub(crate) use gate::placed_by_person_or;
pub use gate::{Admitted, Asked, Gate, Seen, gate, gate_holding, gate_saying, unclaimed};
pub use header::{Renamed, renamed, skill_head, skill_header, with_skill_header, with_trigger};
pub use header_fault::{HeaderFault, header_fault};
pub use homes::{
    KNOWN, Told, assistant_folders, assistant_root, guarded_folders, home_here,
    inside_an_assistant, told_here,
};
pub use hook_yes::{
    drop_scripts, drop_stale_scripts, hooks_folder, keep_script, script_at, script_kept,
    scripts_of, yes_for_linux, yes_of,
};
pub use joined::joined;
pub use kept::{KEPT_AT_MOST, Kept, Origin, from_now, kept, kept_from, read_kept};
pub use ledger::{Brought, BroughtFrom, HookYes, Ledger, Reach};
pub use lent::gate_of_distro;
pub use proposal::{
    HOOK_LINES_AT_MOST, PROPOSAL_AT_MOST, PROPOSAL_LINES_AT_MOST, Unfit, proposable,
};
pub use rooted::{
    FOLDER, ICON, computer_of, holding, holds, holds_folder, of_computer, owning, owns, root_of,
    roots, tree, trees, unhooks,
};
pub use shown::{OwnFront, Shown, own_front, own_front_mended, shown};
pub use standing::{
    Standing, Target, adopted, at_rest, bring, for_linux, lacks, lead_in, lead_out, lead_withdrawn,
    led_at_rest, let_go, overwritable, overwrite, reclaimed, removed, removed_as_written,
    restorable, restore, restored, round, seen, shipped_copy, standing, the_mirrors, unshipped,
    unwritten, vanished, wanted, with_line,
};
pub use subs::{computer_folder, room, sub_folders, sub_id};
pub use switched::{Switches, handed_over};
pub use trigger::{EXTENSIONS, Event, TIMEOUT_AT_MOST, Tools, Trigger, extension, hook_name};
pub use went::{Went, arrive, go_over, not_yet, spent, unset};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    NoConsent,
    Off,
    Held,
    AgentsOwn,
    Empty,
    NoCard,
    Name,
    NotText,
    BrokenFence,
    TooBig,
    Linked,
    Skipped(Skip),
    Secret(String),
    Unattributed,
    Changed,
    NoSuchBackup,
    Foreign,
    Fronted,
    Damaged,
    Io(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let said = match self {
            Self::NoConsent => "this computer has not been allowed to read or write agent files",
            Self::Off => "sync is turned off for this assistant",
            Self::Held => {
                "a document in this file changed without the person's approval, so the file is left as it is"
            }
            Self::AgentsOwn => "the agent writes this file itself, so Tisty only reads it",
            Self::Empty => "there is nothing to write, and an agent file is never emptied",
            Self::NoCard => "the document carries no agent card",
            Self::Name => "the name or level cannot be written as an agent address",
            Self::NotText => "the file is not UTF-8 text",
            Self::BrokenFence => "the code block that holds the file is no longer whole",
            Self::TooBig => "the file is larger than a document may hold",
            Self::Linked => "the file is a link, and writing would replace the link",
            Self::Skipped(why) => return write!(f, "the file is left out: {why:?}"),
            Self::Secret(told) => {
                return write!(f, "the file reads like it holds a credential ({told})");
            }
            Self::Unattributed => {
                "the change cannot be told apart from the other documents in the file"
            }
            Self::Changed => "the file changed while it was being written, so it was left alone",
            Self::NoSuchBackup => "there is no such backup",
            Self::Foreign => "Tisty did not write this file, so its own skill leaves it as it is",
            Self::Fronted => {
                "the rule starts with its own front matter, which this agent's heading would clash with"
            }
            Self::Damaged => {
                "what was agreed on this computer cannot be read now, so nothing is written over it"
            }
            Self::Io(why) => why,
        };
        f.write_str(said)
    }
}

impl From<std::io::Error> for Refused {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

impl From<crate::linked::Fault> for Refused {
    fn from(e: crate::linked::Fault) -> Self {
        use crate::linked::Fault;
        match e {
            Fault::TooBig => Self::TooBig,
            Fault::Linked => Self::Linked,
            Fault::Changed => Self::Changed,
            Fault::NoSuchBackup => Self::NoSuchBackup,
            Fault::Io(why) => Self::Io(why),
        }
    }
}

impl From<crate::Error> for Refused {
    fn from(e: crate::Error) -> Self {
        Self::Io(e.to_string())
    }
}

// Outside every folder that sync, parcels and backups carry, so nothing here leaves this computer.
pub fn folder(data: &std::path::Path) -> std::path::PathBuf {
    data.join("agents")
}

fn link(at: &std::path::Path) -> bool {
    crate::linked::link(at)
}

pub use crate::linked::{path_key, same_file};
