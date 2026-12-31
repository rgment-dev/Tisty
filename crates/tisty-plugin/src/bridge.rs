use crate::calls::{Ask, By, Lacks};
use crate::family::{self, Door, Exit};
use crate::manifest::{DIARY, Reach, Root};
use crate::record::{Grant, Installed};
use crate::sheets;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    TasksList,
    TasksGet,
    DocsList,
    DocsGet,
    LinksGetNetwork,
    LinksGetCard,
    LinksGetFile,
    LinksGetPreview,
    StoreGet,
    StoreSet,
    StoreDelete,
    StoreList,
    PlatformListWsl,
    SyncCheck,
    NetworkFetch,
    TasksCreate,
    TasksAddNote,
    LinkedList,
    LinkedGet,
    LinkedCheck,
    LinkedAsk,
    LinkedPropose,
    LinkedResolve,
    ProcessesRun,
    SettingsGet,
    AgentsCheck,
    AgentsList,
    AgentsGetWaiting,
    AgentsGetReaders,
    AgentsPlanSkill,
    AgentsGetMeters,
    TasksSearch,
    TasksListLists,
    DocsListFolders,
    DocsSearch,
    DocsListBlocks,
    DocsListEntries,
    DocsDraw,
    AgentsGet,
    AgentsGetDiff,
    AgentsGetCopy,
    AgentsKeep,
    AgentsGetChanges,
    AgentsResolveChange,
    AgentsSetHere,
    AgentsAddLead,
    AgentsCreateRule,
    AgentsCopyRule,
    AgentsCreateSkill,
    AgentsMoveSkill,
    AgentsResolveShort,
    AgentsListHooks,
    AgentsGetHook,
    AgentsCreateHook,
    AgentsSetHeader,
    AgentsSetHook,
    AgentsRunHook,
    AgentsSetHookEntry,
    AgentsSetMeterMark,
    AgentsOpenImport,
    AgentsListDrafts,
    AgentsResolveDraft,
    AgentsRunSync,
    AgentsSetSync,
    DocsUpdate,
    DocsAppend,
    DocsAddEntry,
    DocsCreate,
    DocsUnflag,
    DocsMoveEntry,
    DocsUpdateEntry,
    DocsDeleteEntry,
    TasksListRecords,
    TasksListNotes,
    AgentsListSessions,
    NoticesShow,
    UiSetItems,
    TreeShow,
    /// A call of the next minor, which says the rest of itself.
    Next(&'static Door),
}

