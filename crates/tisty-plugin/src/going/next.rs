use super::Going;

const fn gone(name: &'static str, instead: &'static str) -> Going {
    Going {
        name,
        since: "1.1",
        instead,
    }
}

pub const CALLS: &[Going] = &[
    gone("agents.getMeters", "activity.get"),
    gone(
        "agents.setMeterMark",
        "store.set with the day, and activity.get from it",
    ),
    gone("block.hold", "drafts.hold, with whenClosed as ask"),
    gone("linked.ask", "places.ask"),
    gone(
        "linked.get",
        "files.read, where passwords and keys come covered",
    ),
    gone("sheet.hold", "drafts.hold, drafts.save and drafts.drop"),
];
