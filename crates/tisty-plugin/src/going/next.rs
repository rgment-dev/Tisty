use super::{Going, PERMISSIONS};

const fn gone(name: &'static str, instead: &'static str) -> Going {
    Going {
        name,
        since: "1.1",
        instead,
    }
}

const fn permission(name: &'static str, instead: &'static str) -> (&'static str, Going) {
    (PERMISSIONS, gone(name, instead))
}

pub const CALLS: &[Going] = &[
    gone("agents.addLead", "mirror.set"),
    gone("agents.check", "places.ask and places.list"),
    gone("agents.copyRule", "docs.create"),
    gone("agents.createHook", "docs.create"),
    gone("agents.createRule", "docs.create or docs.append"),
    gone("agents.createSkill", "docs.create"),
    gone("agents.get", "docs.get and mirror.list"),
    gone("agents.getChanges", "reviews.list and history.compare"),
    gone("agents.getCopy", "history.list and history.get"),
    gone("agents.getDiff", "history.compare"),
    gone("agents.getHook", "docs.get and mirror.list"),
    gone("agents.getMeters", "activity.get"),
    gone("agents.getReaders", "mirror.list"),
    gone("agents.getWaiting", "places.ask and files.list"),
    gone("agents.keep", "reviews.open and history.restore"),
    gone("agents.list", "docs.list and mirror.list"),
    gone("agents.listDrafts", "reviews.list"),
    gone("agents.listHooks", "docs.list and mirror.list"),
    gone("agents.listSessions", "activity.get"),
    gone("agents.moveSkill", "docs.setFields"),
    gone("agents.openImport", "places.ask and mirror.set"),
    gone("agents.planSkill", "mirror.set, with try"),
    gone("agents.resolveChange", "reviews.open"),
    gone("agents.resolveDraft", "reviews.open"),
    gone("agents.resolveShort", "mirror.set"),
    gone("agents.runHook", "processes.run"),
    gone("agents.runSync", "mirror.run"),
    gone("agents.setHeader", "docs.setFields"),
    gone("agents.setHere", "mirror.pause"),
    gone("agents.setHook", "processes.keep and mirror.set"),
    gone("agents.setHookEntry", "mirror.set or mirror.drop"),
    gone("agents.setMeterMark", "store.set"),
    gone("agents.setSync", "mirror.pause"),
    gone("block.hold", "drafts.hold"),
    gone("docs.unflag", "docs.updateEntry"),
    gone("linked.ask", "places.ask"),
    gone("linked.check", "mirror.list"),
    gone("linked.get", "files.read"),
    gone("linked.list", "files.list"),
    gone("linked.propose", "mirror.set"),
    gone(
        "linked.resolve",
        "reviews.open, history.restore or mirror.drop",
    ),
    gone("links.getFile", "files.list"),
    gone("links.getPreview", "files.read, as a preview"),
    gone("platform.listWsl", "places.ask"),
    gone("sheet.hold", "drafts.hold"),
];

pub const IN_MANIFEST: &[(&str, Going)] = &[
    permission(
        "agents.hooks",
        "mirror.runnable, processes.keep and processes.run",
    ),
    permission("agents.import", "mirror.in"),
    permission("agents.read", "docs.read, activity.read and reviews.read"),
    permission(
        "agents.resolve",
        "docs.add, docs.organize, mirror.out and history.restore",
    ),
    permission("agents.sessions", "activity.read"),
    permission(
        "agents.write",
        "docs.add, docs.organize, mirror.out, mirror.obeyed and history.restore",
    ),
    permission("linked.read", "files.read"),
    permission("linked.resolve", "mirror.in and history.restore"),
    permission("linked.status", "files.read"),
    permission("linked.write", "mirror.out"),
    permission(
        "platform.wsl",
        "a folder the person chooses with places.ask",
    ),
];