pub const METHODS: &[(&str, Method)] = &[
    ("tasks.list", Method::TasksList),
    ("tasks.get", Method::TasksGet),
    ("docs.list", Method::DocsList),
    ("docs.get", Method::DocsGet),
    ("links.getNetwork", Method::LinksGetNetwork),
    ("links.getCard", Method::LinksGetCard),
    ("links.getFile", Method::LinksGetFile),
    ("links.getPreview", Method::LinksGetPreview),
    ("store.get", Method::StoreGet),
    ("store.set", Method::StoreSet),
    ("store.delete", Method::StoreDelete),
    ("store.list", Method::StoreList),
    ("platform.listWsl", Method::PlatformListWsl),
    ("sync.check", Method::SyncCheck),
    ("network.fetch", Method::NetworkFetch),
    ("tasks.create", Method::TasksCreate),
    ("tasks.addNote", Method::TasksAddNote),
    ("linked.list", Method::LinkedList),
    ("linked.get", Method::LinkedGet),
    ("linked.check", Method::LinkedCheck),
    ("linked.ask", Method::LinkedAsk),
    ("linked.propose", Method::LinkedPropose),
    ("linked.resolve", Method::LinkedResolve),
    ("processes.run", Method::ProcessesRun),
    ("settings.get", Method::SettingsGet),
    ("agents.check", Method::AgentsCheck),
    ("agents.list", Method::AgentsList),
    ("agents.getWaiting", Method::AgentsGetWaiting),
    ("agents.getReaders", Method::AgentsGetReaders),
    ("agents.planSkill", Method::AgentsPlanSkill),
    ("agents.getMeters", Method::AgentsGetMeters),
    ("tasks.search", Method::TasksSearch),
    ("tasks.listLists", Method::TasksListLists),
    ("docs.listFolders", Method::DocsListFolders),
    ("docs.search", Method::DocsSearch),
    ("docs.listBlocks", Method::DocsListBlocks),
    ("docs.listEntries", Method::DocsListEntries),
    ("docs.draw", Method::DocsDraw),
    ("agents.get", Method::AgentsGet),
    ("agents.getDiff", Method::AgentsGetDiff),
    ("agents.getCopy", Method::AgentsGetCopy),
    ("agents.keep", Method::AgentsKeep),
    ("agents.getChanges", Method::AgentsGetChanges),
    ("agents.resolveChange", Method::AgentsResolveChange),
    ("agents.setHere", Method::AgentsSetHere),
    ("agents.addLead", Method::AgentsAddLead),
    ("agents.createRule", Method::AgentsCreateRule),
    ("agents.copyRule", Method::AgentsCopyRule),
    ("agents.createSkill", Method::AgentsCreateSkill),
    ("agents.moveSkill", Method::AgentsMoveSkill),
    ("agents.resolveShort", Method::AgentsResolveShort),
    ("agents.listHooks", Method::AgentsListHooks),
    ("agents.getHook", Method::AgentsGetHook),
    ("agents.createHook", Method::AgentsCreateHook),
    ("agents.setHeader", Method::AgentsSetHeader),
    ("agents.setHook", Method::AgentsSetHook),
    ("agents.runHook", Method::AgentsRunHook),
    ("agents.setHookEntry", Method::AgentsSetHookEntry),
    ("agents.setMeterMark", Method::AgentsSetMeterMark),
    ("agents.openImport", Method::AgentsOpenImport),
    ("agents.listDrafts", Method::AgentsListDrafts),
    ("agents.resolveDraft", Method::AgentsResolveDraft),
    ("agents.runSync", Method::AgentsRunSync),
    ("agents.setSync", Method::AgentsSetSync),
    ("docs.update", Method::DocsUpdate),
    ("docs.append", Method::DocsAppend),
    ("docs.addEntry", Method::DocsAddEntry),
    ("docs.create", Method::DocsCreate),
    ("docs.unflag", Method::DocsUnflag),
    ("docs.moveEntry", Method::DocsMoveEntry),
    ("docs.updateEntry", Method::DocsUpdateEntry),
    ("docs.deleteEntry", Method::DocsDeleteEntry),
    ("tasks.listRecords", Method::TasksListRecords),
    ("tasks.listNotes", Method::TasksListNotes),
    ("agents.listSessions", Method::AgentsListSessions),
    ("notices.show", Method::NoticesShow),
    ("ui.setItems", Method::UiSetItems),
    (
        <crate::calls::trees::TreeShow as crate::calls::Call>::NAME,
        Method::TreeShow,
    ),
];

// What a frame may call that the window answers by itself, each with the permission that opens it.
pub const WINDOW_METHODS: &[(&str, &str)] = &[
    ("docs.openLink", READ),
    ("ui.open", "ui.open"),
    ("ui.copy", "ui.copy"),
    ("ui.save", "ui.save"),
    ("ui.leave", "ui.views"),
    ("sync.run", "sync.run"),
    ("block.get", "ui.blocks"),
    ("block.resize", "ui.blocks"),
    ("block.open", "ui.blocks"),
    ("block.setDrawing", "ui.blocks"),
    ("block.propose", "ui.blocks"),
    ("block.hold", "ui.blocks"),
    ("block.update", "blocks.write"),
    ("sheet.hold", crate::sheets::OWN),
    ("card.resize", "ui.cards"),
    ("card.openMenu", "ui.cards"),
    ("card.copyPath", "ui.cards"),
    ("card.setEditing", "ui.cards"),
];

pub const FREE: &[&str] = &["permissions.check", "permissions.ask"];

pub const PLUGIN_METHODS: &[(&str, Option<&str>)] = &[
    ("ping", None),
    ("look.changed", None),
    ("settings.changed", Some("settings.own")),
    ("command.run", Some("ui.commands")),
    ("capture.keep", Some("ui.capture")),
    ("events.changed", Some("events.hear")),
    ("permissions.changed", None),
    ("block.changed", Some("ui.blocks")),
    ("block.decided", Some("ui.blocks")),
    ("block.draw", Some("ui.blocks")),
    ("sheet.changed", Some(crate::sheets::OWN)),
    ("card.changed", Some(crate::cards::PERMISSION)),
    ("folder.changed", Some(crate::trees::PERMISSION)),
    ("share.create", Some("share.provider")),
    ("share.renew", Some("share.provider")),
    ("share.delete", Some("share.provider")),
    ("share.check", Some("share.provider")),
];

