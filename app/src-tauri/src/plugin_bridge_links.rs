use tisty_core::api::links::brainsty;
use tisty_core::api::links::links::{self, DocFacts, Facts, TaskFacts};
use tisty_core::api::tasks::standing::Standing;
use tisty_plugin::calls::links::cards::{
    Decision, Due, Guess, Guessed, GuessedBy, LeftOut, LinkCard, Near, Network, Node, NodeKind,
    NodeState, Section, Span, StepsCount, Tongue, UsedFile,
};

use super::cards::priority;
#[cfg(tisty_flag = "plugin_api_next")]
use tisty_plugin::calls::links::{Relation, RelationName, RelationWay};

const THOUSANDTHS: f64 = 1_000.0;

fn kind(said: &str) -> Option<NodeKind> {
    Some(match said {
        "doc" => NodeKind::Doc,
        "page" => NodeKind::Page,
        "task" => NodeKind::Task,
        "tag" => NodeKind::Tag,
        "file" => NodeKind::File,
        _ => return None,
    })
}

fn state(said: &str) -> Option<NodeState> {
    Some(match said {
        "open" => NodeState::Open,
        "said_done" => NodeState::SaidDone,
        "said_dropped" => NodeState::SaidDropped,
        "done" => NodeState::Done,
        "dropped" => NodeState::Dropped,
        "archived" => NodeState::Archived,
        _ => return None,
    })
}

fn due(standing: Standing) -> Option<Due> {
    Some(match standing {
        Standing::Undated => return None,
        Standing::Ahead => Due::Ahead,
        Standing::Today => Due::Today,
        Standing::Late => Due::Late,
        Standing::Underway => Due::Underway,
        Standing::DueSoon => Due::DueSoon,
        Standing::Overdue => Due::Overdue,
    })
}

fn guessed_by(method: &str) -> GuessedBy {
    match method {
        "typo" => GuessedBy::Typo,
        "dictionary" => GuessedBy::Dictionary,
        _ => GuessedBy::Words,
    }
}

fn near(one: links::Near) -> Option<Near> {
    Some(Near {
        kind: kind(&one.kind)?,
        id: one.id,
        title: one.title,
        state: one.state.as_deref().and_then(state),
    })
}

fn nears(all: Vec<links::Near>) -> Vec<Near> {
    all.into_iter().filter_map(near).collect()
}

fn span([from, to]: [usize; 2]) -> Span {
    Span { from, to }
}

pub fn network(read: brainsty::Network) -> Option<Network> {
    let nodes = read.nodes.into_iter().map(|one| {
        Some(Node {
            kind: kind(&one.kind)?,
            id: one.id,
            title: one.title,
            group: one.group,
            state: one.state.as_deref().and_then(state),
            day: one.when,
        })
    });
    let guess = |(from, to, score, shared): brainsty::Guess| Guess {
        from,
        to,
        score: f64::from(score) / THOUSANDTHS,
        shared: shared.split_whitespace().map(str::to_owned).collect(),
    };
    Some(Network {
        nodes: nodes.collect::<Option<_>>()?,
        edges: read
            .edges
            .into_iter()
            .map(|(from, to, tie)| [from, to, tie.into()])
            .collect(),
        near: read.near,
        left_out: read.left_out.map(|out| LeftOut {
            nodes: out.nodes,
            edges: out.edges,
        }),
        guessed: read.alike.into_iter().map(guess).collect(),
        groups: Vec::new(),
    })
}

