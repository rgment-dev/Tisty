use tisty_core::api::links::brainstorm;
use tisty_markdown::front;

// The lines that say what a document is, and so who reaches it, change only by the person's own hand: the diary's,
pub fn class_kept(was: &str, will: &str, holds_ideas: bool) -> bool {
    let marks = |body: &str| {
        let ideas = !holds_ideas && brainstorm::ideas(body) > 0;
        (
            front::diary(body),
            front::brainstorm(body),
            ideas,
            kinds(body),
        )
    };
    marks(was) == marks(will)
}

pub fn kinds(body: &str) -> Vec<String> {
    let mut kinds: Vec<String> = front::fields(body)
        .into_iter()
        .filter(|one| one.key.eq_ignore_ascii_case(tisty_plugin::documents::FIELD))
        .flat_map(|one| one.values)
        .map(|kind| kind.to_ascii_lowercase())
        .collect();
    kinds.sort();
    kinds
}

pub fn own_kinds(body: &str, plugin: &str) -> bool {
    let plain = !front::diary(body) && !front::brainstorm(body) && brainstorm::ideas(body) == 0;
    let own = |kind: &String| kind.split_once('/').is_some_and(|(id, _)| id == plugin);
    plain && kinds(body).iter().all(own)
}

/// The person says yes to these, whoever writes them.
pub(crate) fn told_to_agents(name: &str) -> bool {
    [front::AGENT, "name", "description"]
        .iter()
        .any(|one| name.eq_ignore_ascii_case(one))
}
