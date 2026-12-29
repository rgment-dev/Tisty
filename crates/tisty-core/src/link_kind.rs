use crate::record_link::{decoded, is_full_commit, is_web, repo_named, without_port};

const PR: &str = "pr";
const ISSUE: &str = "issue";
const DISCUSSION: &str = "discussion";
const TICKET: &str = "ticket";
const COMMIT: &str = "commit";
const BRANCH: &str = "branch";
const RUN: &str = "run";
const RELEASE: &str = "release";
const DESIGN: &str = "design";
const PAGE: &str = "page";
const WEB: &str = "web";
const DOC: &str = "doc";
const TASK: &str = "task";
const FILE: &str = "file";
const OTHER: &str = "other";

const SHORT_HASH: usize = 7;
const TITLE_AT_MOST: usize = 80;

/// What a target says by itself, without asking the network.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Recognised {
    pub kind: &'static str,
    /// The host in lowercase, with no user and no port.
    pub site: Option<String>,
    /// `host/owner/name` in lowercase, as a record names it.
    pub repo: Option<String>,
    pub number: Option<u64>,
    /// `ABC-123`, the id a site gives a ticket, or the id of a document or a task of Tisty.
    pub key: Option<String>,
    pub branch: Option<String>,
    /// In lowercase, and short when the address gives a short one.
    pub commit: Option<String>,
    pub tag: Option<String>,
    /// Only what the target says, never words of ours: none when it says nothing a person would read.
    pub title: Option<String>,
}

impl Recognised {
    fn of(kind: &'static str) -> Recognised {
        Recognised {
            kind,
            site: None,
            repo: None,
            number: None,
            key: None,
            branch: None,
            commit: None,
            tag: None,
            title: None,
        }
    }

    fn keyed(kind: &'static str, key: String) -> Recognised {
        Recognised {
            title: Some(key.clone()),
            key: Some(key),
            ..Recognised::of(kind)
        }
    }

    fn titled(kind: &'static str, title: Option<String>) -> Recognised {
        Recognised {
            title,
            ..Recognised::of(kind)
        }
    }
}

/// What `target` is: a web address, a target of Tisty's own or, with its `repo`, a full commit or a branch's name.
pub fn recognise(target: &str, repo: Option<&str>) -> Recognised {
    let mut seen = seen_in(target.trim(), repo);
    seen.title = seen.title.and_then(|one| shown(&one));
    seen
}

fn seen_in(target: &str, repo: Option<&str>) -> Recognised {
    if target
        .chars()
        .any(|one| one.is_whitespace() || one.is_control())
    {
        return Recognised::of(OTHER);
    }
    if is_web(target) {
        let page = Page::read(target);
        let seen = on_the_web(&page);
        return if parts_from_its_record(target, &seen) {
            told(&page, Recognised::of(WEB))
        } else {
            seen
        };
    }
    in_tisty(target)
        .or_else(|| match repo {
            Some(repo) => of_a_repo(target, &repo_named(repo)?),
            None => bare_id(target),
        })
        .unwrap_or_else(|| Recognised::of(OTHER))
}

/// The kind a web address surely has when it is not the one said: none in doubt, nor for a thread kept as its pull
/// request.
pub fn mistaken(said: &str, target: &str) -> Option<&'static str> {
    let loose = |one: &str| matches!(one, WEB | OTHER);
    let target = target.trim();
    let seen = recognise(target, None).kind;
    let of_its_pull = said == PR && crate::record_link::pull_number(target).is_some();
    (is_web(target) && seen != said && !loose(seen) && !loose(said) && !of_its_pull).then_some(seen)
}

fn in_tisty(target: &str) -> Option<Recognised> {
    if let Some(id) =
        crate::address::doc_asked(target).or_else(|| crate::address::doc_linked(target))
    {
        return Some(untitled(DOC, id));
    }
    let task = match tisty_markdown::refs::addressed(target) {
        Some((true, id)) => Some(id),
        _ => target.strip_prefix(tisty_markdown::refs::TASK),
    };
    if let Some(id) = task.filter(|id| ulid::Ulid::from_string(id).is_ok()) {
        return Some(untitled(TASK, id));
    }
    (target.starts_with("attachments/") && crate::attach::names_an_attachment(target))
        .then(|| Recognised::of(FILE))
}