// Any of them may ask the person for the files it needs: none does anything before that yes.
pub const LINKED: &[&str] = &[
    "linked.status",
    "linked.read",
    "linked.write",
    "linked.resolve",
];

pub const READ: &str = "docs.read";
const WRITE: &str = "docs.write";
#[cfg(tisty_flag = "plugin_api_next")]
pub const ADD: &str = "docs.add";
const HISTORY: &str = "history.";
pub const LOCKED: &str = "docs.locked";
pub const PRIVATE: &str = "docs.private";

/// Any of them lets a plugin know whether the person lets assistants in.
#[cfg(tisty_flag = "plugin_api_next")]
pub const KNOWS_OF_ASSISTANTS: &[&str] = &[
    READ,
    PRIVATE,
    "activity.read",
    "agents.read",
    #[cfg(tisty_flag = "plugin_talks")]
    "talks.open",
];

// Served by the window itself, never as bridge methods.
// A round a plugin asks for is set out by the window, so it is told and settled as any other.
pub const IN_WINDOW: &[&str] = &[
    "ui.commands",
    "ui.views",
    "ui.blocks",
    "ui.open",
    "ui.copy",
    crate::cards::PERMISSION,
    "sync.run",
];

// Served outside the bridge too: the window tells a plugin the saves it may hear and asks it to share what the person
// sends through it, the MCP reads its guide to agents, a block's own window writes its fence back and a frame saves
// a file, through commands that judge the grant themselves.
pub const ELSEWHERE: &[&str] = &[
    "events.hear",
    "mcp.guide",
    "blocks.write",
    "ui.save",
    "share.provider",
    // Judged where the capture hands the words over, before any frame sees them.
    crate::capture::PERMISSION,
    crate::sheets::OWN,
    crate::sheets::OTHERS,
    // Opens no call: it only tells the person what the package brings.
    "libraries.bundled",
];

pub const NOT_YET: &[&str] = &[
    "docs.protect",
    "sync.linked",
    "share.folio",
    "mcp.tools",
    "mcp.guard",
    "editor.inside",
    "settings.tisty",
];

/// Whether a plugin may be given it: Tisty has what it opens.
pub fn served(permission: &str) -> bool {
    published(permission) && !family::waits(permission)
}

/// Whether who writes a plugin is told of it. One of the next minor is, from the day it is named.
pub fn published(permission: &str) -> bool {
    !NOT_YET.contains(&permission)
}

impl Method {
    pub fn named(said: &str) -> Option<Self> {
        METHODS
            .iter()
            .find(|(name, _)| *name == said)
            .map(|(_, method)| *method)
            .or_else(|| family::ready(said).map(Self::Next))
    }

    /// Whether any plugin may make it, with nothing granted. What it answers is still judged on what it holds.
    pub const fn is_free(self) -> bool {
        matches!(self, Self::Next(door) if door.any.is_empty())
    }

