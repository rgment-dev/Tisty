use super::*;

const HASH: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn an_attachment_and_a_repo_s_commit_are_read_from_the_target_alone() {
    let cases = [
        ("attachments/ab/sheet.md", None, RefKind::File),
        (HASH, Some("github.com/acme/app"), RefKind::Commit),
    ];

    for (target, repo, kind) in cases {
        assert_eq!(read_alone(target, repo), Some(kind), "{target}");
    }
}
