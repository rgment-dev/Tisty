use super::*;

fn bare(kind: RefKind) -> Gathered {
    Gathered {
        id: RefId::from_parts(1, 1),
        from: Origin::Reference,
        step: None,
        kind,
        target: None,
        title: None,
        repo: None,
        branch: None,
        commit: None,
        agent: None,
        session: None,
        computer: None,
        record: None,
        stage: None,
        at: None,
        by: None,
        via: None,
    }
}

#[test]
fn what_has_no_address_is_told_by_its_short_commit_or_branch_and_its_repo() {
    let commit = Gathered {
        commit: Some("0123456789abcdef0123456789abcdef01234567".into()),
        repo: Some("github.com/acme/app".into()),
        ..bare(RefKind::Commit)
    };
    let branch = Gathered {
        branch: Some("feat/export".into()),
        ..bare(RefKind::Branch)
    };

    assert_eq!(
        what_of(&commit),
        "commit `0123456789ab` of github.com/acme/app"
    );
    assert_eq!(what_of(&branch), "branch `feat/export`");
}

#[test]
fn a_title_of_spaces_gives_way_to_what_it_points_at() {
    let page = Gathered {
        target: Some("https://example.com/guide".into()),
        title: Some("  ".into()),
        ..bare(RefKind::Web)
    };

    assert_eq!(label_of(&page), "https://example.com/guide");
}

#[test]
fn counts_by_kind_read_the_same_in_words_and_in_fields() {
    let kinds = BTreeMap::from([(RefKind::Pr, 2), (RefKind::Web, 1)]);

    assert_eq!(counted(&kinds), "2 pr, 1 web");
    assert_eq!(by_name(&kinds), json!({ "pr": 2, "web": 1 }));
}