fn bare_id(target: &str) -> Option<Recognised> {
    const DIGITS: usize = 4;
    if ulid::Ulid::from_string(target).is_ok() {
        return Some(untitled(TASK, target));
    }
    let numbered = target
        .rsplit_once('-')
        .is_some_and(|(_, number)| number.len() >= DIGITS);
    (numbered && crate::docs::well_formed(target)).then(|| untitled(DOC, target))
}

fn untitled(kind: &'static str, id: &str) -> Recognised {
    Recognised {
        key: Some(id.to_string()),
        ..Recognised::of(kind)
    }
}

fn of_a_repo(target: &str, repo: &str) -> Option<Recognised> {
    let name = repo.rsplit('/').next().unwrap_or(repo);
    let seen = if is_full_commit(target) {
        commit(name, target)
    } else if could_be_another(target) {
        None
    } else {
        branch(target.to_string())
    }?;
    Some(Recognised {
        site: repo.split('/').next().map(str::to_string),
        repo: Some(repo.to_string()),
        ..seen
    })
}

// `1a2b3c4` is rather a short hash than a branch, and `12` or `#12` the number of something.
fn could_be_another(name: &str) -> bool {
    let digits = name.bytes().any(|one| one.is_ascii_digit());
    let short = name.len() >= SHORT_HASH && name.bytes().all(|one| one.is_ascii_hexdigit());
    name.starts_with('#') || number(name).is_some() || (digits && short)
}

struct Page<'a> {
    host: String,
    parts: Vec<&'a str>,
    query: &'a str,
    fragment: &'a str,
}

impl<'a> Page<'a> {
    fn read(url: &'a str) -> Page<'a> {
        let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
        let (rest, fragment) = rest.split_once('#').unwrap_or((rest, ""));
        let (rest, query) = rest.split_once('?').unwrap_or((rest, ""));
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = authority
            .rsplit_once('@')
            .map_or(authority, |(_, host)| host);
        Page {
            host: without_port(host).to_ascii_lowercase(),
            parts: path.split('/').filter(|one| !one.is_empty()).collect(),
            query,
            fragment,
        }
    }

    fn under(&self, site: &str) -> bool {
        self.host
            .strip_suffix(site)
            .is_some_and(|ahead| ahead.is_empty() || ahead.ends_with('.'))
    }

    fn first_label(&self) -> &str {
        self.host.split('.').next().unwrap_or_default()
    }

    fn asked(&self, name: &str) -> Option<&'a str> {
        param(self.query, name)
    }

    fn repo(&self, owned: &[&str]) -> Option<String> {
        let plain = owned.len() >= 2
            && owned
                .iter()
                .all(|one| !one.contains("..") && !one.contains('\\'));
        plain.then(|| format!("{}/{}", self.host, owned.join("/")).to_ascii_lowercase())
    }
}

fn param<'a>(said: &'a str, name: &str) -> Option<&'a str> {
    said.split('&')
        .filter_map(|one| one.split_once('='))
        .find(|(one, _)| *one == name)
        .map(|(_, value)| value)
}

// The key of a record comes from its own reading of the address: where the two differ, neither is sure.
fn parts_from_its_record(target: &str, seen: &Recognised) -> bool {
    let Some(kept) = crate::record_link::read(target) else {
        return false;
    };
    matches!(seen.kind, PR | ISSUE)
        && kept.repo.is_some()
        && kept.number.is_some()
        && (&kept.repo, kept.number) != (&seen.repo, seen.number)
}

fn on_the_web(page: &Page) -> Recognised {
    let seen = at_a_known_site(page).unwrap_or_else(|| on_an_own_server(page));
    told(page, seen.unwrap_or_else(|| Recognised::of(WEB)))
}

fn told(page: &Page, mut seen: Recognised) -> Recognised {
    let bare = page.host.strip_prefix("www.").unwrap_or(&page.host);
    seen.title.get_or_insert_with(|| bare.to_string());
    seen.site = Some(page.host.clone());
    seen
}