pub fn card(read: links::Card) -> Option<LinkCard> {
    let around = read.around;
    let sections = read.sections.into_iter().map(|one| Section {
        title: one.title,
        level: one.level,
        lines: span(one.lines),
        bytes: span(one.bytes),
    });
    let decisions = read.decisions.into_iter().map(|one| Decision {
        line: one.line,
        said: one.said,
        replaced: one.replaced,
    });
    let guessed = read.guessed.into_iter().filter_map(|one| {
        Some(Guessed {
            kind: kind(&one.kind)?,
            id: one.id,
            title: one.title,
            state: one.state.as_deref().and_then(state),
            score: one.score,
            shared: one.shared,
            method: guessed_by(&one.method),
        })
    });
    #[cfg(tisty_flag = "plugin_api_next")]
    let relations = related(&around);
    let bare = LinkCard::bare(read.id, kind(&read.kind)?, read.title, state(&read.state)?);
    let whole = LinkCard {
        place: read.folder.or(read.list),
        standing: read.standing.and_then(due),
        part_of: around.part_of.and_then(near),
        parts: nears(around.parts),
        origin: around.origin.and_then(near),
        born: nears(around.born),
        ideas_from: around.ideas_from.and_then(near),
        ideas: nears(around.ideas),
        page_of: around.book.and_then(near),
        pages: nears(around.pages),
        languages: around
            .languages
            .into_iter()
            .map(|one| Tongue {
                language: one.lang,
                doc: one.doc,
            })
            .collect(),
        sections: sections.collect(),
        decisions: decisions.collect(),
        decisions_more: read.decisions_more.unwrap_or_default(),
        tags: around.tags,
        files: around
            .files
            .into_iter()
            .map(|one| UsedFile {
                id: one.file,
                shows: one.shows,
            })
            .collect(),
        cites: nears(around.cites),
        mentions: nears(around.mentions),
        cited_by: nears(around.cited_by),
        mentioned_by: nears(around.mentioned_by),
        guessed: guessed.collect(),
        #[cfg(tisty_flag = "plugin_api_next")]
        relations,
        ..bare
    };
    Some(match read.facts {
        Facts::Doc(facts) => of_a_doc(whole, facts),
        Facts::Task(facts) => of_a_task(whole, facts),
    })
}

/// The same as each list of the card says, with the name and the way of what ties them.
#[cfg(tisty_flag = "plugin_api_next")]
fn related(around: &links::Around) -> Vec<Relation> {
    use RelationName::{
        Cites, MadeFrom, Mentions, PageOf, PartOf, Tagged, TakenFrom, Translation, Uses,
    };
    use RelationWay::{Both, In, Out};
    let one = |one: &Option<links::Near>| Vec::from_iter(one.clone());
    let nodes = [
        (PartOf, Out, one(&around.part_of)),
        (PartOf, In, around.parts.clone()),
        (PageOf, Out, one(&around.book)),
        (PageOf, In, around.pages.clone()),
        (MadeFrom, Out, one(&around.origin)),
        (MadeFrom, In, around.born.clone()),
        (TakenFrom, Out, one(&around.ideas_from)),
        (TakenFrom, In, around.ideas.clone()),
        (Cites, Out, around.cites.clone()),
        (Cites, In, around.cited_by.clone()),
        (Mentions, Out, around.mentions.clone()),
        (Mentions, In, around.mentioned_by.clone()),
    ];
    let nodes = nodes.into_iter().flat_map(|(name, way, all)| {
        nears(all).into_iter().map(move |one| Relation {
            name,
            way,
            id: one.id,
            kind: one.kind,
            title: Some(one.title),
            state: one.state,
        })
    });
    let bare = |name, way, id: String, kind, title| Relation {
        name,
        way,
        id,
        kind,
        title,
        state: None,
    };
    let tongues = around.languages.iter();
    let tongues = tongues.map(|one| bare(Translation, Both, one.doc.clone(), NodeKind::Doc, None));
    let files = around.files.iter().map(|one| {
        let name = one.file.rsplit('/').next().unwrap_or_default().to_owned();
        bare(Uses, Out, one.file.clone(), NodeKind::File, Some(name))
    });
    let tags = around.tags.iter().map(|tag| {
        let id = format!("#{tag}");
        bare(Tagged, Out, id, NodeKind::Tag, Some(tag.clone()))
    });
    nodes.chain(tongues).chain(files).chain(tags).collect()
}

fn of_a_doc(card: LinkCard, facts: DocFacts) -> LinkCard {
    LinkCard {
        language: facts.lang,
        bytes: facts.bytes,
        lines: facts.lines,
        words: facts.words,
        created_at: facts.made.map(|at| at.to_string()),
        changed_at: facts.wrote.map(|at| at.to_string()),
        ..card
    }
}

fn of_a_task(card: LinkCard, facts: TaskFacts) -> LinkCard {
    let said_done = facts.steps_said.unwrap_or_default();
    LinkCard {
        priority: facts.priority.and_then(priority),
        day: facts.date.map(|day| day.to_string()),
        deadline: facts.deadline.map(|day| day.to_string()),
        steps: facts.steps.map(|[done, total]| StepsCount {
            done,
            total,
            said_done,
        }),
        source: facts.source,
        links: facts.links,
        ..card
    }
}

#[cfg(test)]
#[path = "plugin_bridge_links_test.rs"]
mod tests;