    pub const fn permission(self) -> &'static str {
        match self {
            Self::TasksList | Self::TasksGet | Self::TasksListLists | Self::TasksSearch => {
                "tasks.read"
            }
            Self::DocsList
            | Self::DocsGet
            | Self::DocsListFolders
            | Self::DocsSearch
            | Self::DocsListBlocks
            | Self::DocsListEntries
            | Self::DocsDraw => READ,
            // A file is seen only beside a task or a document the network shows.
            Self::LinksGetNetwork
            | Self::LinksGetCard
            | Self::LinksGetFile
            | Self::LinksGetPreview => "links.read",
            Self::StoreGet | Self::StoreSet | Self::StoreDelete | Self::StoreList => {
                crate::own::PERMISSION
            }
            Self::PlatformListWsl => "platform.wsl",
            Self::SyncCheck => "sync.read",
            Self::NetworkFetch => crate::share::NETWORK,
            Self::TasksCreate | Self::TasksAddNote => "tasks.write",
            Self::LinkedList | Self::LinkedGet => "linked.read",
            // The least of them: any linked permission opens it, as `holds_linked` judges.
            Self::LinkedCheck | Self::LinkedAsk => "linked.status",
            Self::LinkedPropose => "linked.write",
            Self::LinkedResolve => "linked.resolve",
            Self::ProcessesRun => "processes.run",
            Self::SettingsGet => crate::settings::PERMISSION,
            Self::TasksListRecords | Self::TasksListNotes => "tasks.journal",
            Self::AgentsListSessions => "agents.sessions",
            Self::AgentsCheck
            | Self::AgentsList
            | Self::AgentsGetWaiting
            | Self::AgentsGetReaders
            | Self::AgentsPlanSkill
            | Self::AgentsGetMeters
            | Self::AgentsListDrafts
            | Self::AgentsGet => "agents.read",
            Self::AgentsGetDiff
            | Self::AgentsGetCopy
            | Self::AgentsKeep
            | Self::AgentsGetChanges
            | Self::AgentsResolveChange => "agents.resolve",
            Self::AgentsSetHere
            | Self::AgentsAddLead
            | Self::AgentsCreateRule
            | Self::AgentsCopyRule
            | Self::AgentsCreateSkill
            | Self::AgentsMoveSkill
            | Self::AgentsResolveShort
            | Self::AgentsResolveDraft
            | Self::AgentsRunSync
            | Self::AgentsSetSync
            | Self::AgentsSetHeader => "agents.write",
            Self::AgentsListHooks
            | Self::AgentsGetHook
            | Self::AgentsCreateHook
            | Self::AgentsSetHook
            | Self::AgentsRunHook
            | Self::AgentsSetHookEntry
            | Self::AgentsSetMeterMark => "agents.hooks",
            Self::AgentsOpenImport => "agents.import",
            Self::DocsUpdate
            | Self::DocsAddEntry
            | Self::DocsAppend
            | Self::DocsCreate
            | Self::DocsUnflag
            | Self::DocsMoveEntry
            | Self::DocsUpdateEntry
            | Self::DocsDeleteEntry => "docs.write",
            Self::NoticesShow => "notices.show",
            Self::UiSetItems => "ui.bars",
            Self::TreeShow => crate::trees::PERMISSION,
            Self::Next(door) => door.first(),
        }
    }

    /// Every call is named, so one that comes later is not let out unasked by an oversight.
    pub const fn exit(self) -> Exit {
        match self {
            Self::NetworkFetch => Exit::Network,
            Self::ProcessesRun | Self::AgentsRunHook => Exit::Runs,
            Self::AgentsRunSync | Self::AgentsSetSync => Exit::Unseen,
            Self::LinkedPropose
            | Self::LinkedResolve
            | Self::AgentsKeep
            | Self::AgentsResolveChange
            | Self::AgentsSetHere
            | Self::AgentsAddLead
            | Self::AgentsCreateRule
            | Self::AgentsCopyRule
            | Self::AgentsCreateSkill
            | Self::AgentsMoveSkill
            | Self::AgentsResolveShort
            | Self::AgentsResolveDraft
            | Self::AgentsSetHeader
            | Self::AgentsCreateHook
            | Self::AgentsSetHook
            | Self::AgentsSetHookEntry => Exit::Beyond,
            Self::TasksList
            | Self::TasksGet
            | Self::DocsList
            | Self::DocsGet
            | Self::LinksGetNetwork
            | Self::LinksGetCard
            | Self::LinksGetFile
            | Self::LinksGetPreview
            | Self::StoreGet
            | Self::StoreSet
            | Self::StoreDelete
            | Self::StoreList
            | Self::PlatformListWsl
            | Self::SyncCheck
            | Self::TasksCreate
            | Self::TasksAddNote
            | Self::LinkedList
            | Self::LinkedGet
            | Self::LinkedCheck
            | Self::LinkedAsk
            | Self::SettingsGet
            | Self::AgentsCheck
            | Self::AgentsList
            | Self::AgentsGetWaiting
            | Self::AgentsGetReaders
            | Self::AgentsPlanSkill
            | Self::AgentsGetMeters
            | Self::TasksSearch
            | Self::TasksListLists
            | Self::DocsListFolders
            | Self::DocsSearch
            | Self::DocsListBlocks
            | Self::DocsListEntries
            | Self::DocsDraw
            | Self::AgentsGet
            | Self::AgentsGetDiff
            | Self::AgentsGetCopy
            | Self::AgentsGetChanges
            | Self::AgentsListHooks
            | Self::AgentsGetHook
            | Self::AgentsSetMeterMark
            | Self::AgentsOpenImport
            | Self::AgentsListDrafts
            | Self::DocsUpdate
            | Self::DocsAppend
            | Self::DocsAddEntry
            | Self::DocsCreate
            | Self::DocsUnflag
            | Self::DocsMoveEntry
            | Self::DocsUpdateEntry
            | Self::DocsDeleteEntry
            | Self::TasksListRecords
            | Self::TasksListNotes
            | Self::AgentsListSessions
            | Self::NoticesShow
            | Self::UiSetItems
            | Self::TreeShow => Exit::Stays,
            Self::Next(door) => door.exit,
        }
    }

    /// The permission it needs together with its own.
    pub const fn also(self) -> Option<&'static str> {
        match self {
            Self::AgentsOpenImport => None,
            Self::AgentsListSessions | Self::TasksListRecords | Self::TasksListNotes => {
                Some("tasks.read")
            }
            Self::AgentsCheck
            | Self::AgentsList
            | Self::AgentsGetWaiting
            | Self::AgentsGetReaders
            | Self::AgentsPlanSkill
            | Self::AgentsGetMeters
            | Self::AgentsGet
            | Self::AgentsGetDiff
            | Self::AgentsGetCopy
            | Self::AgentsKeep
            | Self::AgentsGetChanges
            | Self::AgentsResolveChange
            | Self::AgentsSetHere
            | Self::AgentsAddLead
            | Self::AgentsCreateRule
            | Self::AgentsCopyRule
            | Self::AgentsCreateSkill
            | Self::AgentsMoveSkill
            | Self::AgentsResolveShort
            | Self::AgentsRunSync
            | Self::AgentsSetSync
            | Self::AgentsListHooks
            | Self::AgentsGetHook
            | Self::AgentsCreateHook
            | Self::AgentsSetHook
            | Self::AgentsRunHook
            | Self::AgentsSetHookEntry
            | Self::AgentsSetMeterMark
            | Self::AgentsListDrafts
            | Self::AgentsResolveDraft
            | Self::AgentsSetHeader => Some(READ),
            Self::DocsListBlocks => Some("ui.blocks"),
            _ => None,
        }
    }

    pub fn beside(self) -> &'static [&'static str] {
        match self {
            Self::DocsList
            | Self::DocsGet
            | Self::DocsListFolders
            | Self::DocsSearch
            | Self::DocsListBlocks
            | Self::DocsListEntries
            | Self::DocsDraw => &[PRIVATE],
            // An entry in the sidebar or an option in a menu: each is judged by its own.
            Self::UiSetItems => &["ui.views", sheets::OWN, sheets::OTHERS],
            // They write what was not there and touch nothing that was.
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::DocsAppend | Self::DocsAddEntry | Self::DocsCreate => &[ADD],
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::StoreGet | Self::StoreSet | Self::StoreDelete | Self::StoreList => {
                &[crate::calls::store::SYNCED]
            }
            #[cfg(tisty_flag = "plugin_api_next")]
            Self::NetworkFetch => &[
                crate::calls::network::SITE,
                crate::calls::network::LOCAL,
                crate::calls::network::SIGN_IN,
            ],
            Self::Next(door) => door.others(),
            _ => &[],
        }
    }
}