// A site known here answers for all of its addresses: one it does not read is `web`, never guessed by its path.
fn at_a_known_site(page: &Page) -> Option<Option<Recognised>> {
    let parts = page.parts.as_slice();
    Some(match page.host.as_str() {
        "github.com" | "www.github.com" => github(page),
        "gitlab.com" => gitlab(page),
        "bitbucket.org" => bitbucket(page),
        "codeberg.org" | "gitea.com" => gitea(page),
        "dev.azure.com" => azure(page),
        "linear.app" => linear(parts),
        "trello.com" => trello(parts),
        "app.asana.com" => asana(parts),
        "app.clickup.com" => clickup(parts),
        "discord.com" => discord(parts),
        "news.ycombinator.com" => hacker_news(page),
        "figma.com" | "www.figma.com" => figma(parts),
        "docs.google.com" | "drive.google.com" => google(parts),
        _ if page.under("ghe.com") => github(page),
        _ if page.under("visualstudio.com") => azure(page),
        _ if page.under("atlassian.net") => atlassian(parts),
        _ if page.under("slack.com") => slack(parts),
        _ if page.under("reddit.com") => reddit(parts),
        _ if page.under("notion.so") || page.under("notion.site") || page.under("notion.com") => {
            notion(parts)
        }
        _ if page.under("github.com") || page.under("sentry.io") => None,
        _ => return None,
    })
}

fn on_an_own_server(page: &Page) -> Option<Recognised> {
    match page.first_label() {
        "sentry" => None,
        "github" => github(page),
        "gitlab" => gitlab(page),
        _ => azure(page)
            .or_else(|| dashed(page))
            .or_else(|| bitbucket_server(page))
            .or_else(|| jira(&page.parts))
            .or_else(|| confluence(page))
            .or_else(|| requested(page))
            .or_else(|| gitea(page))
            .or_else(|| github_but_trees(page)),
    }
}

// `/organizations/acme/issues/45` of a Sentry and `/projects/…` of a tracker look like an owner and its repository.
const NO_OWNER: [&str; 8] = [
    "api",
    "groups",
    "organizations",
    "orgs",
    "projects",
    "settings",
    "user",
    "users",
];

fn owned<'p, 'a>(page: &'p Page<'a>) -> Option<(&'p [&'a str], &'p [&'a str])> {
    let (owned, rest) = page.parts.split_at_checked(2)?;
    (!NO_OWNER.contains(&owned[0])).then_some((owned, rest))
}

fn github(page: &Page) -> Option<Recognised> {
    if let ["orgs", org, "discussions", thread, ..] = page.parts.as_slice() {
        return numbered(DISCUSSION, &[org], thread);
    }
    let (owned, rest) = owned(page)?;
    match rest {
        ["tree", tree @ ..] => in_repo(page, owned, tree_branch(owned, tree)),
        ["runs", run, ..] => in_repo(page, owned, numbered(RUN, owned, run)),
        _ => github_but_trees(page),
    }
}

fn github_but_trees(page: &Page) -> Option<Recognised> {
    let (owned, rest) = owned(page)?;
    let seen = match rest {
        ["pull", pull, ..] => {
            let thread = page
                .fragment
                .strip_prefix("discussion_r")
                .is_some_and(|one| number(one).is_some());
            let kind = if thread { DISCUSSION } else { PR };
            numbered(kind, owned, pull)
        }
        ["issues", issue, ..] => numbered(ISSUE, owned, issue),
        ["discussions", thread, ..] => numbered(DISCUSSION, owned, thread),
        _ => built(owned, rest),
    };
    in_repo(page, owned, seen)
}

fn gitea(page: &Page) -> Option<Recognised> {
    let (owned, rest) = owned(page)?;
    let seen = match rest {
        ["pulls", pull, ..] => numbered(PR, owned, pull),
        ["issues", issue, ..] => numbered(ISSUE, owned, issue),
        ["src", "branch", tree @ ..] => tree_branch(owned, tree),
        _ => built(owned, rest),
    };
    in_repo(page, owned, seen)
}

fn built(owned: &[&str], rest: &[&str]) -> Option<Recognised> {
    match rest {
        ["commit", sha, ..] => commit(name_of(owned), sha),
        ["actions", "runs", run, ..] => numbered(RUN, owned, run),
        ["releases", "tag", tag @ ..] => release(owned, tag),
        _ => None,
    }
}

fn gitlab(page: &Page) -> Option<Recognised> {
    dashed(page).or_else(|| requested(page)).or_else(|| {
        let at = page.parts.iter().position(|one| *one == "issues")?;
        let (owned, rest) = page.parts.split_at_checked(at)?;
        if owned.len() < 2 || NO_OWNER.contains(&owned[0]) {
            return None;
        }
        in_repo(page, owned, numbered(ISSUE, owned, rest.get(1)?))
    })
}

