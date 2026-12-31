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
    gone("agents.copyRule", "docs.create or docs.append"),
    gone(
        "agents.createHook",
        "docs.create, and files.setAside for the entry of one brought in",
    ),
    gone("agents.createRule", "docs.create or docs.append"),
    gone("agents.createSkill", "docs.create"),
    gone("agents.get", "docs.get, mirror.list and history.list"),
    gone("agents.getChanges", "reviews.list and history.compare"),
    gone("agents.getCopy", "history.list and history.get"),
    gone("agents.getDiff", "history.compare"),
    gone("agents.getHook", "docs.get, processes.list and mirror.list"),
    gone("agents.getMeters", "activity.get"),
    gone("agents.getReaders", "mirror.list"),
    gone("agents.getWaiting", "mirror.list, with unjoined"),
    gone("agents.keep", "reviews.open and history.restore"),
    gone("agents.list", "docs.list and mirror.list"),
    gone("agents.listDrafts", "reviews.list"),
    gone(
        "agents.listHooks",
        "docs.list, processes.list and files.read",
    ),
    gone("agents.moveSkill", "docs.setFields and docs.move"),
    gone("agents.openImport", "places.ask and mirror.set"),
    gone("agents.planSkill", "docs.setFields, with try"),
    gone("agents.resolveDraft", "reviews.open"),
    gone("agents.resolveShort", "docs.setFields or store.set"),
    gone("agents.runHook", "processes.run, with place and input"),
    gone("agents.runSync", "mirror.run"),
    gone("agents.setHeader", "docs.setFields"),
    gone("agents.setHere", "mirror.drop, of one thing"),
    gone("agents.setHook", "processes.keep and mirror.set"),
    gone("agents.setHookEntry", "files.setAside and files.putBack"),
    gone(
        "agents.setMeterMark",
        "store.set with the day, and activity.get from it",
    ),
    gone("agents.setSync", "mirror.pause"),
    gone("block.hold", "drafts.hold, with whenClosed as ask"),
    gone("linked.ask", "places.ask"),
    gone("linked.check", "mirror.list and history.list"),
    gone(
        "linked.get",
        "files.read, where passwords and keys come covered",
    ),
    gone("linked.propose", "mirror.set or mirror.drop"),
    gone(
        "linked.resolve",
        "reviews.open, history.restore or mirror.drop",
    ),
    gone("sheet.hold", "drafts.hold, drafts.save and drafts.drop"),
];

/// Each once every call it opens is one of those above.
pub const IN_MANIFEST: &[(&str, Going)] = &[
    permission(
        "agents.hooks",
        "mirror.runnable, processes.keep and processes.run",
    ),
    permission(
        "agents.write",
        "docs.add, docs.organize, mirror.out, mirror.obeyed and store.own",
    ),
    permission(
        "linked.resolve",
        "mirror.in, reviews.read and history.restore",
    ),
    permission("linked.status", "mirror.in or mirror.out"),
    permission("linked.write", "mirror.out"),
];
