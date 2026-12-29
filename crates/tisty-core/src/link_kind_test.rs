use proptest::prelude::*;

use super::*;
use crate::model::TaskId;
use crate::record_link::{branch_record_id, read, record_id};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

trait With {
    fn repo(self, repo: &str) -> Self;
    fn number(self, number: u64) -> Self;
    fn key(self, key: &str) -> Self;
    fn branch(self, branch: &str) -> Self;
    fn commit(self, commit: &str) -> Self;
    fn tag(self, tag: &str) -> Self;
}

impl With for Recognised {
    fn repo(mut self, repo: &str) -> Self {
        self.repo = Some(repo.into());
        self
    }
    fn number(mut self, number: u64) -> Self {
        self.number = Some(number);
        self
    }
    fn key(mut self, key: &str) -> Self {
        self.key = Some(key.into());
        self
    }
    fn branch(mut self, branch: &str) -> Self {
        self.branch = Some(branch.into());
        self
    }
    fn commit(mut self, commit: &str) -> Self {
        self.commit = Some(commit.into());
        self
    }
    fn tag(mut self, tag: &str) -> Self {
        self.tag = Some(tag.into());
        self
    }
}

fn on(kind: &'static str, site: &str, title: &str) -> Recognised {
    Recognised {
        site: Some(site.into()),
        title: Some(title.into()),
        ..Recognised::of(kind)
    }
}