fn dashed(page: &Page) -> Option<Recognised> {
    let at = page.parts.iter().position(|one| *one == "-")?;
    let (owned, rest) = (&page.parts[..at], &page.parts[at + 1..]);
    if owned.len() < 2 || NO_OWNER.contains(&owned[0]) {
        return None;
    }
    let seen = match rest {
        ["merge_requests", merge, ..] => numbered(PR, owned, merge),
        ["issues" | "work_items", issue, ..] => numbered(ISSUE, owned, issue),
        ["commit", sha, ..] => commit(name_of(owned), sha),
        ["tree", tree @ ..] => tree_branch(owned, tree),
        ["pipelines" | "jobs", run, ..] => numbered(RUN, owned, run),
        ["releases", tag] => release(owned, &[tag]),
        _ => None,
    };
    in_repo(page, owned, seen)
}

// `/pull/12` or `/merge_requests/12` below a folder of its server, or in a group within a group.
fn requested(page: &Page) -> Option<Recognised> {
    let at = page
        .parts
        .iter()
        .position(|one| matches!(*one, "pull" | "pulls" | "merge_requests" | "issues"))?;
    let (owned, rest) = page.parts.split_at_checked(at)?;
    if owned.len() < 2 || rest[0] == "issues" || NO_OWNER.contains(&owned[0]) {
        return None;
    }
    if rest[0] == "pull" && owned.len() == 2 {
        return github_but_trees(page);
    }
    in_repo(page, owned, numbered(PR, owned, rest.get(1)?))
}

fn bitbucket(page: &Page) -> Option<Recognised> {
    let (owned, rest) = owned(page)?;
    let seen = match rest {
        ["pull-requests", pull, ..] => numbered(PR, owned, pull),
        ["issues", issue, ..] => numbered(ISSUE, owned, issue),
        ["commits", sha, ..] => commit(name_of(owned), sha),
        ["branch", name @ ..] => branch(decoded(&name.join("/"))),
        _ => None,
    };
    in_repo(page, owned, seen)
}

fn bitbucket_server(page: &Page) -> Option<Recognised> {
    let at = page
        .parts
        .windows(3)
        .position(|one| matches!(one, ["projects" | "users", _, "repos"]))?;
    let (owned, rest) = page.parts.split_at_checked(at + 4)?;
    let seen = match rest {
        ["pull-requests", pull, ..] => numbered(PR, owned, pull),
        ["commits", sha, ..] => commit(name_of(owned), sha),
        _ => None,
    };
    in_repo(page, owned, seen)
}

fn azure(page: &Page) -> Option<Recognised> {
    let parts = page.parts.as_slice();
    if let Some(at) = parts.iter().position(|one| *one == "_git") {
        let (owned, rest) = parts.split_at_checked(at + 2)?;
        let seen = match rest {
            ["pullrequest", pull, ..] => numbered(PR, owned, pull),
            ["commit", sha, ..] => commit(name_of(owned), sha),
            [] if page.asked("path").is_none() => page
                .asked("version")
                .or_else(|| param(page.fragment, "version"))
                .and_then(|one| one.strip_prefix("GB"))
                .and_then(|name| branch(decoded(name))),
            _ => None,
        };
        return in_repo(page, owned, seen);
    }
    let after = |word: &str| {
        let at = parts.iter().position(|one| *one == word)?;
        Some(&parts[at + 1..])
    };
    if let Some(["edit", item, ..]) = after("_workitems") {
        let number = number(item)?;
        return Some(Recognised {
            number: Some(number),
            key: Some(number.to_string()),
            title: Some(format!("#{number}")),
            ..Recognised::of(TICKET)
        });
    }
    if let Some(["results", ..]) = after("_build") {
        let number = number(page.asked("buildId")?)?;
        return Some(Recognised {
            number: Some(number),
            title: Some(format!("#{number}")),
            ..Recognised::of(RUN)
        });
    }
    None
}

fn atlassian(parts: &[&str]) -> Option<Recognised> {
    match parts {
        ["browse", said, ..] => {
            ticket_key(&said.to_ascii_uppercase()).map(|key| Recognised::keyed(TICKET, key))
        }
        ["wiki", rest @ ..] => confluence_page(rest),
        _ => None,
    }
}

fn jira(parts: &[&str]) -> Option<Recognised> {
    match parts {
        ["browse", said] | [_, "browse", said] => {
            ticket_key(said).map(|key| Recognised::keyed(TICKET, key))
        }
        _ => None,
    }
}

