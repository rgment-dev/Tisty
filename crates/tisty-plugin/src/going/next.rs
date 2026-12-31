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
];