fn check<S: AsRef<str>>(cases: Vec<(S, Recognised)>) {
    let wrong: Vec<String> = cases
        .into_iter()
        .filter_map(|(url, expected)| {
            let url = url.as_ref();
            let got = recognise(url, None);
            (got != expected).then(|| format!("{url}\n  got      {got:?}\n  expected {expected:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// One case a line: kind | title | the fields it says | address.
fn check_table(table: &str) {
    let rows = table.lines().map(str::trim).filter(|row| !row.is_empty());
    check(
        rows.map(|row| {
            let [kind, title, fields, url] = row.split('|').map(str::trim).collect::<Vec<_>>()[..]
            else {
                panic!("{row}");
            };
            let kind = [
                "pr",
                "issue",
                "discussion",
                "ticket",
                "commit",
                "branch",
                "run",
                "release",
                "design",
                "page",
                "web",
            ]
            .into_iter()
            .find(|one| *one == kind)
            .unwrap();
            let site = url.split('/').nth(2).unwrap();
            let expected = fields
                .split_whitespace()
                .fold(on(kind, site, title), |seen, field| {
                    match field.split_once('=').unwrap() {
                        ("repo", one) => seen.repo(one),
                        ("number", one) => seen.number(one.parse().unwrap()),
                        ("key", one) => seen.key(one),
                        ("branch", one) => seen.branch(one),
                        ("commit", one) => seen.commit(one),
                        ("tag", one) => seen.tag(one),
                        _ => panic!("{field}"),
                    }
                });
            (url, expected)
        })
        .collect(),
    );
}

#[test]
fn github_and_its_enterprise_cloud_addresses_say_what_they_are() {
    check_table(
        "
        pr | Repo#12 | repo=github.com/owner/repo number=12 | https://github.com/Owner/Repo/pull/12
        pr | repo#12 | repo=github.com/owner/repo number=12 | https://github.com/owner/repo/pull/12/files
        discussion | repo#12 | repo=github.com/owner/repo number=12 | https://github.com/owner/repo/pull/12#discussion_r99
        issue | repo#7 | repo=github.com/owner/repo number=7 | https://github.com/owner/repo/issues/7
        discussion | repo#4 | repo=github.com/owner/repo number=4 | https://github.com/owner/repo/discussions/4
        discussion | acme#8 | number=8 | https://github.com/orgs/acme/discussions/8
        commit | repo@0123456 | repo=github.com/owner/repo commit=0123456 | https://github.com/owner/repo/commit/0123456
        commit | Repo@0123456 | repo=github.com/owner/repo commit=0123456789abcdef0123456789abcdef01234567 | https://github.com/Owner/Repo/commit/0123456789abcdef0123456789abcdef01234567
        branch | develop | repo=github.com/owner/repo branch=develop | https://github.com/owner/repo/tree/develop
        run | repo#555 | repo=github.com/owner/repo number=555 | https://github.com/owner/repo/actions/runs/555
        run | repo#556 | repo=github.com/owner/repo number=556 | https://github.com/owner/repo/runs/556
        release | repo pkg/v1.0.0 | repo=github.com/owner/repo tag=pkg/v1.0.0 | https://github.com/owner/repo/releases/tag/pkg%2Fv1.0.0
        pr | repo#3 | repo=acme.ghe.com/owner/repo number=3 | https://acme.ghe.com/owner/repo/pull/3
        ",
    );
}

#[test]
fn gitlab_addresses_with_subgroups_say_what_they_are() {
    check_table(
        "
        pr | repo#9 | repo=gitlab.com/group/sub/repo number=9 | https://gitlab.com/group/sub/repo/-/merge_requests/9
        issue | repo#4 | repo=gitlab.com/group/sub/repo number=4 | https://gitlab.com/group/sub/repo/-/issues/4
        issue | repo#5 | repo=gitlab.com/group/sub/repo number=5 | https://gitlab.com/group/sub/repo/-/work_items/5
        commit | repo@0123456 | repo=gitlab.com/group/sub/repo commit=0123456 | https://gitlab.com/group/sub/repo/-/commit/0123456
        branch | fix/login | repo=gitlab.com/group/sub/repo branch=fix/login | https://gitlab.com/group/sub/repo/-/tree/fix/login
        run | repo#100 | repo=gitlab.com/group/sub/repo number=100 | https://gitlab.com/group/sub/repo/-/pipelines/100
        run | repo#101 | repo=gitlab.com/group/sub/repo number=101 | https://gitlab.com/group/sub/repo/-/jobs/101
        release | repo v2.0 | repo=gitlab.com/group/sub/repo tag=v2.0 | https://gitlab.com/group/sub/repo/-/releases/v2.0
        ",
    );
}

#[test]
fn bitbucket_cloud_and_server_addresses_say_what_they_are() {
    check_table(
        "
        pr | repo#21 | repo=bitbucket.org/owner/repo number=21 | https://bitbucket.org/owner/repo/pull-requests/21
        issue | repo#2 | repo=bitbucket.org/owner/repo number=2 | https://bitbucket.org/owner/repo/issues/2/a-title
        commit | repo@0123456 | repo=bitbucket.org/owner/repo commit=0123456 | https://bitbucket.org/owner/repo/commits/0123456
        branch | release/3.x/next | repo=bitbucket.org/owner/repo branch=release/3.x/next | https://bitbucket.org/owner/repo/branch/release/3.x/next
        web | bitbucket.org |  | https://bitbucket.org/owner/repo/commits/tag/3.8
        pr | app#5 | repo=git.example.org/projects/prj/repos/app number=5 | https://git.example.org/projects/PRJ/repos/app/pull-requests/5/overview
        pr | app#6 | repo=git.example.org/bitbucket/projects/prj/repos/app number=6 | https://git.example.org/bitbucket/projects/PRJ/repos/app/pull-requests/6
        commit | app@0123456 | repo=git.example.org/users/someone/repos/app commit=0123456 | https://git.example.org/users/someone/repos/app/commits/0123456
        ",
    );
}

#[test]
fn gitea_addresses_say_what_they_are_at_known_and_own_servers() {
    let table = "
        pr | repo#3 | repo=HOST/owner/repo number=3 | https://HOST/owner/repo/pulls/3
        issue | repo#4 | repo=HOST/owner/repo number=4 | https://HOST/owner/repo/issues/4
        commit | repo@0123456 | repo=HOST/owner/repo commit=0123456 | https://HOST/owner/repo/commit/0123456
        branch | feat/x | repo=HOST/owner/repo branch=feat/x | https://HOST/owner/repo/src/branch/feat%2Fx
        release | repo v1.0 | repo=HOST/owner/repo tag=v1.0 | https://HOST/owner/repo/releases/tag/v1.0
        run | repo#12 | repo=HOST/owner/repo number=12 | https://HOST/owner/repo/actions/runs/12
    ";
    for host in ["codeberg.org", "gitea.com", "gitea.example.org"] {
        check_table(&table.replace("HOST", host));
    }
}

#[test]
fn azure_devops_addresses_say_what_they_are() {
    check_table(
        "
        pr | repo#5 | repo=dev.azure.com/org/proj/_git/repo number=5 | https://dev.azure.com/org/proj/_git/repo/pullrequest/5
        commit | repo@0123456 | repo=dev.azure.com/org/proj/_git/repo commit=0123456 | https://dev.azure.com/org/proj/_git/repo/commit/0123456
        branch | feat/x | repo=dev.azure.com/org/proj/_git/repo branch=feat/x | https://dev.azure.com/org/proj/_git/repo?version=GBfeat%2Fx
        branch | main | repo=dev.azure.com/org/proj/_git/repo branch=main | https://dev.azure.com/org/proj/_git/repo#version=GBmain
        web | dev.azure.com |  | https://dev.azure.com/org/proj/_git/repo?path=/src&version=GBmain
        pr | repo#6 | repo=dev.azure.com/org/_git/repo number=6 | https://dev.azure.com/org/_git/repo/pullrequest/6
        pr | repo#7 | repo=acme.visualstudio.com/defaultcollection/proj/_git/repo number=7 | https://acme.visualstudio.com/DefaultCollection/proj/_git/repo/pullrequest/7
        ticket | #77 | number=77 key=77 | https://dev.azure.com/org/proj/_workitems/edit/77
        run | #9 | number=9 | https://dev.azure.com/org/proj/_build/results?buildId=9&view=results
        ",
    );
}

#[test]
fn trackers_say_the_key_of_their_tickets() {
    check_table(
        "
        ticket | ABC-12 | key=ABC-12 | https://acme.atlassian.net/browse/ABC-12
        ticket | ABC-13 | key=ABC-13 | https://jira.example.org/browse/ABC-13
        ticket | ABC-14 | key=ABC-14 | https://example.org/jira/browse/ABC-14
        ticket | ENG-15 | key=ENG-15 | https://linear.app/acme/issue/ENG-15/fix-the-thing
        ticket | ENG-16 | key=ENG-16 | https://linear.app/issue/ENG-16
        ticket | fix the thing | key=AbC123 | https://trello.com/c/AbC123/45-fix-the-thing
        ticket | H0TZyzbK | key=H0TZyzbK | https://trello.com/c/H0TZyzbK/4
        ticket | 222 | key=222 | https://app.asana.com/0/111/222
        ticket | 333 | key=333 | https://app.asana.com/1/11/project/22/task/333
        ticket | 86abc | key=86abc | https://app.clickup.com/t/86abc
        ",
    );
}

#[test]
fn chats_forums_designs_and_pages_say_what_they_are() {
    check_table(
        "
        discussion | acme.slack.com |  | https://acme.slack.com/archives/C01/p1700000000000100
        discussion | discord.com |  | https://discord.com/channels/1/2/3
        discussion | a fine thread |  | https://www.reddit.com/r/rust/comments/abc12/a_fine_thread/
        discussion | news.ycombinator.com | number=4242 | https://news.ycombinator.com/item?id=4242
        design | Home screen |  | https://www.figma.com/design/Ab12/Home-screen?node-id=1
        design | Login |  | https://figma.com/design/KEY/branch/KEY2/Login
        page | Road map |  | https://www.notion.so/acme/Road-map-0123456789abcdef0123456789abcdef
        page | Release notes |  | https://acme.atlassian.net/wiki/spaces/DEV/pages/123/Release+notes
        page | docs.google.com |  | https://docs.google.com/document/d/1AbC/edit
        page | drive.google.com |  | https://drive.google.com/file/d/1AbC/view
        ",
    );
}

#[test]
fn an_address_that_only_looks_like_something_is_just_web() {
    let urls = [
        "https://org.sentry.io/issues/45",
        "https://sentry.io/organizations/x/issues/45",
        "https://errors.example.org/organizations/x/issues/45",
        "https://sentry.example.org/organizations/x/issues/45",
        "https://figma.com/pricing",
        "https://figma.com/blog/x",
        "https://app.asana.com/0/111",
        "https://app.asana.com/1/11/project/22",
        "https://trello.com/b/AbC123/board",
        "https://acme.slack.com/archives/C01",
        "https://github.com/settings",
        "https://github.com/settings/tokens",
        "https://docs.github.com/en/pull/12",
        "https://gitlab.com/groups/g/-/epics/1",
        "https://github.com/o/r/compare/main...dev",
        "https://github.com/o/r/blob/main/a.rs",
        "https://github.com/o/r/pull/new",
        "https://github.com/o/r/pull/new/feat/x",
        "https://github.com/o/r/pull/12.diff",
        "https://github.com/o/r/tree/HEAD",
        "https://jira.example.org/browse/abc-1",
        "https://github.com/o/r/pull/99999999999999999999",
        "https://github.com/o/r/issues/99999999999999999999",
        "https://news.ycombinator.com/item?id=99999999999999999999",
        "https://dev.azure.com/o/p/_workitems/edit/99999999999999999999",
    ];
    check(
        urls.into_iter()
            .map(|url| {
                let host = url.split('/').nth(2).unwrap();
                (url, on("web", host, host))
            })
            .collect(),
    );
}

#[test]
fn a_tree_is_a_branch_only_when_the_name_is_sure() {
    let repo = "github.com/o/r";
    let branch = |name: &str| on("branch", "github.com", name).repo(repo).branch(name);
    let web = || on("web", "github.com", "github.com");
    let mut cases = vec![
        ("main".to_string(), branch("main")),
        ("feat%2Fx".to_string(), branch("feat/x")),
        ("release%2F1.2".to_string(), branch("release/1.2")),
        ("HEAD".to_string(), web()),
        ("v1.2".to_string(), web()),
        ("v1.2.3".to_string(), web()),
        ("3.10".to_string(), web()),
        ("v4".to_string(), web()),
        ("app%401.2.0".to_string(), web()),
        ("1a2b3c4".to_string(), web()),
        ("12".to_string(), web()),
        ("main/src".to_string(), web()),
        ("release/1.2".to_string(), web()),
        ("fix/a/b".to_string(), web()),
        (
            SHA.to_string(),
            on("commit", "github.com", "r@0123456")
                .repo(repo)
                .commit(SHA),
        ),
    ];
    for prefix in [
        "feat", "fix", "feature", "bugfix", "hotfix", "chore", "perf", "refactor",
    ] {
        let name = format!("{prefix}/login");
        cases.push((name.clone(), branch(&name)));
    }
    check(
        cases
            .into_iter()
            .map(|(rest, expected)| (format!("https://github.com/o/r/tree/{rest}"), expected))
            .collect(),
    );
}

#[test]
fn a_full_commit_or_a_branch_with_its_repo_says_where_it_is() {
    for repo in ["github.com/Owner/Repo", "https://github.com/Owner/Repo.git"] {
        assert_eq!(
            recognise(SHA, Some(repo)),
            on("commit", "github.com", "repo@0123456")
                .repo("github.com/owner/repo")
                .commit(SHA),
            "{repo}"
        );
        for name in ["feat/x", "fix/login", "deadbeef", "release-2026"] {
            assert_eq!(
                recognise(name, Some(repo)),
                on("branch", "github.com", name)
                    .repo("github.com/owner/repo")
                    .branch(name),
                "{name} {repo}"
            );
        }
    }
}

#[test]
fn what_could_be_a_short_hash_or_a_number_is_not_taken_for_a_branch() {
    for target in ["1a2b3c4", "12", "#12"] {
        assert_eq!(
            recognise(target, Some("github.com/o/r")),
            Recognised::of("other"),
            "{target}"
        );
    }
}

#[test]
fn a_bare_target_without_a_valid_repo_is_other() {
    for target in [SHA, "feat/x", "main"] {
        for repo in [None, Some("repo"), Some("owner/repo"), Some("")] {
            assert_eq!(
                recognise(target, repo),
                Recognised::of("other"),
                "{target} {repo:?}"
            );
        }
    }
}

#[test]
fn a_title_is_one_short_line_while_branch_and_tag_stay_whole() {
    let long = "n".repeat(200);
    let spaced = "word-".repeat(60);
    for url in [
        "https://github.com/o/a%0Ab/pull/3".to_string(),
        format!("https://github.com/o/{long}/pull/3"),
        format!("https://github.com/o/{long}/commit/{SHA}"),
        format!("https://figma.com/design/KEY/{spaced}"),
        format!("https://figma.com/design/KEY/a%0Ab%09c%7F{long}"),
        format!("https://trello.com/c/AbC/1-{spaced}"),
    ] {
        let title = recognise(&url, None).title.unwrap();
        assert!(!title.chars().any(char::is_control), "{url} {title:?}");
        assert!(title.chars().count() <= 80, "{url} {title:?}");
    }
    assert_eq!(
        recognise("https://github.com/o/a%0Ab/pull/3", None)
            .title
            .as_deref(),
        Some("a b#3")
    );

    let branch = recognise(&format!("https://github.com/o/r/tree/{long}"), None);
    assert_eq!(branch.branch.as_deref(), Some(long.as_str()));
    assert_eq!(branch.title.map(|one| one.len()), Some(80));

    let release = recognise(&format!("https://github.com/o/r/releases/tag/{long}"), None);
    assert_eq!(release.tag.as_deref(), Some(long.as_str()));
    assert_eq!(release.title.map(|one| one.len()), Some(80));
}

#[test]
fn tistys_own_targets_and_bare_ids_give_a_key_and_no_title() {
    let task = TaskId::from_parts(1, 1).to_string();
    let doc = "desk-0001";
    let cases = [
        (format!("tisty:doc/{doc}"), "doc", doc),
        (format!("tisty:doc/{doc}#part"), "doc", doc),
        (format!("tisty://doc?id={doc}"), "doc", doc),
        (format!("tisty://doc/Some%20words?id={doc}"), "doc", doc),
        (format!("tisty:task/{task}"), "task", task.as_str()),
        (format!("tisty://task?id={task}"), "task", task.as_str()),
        (doc.to_string(), "doc", doc),
        (task.clone(), "task", task.as_str()),
    ];
    for (target, kind, id) in &cases {
        assert_eq!(
            recognise(target, None),
            Recognised::of(kind).key(id),
            "{target}"
        );
    }
    assert_eq!(
        recognise("attachments/cd-a3f9bb01.png", None),
        Recognised::of("file")
    );
}

#[test]
fn loose_text_is_other() {
    for target in [
        "",
        "   ",
        "a few words",
        "line\nbreak",
        "550e8400-e29b-41d4-a716-446655440000",
        "tisty:task/nothing",
        "file:///C:/x",
        "git@github.com:o/r.git",
    ] {
        assert_eq!(
            recognise(target, None),
            Recognised::of("other"),
            "{target:?}"
        );
    }
}

#[test]
fn nothing_is_ever_called_a_session_or_a_worktree() {
    let sample = [
        "session",
        "worktree",
        "sess-0001",
        "worktree/x",
        "https://claude.ai/code/session_01ABC",
        "https://github.com/o/r/tree/worktree",
        "https://example.com/session/1",
        "https://example.com/worktrees/1",
        r"C:\code\Worktress\repo",
        "/home/someone/worktrees/x",
        "tisty:doc/desk-0001",
    ];
    for target in sample {
        for repo in [None, Some("github.com/o/r")] {
            let kind = recognise(target, repo).kind;
            assert!(!["session", "worktree"].contains(&kind), "{target} {kind}");
        }
    }
}

#[test]
fn no_secret_of_an_address_is_kept() {
    for path in [
        "o/r/pull/5",
        "o/r",
        "o/r/tree/main",
        "somewhere/else/at/all",
    ] {
        for host in ["github.com", "example.com"] {
            let url = format!("https://user:hunter2@{host}/{path}?token=zzz9#access_token=zzz8");
            let said = serde_json::to_string(&recognise(&url, None)).unwrap();
            for secret in ["user", "hunter2", "zzz9", "zzz8"] {
                assert!(!said.contains(secret), "{url} {said}");
            }
        }
    }
}

#[test]
fn records_keep_the_ids_they_had_before_recognising() {
    let task = TaskId::from_parts(1, 1);
    for (url, id) in [
        (
            "https://github.com/owner/repo/pull/12",
            "637JPZ9MC6538CCTM9WN9T3KGJ",
        ),
        (
            "https://github.com/owner/repo/issues/7",
            "5BCAP3RVF6X3R7QJM2MWFX8099",
        ),
        (
            "https://gitlab.com/group/sub/repo/-/merge_requests/9",
            "50BNPCJRAGXNNZJH8HCR210RPS",
        ),
        (
            "https://gitea.example.org/owner/repo/pulls/3",
            "02T1WM23NX4DM6NFDFHFDAEENB",
        ),
        (
            "https://bitbucket.org/owner/repo/pull-requests/21",
            "10QEZR22S0KT7SA3HZ4G5NW8ZZ",
        ),
        ("https://example.com/notes", "59TE15KEMHRGH6QE5ZSKJ58GKM"),
    ] {
        assert_eq!(record_id(task, url).to_string(), id, "{url}");
    }
    assert_eq!(
        branch_record_id(task, "github.com/owner/repo", "feat/x").to_string(),
        "4YV6WSEHQYH4W8BKHFQSS7TGQM"
    );
}

fn disagreement(url: &str) -> Option<String> {
    let link = read(url)?;
    let (Some(repo), Some(number)) = (link.repo, link.number) else {
        return None;
    };
    let seen = recognise(url, None);
    let same = seen.repo.as_deref() == Some(repo.as_str()) && seen.number == Some(number);
    (matches!(seen.kind, "pr" | "issue") && !same).then(|| {
        format!(
            "{url}: record {repo} {number}, recognised {:?} {:?}",
            seen.repo, seen.number
        )
    })
}

#[test]
fn a_record_and_recognising_agree_on_repo_and_number() {
    for url in [
        "https://github.com/Owner/Repo/pull/12/files",
        "https://github.com/owner/repo/issues/7#issuecomment-1",
        "https://acme.ghe.com/o/r/pull/1",
        "https://gitlab.com/group/sub/repo/-/merge_requests/9",
        "https://gitlab.com/group/sub/repo/-/issues/4",
        "https://gitlab.com/group/sub/repo/issues/4",
        "https://gitlab.example.org/g/r/-/merge_requests/2",
        "https://bitbucket.org/o/r/pull-requests/21",
        "https://bitbucket.org/o/r/issues/3",
        "https://git.example.org/projects/P/repos/r/pull-requests/4",
        "https://git.example.org/bitbucket/projects/P/repos/r/pull-requests/4",
        "https://gitea.example.org/o/r/pulls/3",
        "https://codeberg.org/o/r/issues/3",
        "http://git.local:3000/o/r/pull/1",
        "https://example.org/folder/o/r/pulls/8",
        "https://user:pw@GitHub.com:8443/O/R/pull/5?tab=1#x",
    ] {
        let seen = recognise(url, None);
        assert!(matches!(seen.kind, "pr" | "issue"), "{url} {seen:?}");
        assert!(read(url).unwrap().repo.is_some(), "{url}");
        assert_eq!(disagreement(url), None);
    }
}

#[test]
fn an_address_its_record_reads_otherwise_is_just_web() {
    for url in [
        "https://git.example.org/-/projects/o/pull/12",
        "https://git.example.org/repos/o/-/pull/12",
        "https://git.example.org/o/projects/pull-requests/12/pull/12",
    ] {
        assert_eq!(
            recognise(url, None),
            on("web", "git.example.org", "git.example.org")
        );
    }
}

#[test]
fn a_kind_is_only_called_mistaken_when_the_real_one_is_sure() {
    let linear = "https://linear.app/acme/issue/ENG-1";
    let jira = "https://acme.atlassian.net/browse/ABC-1";
    let thread = "https://github.com/o/r/pull/12#discussion_r99";
    let sentry = "https://org.sentry.io/issues/45";
    let pull = "https://github.com/o/r/pull/3";
    let id = TaskId::from_parts(1, 1).to_string();
    for (said, target, expected) in [
        ("issue", linear, Some("ticket")),
        ("issue", jira, Some("ticket")),
        ("session", pull, Some("pr")),
        ("issue", pull, Some("pr")),
        ("pr", thread, None),
        ("issue", sentry, None),
        ("pr", pull, None),
        ("ticket", jira, None),
        ("web", pull, None),
        ("other", pull, None),
        ("worktree", "feat/x", None),
        ("branch", "release-2026", None),
        ("session", id.as_str(), None),
    ] {
        assert_eq!(mistaken(said, target), expected, "{said} {target}");
    }
}

fn made_of_known_words() -> impl Strategy<Value = String> {
    const HOSTS: &str = "\
        github.com a.ghe.com gitlab.com bitbucket.org codeberg.org dev.azure.com a.visualstudio.com \
        a.atlassian.net linear.app figma.com sentry.io git.example.org gitlab.example.org \
        confluence.example.org u:p@GitHub.com:8443";
    const WORDS: &str = "\
        o R pull pulls merge_requests pull-requests issues - projects users repos _git pullrequest \
        commit commits tree src branch browse ABC-1 orgs groups discussions releases tag actions \
        runs pages spaces wiki comments issue c d t 12 0 +5 .. %2F %0A % é \
        0123456789abcdef0123456789abcdef ?version=GB #discussion_r1";
    let word = proptest::sample::select(WORDS.split(' ').collect::<Vec<_>>());
    (
        proptest::sample::select(HOSTS.split(' ').collect::<Vec<_>>()),
        proptest::collection::vec(word, 0..10),
    )
        .prop_map(|(host, words)| format!("https://{host}/{}", words.join("/")))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 4_000,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn recognising_never_panics(target in "\\PC*", other in any::<String>(), repo in "\\PC*") {
        for target in [&target, &other, &format!("https://{target}")] {
            recognise(target, None);
            recognise(target, Some(&repo));
            mistaken("issue", target);
        }
    }

    #[test]
    fn an_address_of_known_words_never_panics_and_agrees_with_its_record(url in made_of_known_words()) {
        recognise(&url, None);
        prop_assert_eq!(disagreement(&url), None);
    }
}