fn confluence(page: &Page) -> Option<Recognised> {
    let parts = page.parts.as_slice();
    let viewed = matches!(parts, [.., "pages", "viewpage.action"])
        && page.asked("pageId").and_then(number).is_some();
    if viewed {
        return Some(Recognised::of(PAGE));
    }
    match parts {
        ["display", _, title] if page.first_label() == "confluence" => {
            Some(Recognised::titled(PAGE, words(title)))
        }
        _ => confluence_page(parts).or_else(|| confluence_page(parts.get(1..)?)),
    }
}

fn confluence_page(parts: &[&str]) -> Option<Recognised> {
    let ["spaces", _, "pages", id, rest @ ..] = parts else {
        return None;
    };
    number(id)?;
    let title = rest.first().and_then(|one| words(one));
    Some(Recognised::titled(PAGE, title))
}

fn linear(parts: &[&str]) -> Option<Recognised> {
    let said = match parts {
        ["issue", said, ..] | [_, "issue", said, ..] => said,
        _ => return None,
    };
    let (team, issue) = said.split_once('-')?;
    let fits = !team.is_empty() && team.bytes().all(|one| one.is_ascii_alphanumeric());
    (fits && number(issue).is_some()).then(|| Recognised::keyed(TICKET, said.to_ascii_uppercase()))
}

fn trello(parts: &[&str]) -> Option<Recognised> {
    let ["c", id, rest @ ..] = parts else {
        return None;
    };
    let id = plain_id(id)?;
    let slug = rest.first().map(|one| match one.split_once('-') {
        Some((card, title)) if number(card).is_some() => title,
        None if number(one).is_some() => "",
        _ => one,
    });
    let mut seen = Recognised::keyed(TICKET, id);
    if let Some(title) = slug.and_then(words) {
        seen.title = Some(title);
    }
    Some(seen)
}

fn asana(parts: &[&str]) -> Option<Recognised> {
    let task = match parts {
        ["0", list, task, ..] if number(list).is_some() => task,
        ["1", _, "task", task, ..] | ["1", _, "project", _, "task", task, ..] => task,
        _ => return None,
    };
    number(task)?;
    Some(Recognised::keyed(TICKET, task.to_string()))
}

fn clickup(parts: &[&str]) -> Option<Recognised> {
    let ["t", id] = parts else {
        return None;
    };
    Some(Recognised::keyed(TICKET, plain_id(id)?))
}

fn slack(parts: &[&str]) -> Option<Recognised> {
    let ["archives", _, message, ..] = parts else {
        return None;
    };
    number(message.strip_prefix('p')?)?;
    Some(Recognised::of(DISCUSSION))
}

fn discord(parts: &[&str]) -> Option<Recognised> {
    let ["channels", _, channel, message, ..] = parts else {
        return None;
    };
    number(channel)?;
    number(message)?;
    Some(Recognised::of(DISCUSSION))
}

fn reddit(parts: &[&str]) -> Option<Recognised> {
    let at = parts.iter().position(|one| *one == "comments")?;
    plain_id(parts.get(at + 1)?)?;
    let title = parts.get(at + 2).and_then(|one| words(one));
    (at == 0 || at == 2).then(|| Recognised::titled(DISCUSSION, title))
}

fn hacker_news(page: &Page) -> Option<Recognised> {
    let ["item"] = page.parts.as_slice() else {
        return None;
    };
    Some(Recognised {
        number: Some(number(page.asked("id")?)?),
        ..Recognised::of(DISCUSSION)
    })
}

fn figma(parts: &[&str]) -> Option<Recognised> {
    let [
        "design" | "file" | "board" | "proto" | "slides" | "deck",
        key,
        rest @ ..,
    ] = parts
    else {
        return None;
    };
    plain_id(key)?;
    let name = match rest {
        ["branch", _, name @ ..] => name.first(),
        _ => rest.first(),
    };
    let title = name.and_then(|one| words(one));
    Some(Recognised::titled(DESIGN, title))
}

fn notion(parts: &[&str]) -> Option<Recognised> {
    const ID: usize = 32;
    let last = parts.last()?;
    let at = last.len().checked_sub(ID)?;
    let (title, id) = last.split_at_checked(at)?;
    let fits =
        id.bytes().all(|one| one.is_ascii_hexdigit()) && (title.is_empty() || title.ends_with('-'));
    fits.then(|| Recognised::titled(PAGE, words(title)))
}

fn google(parts: &[&str]) -> Option<Recognised> {
    let [
        "document" | "spreadsheets" | "presentation" | "forms" | "file",
        "d",
        _,
        ..,
    ] = parts
    else {
        return None;
    };
    Some(Recognised::of(PAGE))
}

