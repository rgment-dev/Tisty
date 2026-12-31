use super::Going;

const fn gone(name: &'static str, instead: &'static str) -> Going {
    Going {
        name,
        since: "1.1",
        instead,
    }
}

pub const CALLS: &[Going] = &[
    gone(
        "block.hold",
        "drafts.hold, with whenClosed as ask, and drafts.drop",
    ),
    gone("sheet.hold", "drafts.hold and drafts.drop"),
    gone(
        "agents.createSkill",
        "docs.create, with the header of the skill in its text",
    ),
    gone("linked.ask", "places.ask"),
    gone(
        "linked.get",
        "files.read, and secrets.pass for the passwords and keys it covers",
    ),
    gone(
        "linked.propose",
        "mirror.set to write, and mirror.drop with remove to take away",
    ),
];