/// What the person's policy lets other plugins see of a class of documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    Visible,
    Own,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind<'a> {
    pub seen: Seen,
    pub types: &'a [String],
}

impl Kind<'_> {
    pub const DOC: Self = Self {
        seen: Seen::Visible,
        types: &[],
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target<'a> {
    Task {
        list: Option<&'a str>,
    },
    Doc {
        folders: &'a [String],
        /// The folder of Tisty's own it is in, wherever the person's folders put it below that one.
        root: Option<Root>,
        held_back: bool,
        kind: Kind<'a>,
    },
}

// Judged on what was loaded, never on what the call said: a task read by id answers for the list it is in.
// The list or folder the person chose wins over the reach the plugin declared.
pub fn reaches(record: &Installed, permission: &str, target: Target<'_>) -> bool {
    let covers = |grant: &Grant| match (&grant.within, &grant.reach, target) {
        (_, Reach::Root(asked), Target::Doc { root, .. }) => root == Some(*asked),
        (Some(chosen), _, Target::Task { list: Some(at) }) => chosen == at,
        (Some(chosen), _, Target::Doc { folders, .. }) => folders.contains(chosen),
        (Some(_), _, _) => false,
        (None, Reach::Everything, _) => true,
        (None, Reach::List(list), Target::Task { list: Some(at) }) => list == at,
        (None, Reach::Folder(folder), Target::Doc { folders, .. }) => folders.contains(folder),
        _ => false,
    };
    let covered = || {
        record
            .granted
            .iter()
            .any(|grant| grant.id == permission && record.within_ceiling(grant) && covers(grant))
    };
    let named = |kind: &String| match permission {
        READ => reads_type(record, kind),
        WRITE => kind == DIARY && writes_the_diary(record),
        // Reading what is kept apart lets nobody into its history, which is asked for on its own.
        one if one.starts_with(HISTORY) => reads_type(record, kind) && covered(),
        _ => false,
    };
    let granted = match target {
        Target::Doc { kind, .. } => match kind.seen {
            Seen::Hidden => false,
            Seen::Own => !kind.types.is_empty() && kind.types.iter().all(named),
            Seen::Visible => covered() || kind.types.iter().any(named),
        },
        Target::Task { .. } => covered(),
    };
    let open = match target {
        Target::Doc {
            held_back: true, ..
        } => unlocks(record),
        _ => true,
    };
    granted && open
}