fn in_repo(page: &Page, owned: &[&str], seen: Option<Recognised>) -> Option<Recognised> {
    let mut seen = seen?;
    seen.repo = page.repo(owned);
    Some(seen)
}

fn name_of<'a>(owned: &[&'a str]) -> &'a str {
    owned.last().copied().unwrap_or_default()
}

fn numbered(kind: &'static str, owned: &[&str], said: &str) -> Option<Recognised> {
    let number = number(said)?;
    Some(Recognised {
        number: Some(number),
        title: Some(format!("{}#{number}", decoded(name_of(owned)))),
        ..Recognised::of(kind)
    })
}

fn commit(repo: &str, sha: &str) -> Option<Recognised> {
    let fits =
        (SHORT_HASH..=64).contains(&sha.len()) && sha.bytes().all(|one| one.is_ascii_hexdigit());
    let sha = fits.then(|| sha.to_ascii_lowercase())?;
    Some(Recognised {
        title: Some(format!("{}@{}", decoded(repo), &sha[..SHORT_HASH])),
        commit: Some(sha),
        ..Recognised::of(COMMIT)
    })
}

fn branch(name: String) -> Option<Recognised> {
    let whole = !name.is_empty()
        && name != "HEAD"
        && !name.starts_with(['-', '/'])
        && !name.ends_with(['/', '.'])
        && !name.contains("..")
        && !name.contains("//")
        && !name.contains("@{")
        && !name
            .chars()
            .any(|one| one.is_whitespace() || one.is_control() || "~^:?*[\\\u{fffd}".contains(one));
    whole.then(|| Recognised {
        title: Some(name.clone()),
        branch: Some(name),
        ..Recognised::of(BRANCH)
    })
}

// Below `main` it is a folder, and nothing in the address says where a branch with a slash ends: only a name such as
// `fix/login` is sure enough.
fn tree_branch(owned: &[&str], tree: &[&str]) -> Option<Recognised> {
    const PREFIXES: [&str; 8] = [
        "bugfix", "chore", "feat", "feature", "fix", "hotfix", "perf", "refactor",
    ];
    match tree {
        [one] if is_full_commit(one) => commit(name_of(owned), one),
        [one] if !a_version(one) && !could_be_another(one) => branch(decoded(one)),
        [prefix, name] if PREFIXES.contains(prefix) => branch(decoded(&format!("{prefix}/{name}"))),
        _ => None,
    }
}

// A tag opens at the same address as a branch.
fn a_version(said: &str) -> bool {
    let said = decoded(said);
    let said = said.rsplit('@').next().unwrap_or_default();
    let bare = said.strip_prefix('v').unwrap_or(said);
    number(bare).is_some()
        || (bare.contains('.') && bare.starts_with(|one: char| one.is_ascii_digit()))
}

fn release(owned: &[&str], tag: &[&str]) -> Option<Recognised> {
    let tag = decoded(&tag.join("/"));
    let whole = !tag.is_empty()
        && !tag
            .chars()
            .any(|one| one.is_whitespace() || one.is_control());
    whole.then(|| Recognised {
        title: Some(format!("{} {tag}", decoded(name_of(owned)))),
        tag: Some(tag),
        ..Recognised::of(RELEASE)
    })
}

fn number(said: &str) -> Option<u64> {
    said.bytes()
        .all(|one| one.is_ascii_digit())
        .then(|| said.parse().ok())?
}

fn ticket_key(said: &str) -> Option<String> {
    let (project, issue) = said.rsplit_once('-')?;
    let fits = project.len() >= 2
        && project.starts_with(|one: char| one.is_ascii_uppercase())
        && project
            .bytes()
            .all(|one| one.is_ascii_uppercase() || one.is_ascii_digit() || one == b'_');
    (fits && !issue.starts_with('0') && number(issue).is_some()).then(|| said.to_string())
}

fn plain_id(said: &str) -> Option<String> {
    let fits = !said.is_empty() && said.bytes().all(|one| one.is_ascii_alphanumeric());
    fits.then(|| said.to_string())
}

fn words(slug: &str) -> Option<String> {
    shown(&decoded(slug).replace(['-', '+', '_'], " "))
}

// One line, short enough for a list.
fn shown(said: &str) -> Option<String> {
    let said = said.replace(char::is_control, " ");
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    (!said.is_empty()).then(|| said.chars().take(TITLE_AT_MOST).collect())
}

#[cfg(test)]
#[path = "link_kind_test.rs"]
mod tests;