fn reads_type(record: &Installed, kind: &str) -> bool {
    record.granted.iter().any(|grant| {
        grant.id == PRIVATE
            && record.within_ceiling(grant)
            && matches!(&grant.reach, Reach::Type(one) if one == kind)
    })
}

fn writes_the_diary(record: &Installed) -> bool {
    record.granted.iter().any(|grant| {
        grant.id == WRITE && grant.reach == Reach::Diary && record.within_ceiling(grant)
    })
}

// What the window checks is checked again here: a call reaches Rust only from a frame, and Rust trusts no frame.
pub fn holds(record: &Installed, permission: &str) -> bool {
    record
        .granted
        .iter()
        .any(|grant| grant.id == permission && record.within_ceiling(grant))
}

/// Whether the person lets it talk with an agent.
pub fn may_talk(record: &Installed) -> bool {
    holds(record, "talks.open")
}

/// Which of the times a manifest asks for one permission count.
pub type Fits<'a> = &'a dyn Fn(&Grant) -> bool;

pub fn missing(record: &Installed, permission: &'static str) -> Lacks {
    missing_of(record, permission, &|_| true)
}

pub fn missing_of(record: &Installed, permission: &'static str, fits: Fits<'_>) -> Lacks {
    let off = record
        .off()
        .iter()
        .any(|off| off.id == permission && fits(off));
    Lacks {
        by: By::Person,
        permission,
        ask: match off {
            true => still(record, Some(permission), fits),
            false => Ask::Never,
        },
    }
}

/// Off for a no of the person, or because nobody has asked them yet.
pub fn still(record: &Installed, permission: Option<&str>, fits: Fits<'_>) -> Ask {
    let mut off = record.off().into_iter().filter(|one| fits(one));
    match off.any(|one| Some(&*one.id) == permission && record.is_unasked(one)) {
        true => Ask::Now,
        false => Ask::Settings,
    }
}

/// Whether a permission was granted with no folder to hold it to, as what is outside Tisty takes.
pub fn holds_whole(record: &Installed, permission: &str) -> bool {
    record.granted.iter().any(|grant| {
        grant.id == permission
            && grant.reach == Reach::Everything
            && grant.within.is_none()
            && record.within_ceiling(grant)
    })
}

/// Whether a permission was granted over a folder of Tisty's own, so only then is one looked for.
pub fn reaches_root(record: &Installed, permission: &str) -> bool {
    record
        .granted
        .iter()
        .any(|grant| grant.id == permission && matches!(grant.reach, Reach::Root(_)))
}

/// Given over that very folder of Tisty's own, never over all or over one of the person's.
pub fn holds_root(record: &Installed, permission: &str, root: Root) -> bool {
    record.granted.iter().any(|grant| {
        grant.id == permission && grant.reach == Reach::Root(root) && record.within_ceiling(grant)
    })
}

pub fn holds_linked(record: &Installed) -> bool {
    LINKED.iter().any(|one| holds(record, one))
}

pub fn unlocks(record: &Installed) -> bool {
    record
        .granted
        .iter()
        .any(|grant| grant.id == LOCKED && record.within_ceiling(grant))
}

#[cfg(test)]
#[path = "bridge_test.rs"]
mod tests;
