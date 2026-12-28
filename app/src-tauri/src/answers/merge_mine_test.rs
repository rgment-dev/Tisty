use super::*;
use crate::answers::papers::one_step_back;
use tisty_core::Op;
use tisty_core::event::{DocAdd, Said};

use crate::answers::turns::Turn;

fn session() -> (tempfile::TempDir, Session) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    std::fs::create_dir_all(paths.docs()).unwrap();
    let session = Session::at(paths).unwrap();
    (tmp, session)
}

fn merged_held(
    session: &mut Session,
    id: String,
    base: Option<&str>,
    mine: &str,
    mine_stands: bool,
) -> Answer<Merge> {
    let alone = tisty_core::docs::hold(&session.paths.docs()).unwrap();
    merged(session, alone, id, base, mine, mine_stands)
}

fn filed(session: &mut Session, body: &str) -> String {
    let made =
        tisty_core::docs::create(&session.paths.docs(), &session.config.device_id, body).unwrap();
    session
        .commit(Op::DocAdd {
            id: ulid::Ulid::generate(),
            d: DocAdd {
                file: made.id.clone(),
                order: tisty_core::order::first(),
                said: Some(Said::of(body)),
                ..DocAdd::default()
            },
        })
        .unwrap();
    made.id
}

fn on_disk(session: &Session, id: &str) -> String {
    tisty_core::docs::read(&session.paths.docs(), id).unwrap()
}

fn agent_writes(session: &Session, id: &str, body: &str) {
    tisty_core::docs::write(&session.paths.docs(), id, body).unwrap();
}

fn told(said: &[&str]) -> String {
    format!("{}\n", said.join("\n\n"))
}

fn base() -> String {
    told(&["# Doc", "A", "medio", "otro", "Z"])
}

fn mine() -> String {
    told(&["# Doc", "A mia", "medio", "otro", "Z"])
}

fn theirs() -> String {
    told(&["# Doc", "A del agente", "medio", "otro", "Z del agente"])
}

fn woven(done: Merge) -> Woven {
    match done {
        Merge::Woven(woven) => woven,
        Merge::Torn { torn, .. } => panic!("it should have woven, but said torn: {torn:?}"),
    }
}

fn turn(n: u64) -> Option<Turn> {
    Some(Turn {
        hand: "a".to_string(),
        n,
    })
}

#[test]
fn standing_by_mine_keeps_what_the_agent_wrote_in_other_blocks() {
    let (_tmp, mut session) = session();
    let id = filed(&mut session, &base());
    agent_writes(&session, &id, &theirs());

    let done = merged_held(&mut session, id.clone(), Some(&base()), &mine(), true).unwrap();

    let expected = told(&["# Doc", "A mia", "medio", "otro", "Z del agente"]);
    assert_eq!(on_disk(&session, &id), expected);
    assert_eq!(woven(done).body, expected);
}

#[test]
fn a_weave_says_the_print_of_the_body_it_wove_over() {
    let (_tmp, mut session) = session();
    let id = filed(&mut session, &base());
    agent_writes(&session, &id, &theirs());

    let done = merged_held(&mut session, id.clone(), Some(&base()), &mine(), true).unwrap();

    let done = woven(done);
    assert_eq!(done.seen, tisty_core::docs::print_of_text(&theirs()));
    assert_ne!(done.seen, done.print);
}

#[test]
fn a_weave_over_a_write_that_came_after_the_clash_says_the_print_of_that_later_body() {
    let (_tmp, mut session) = session();
    let id = filed(&mut session, &base());
    agent_writes(&session, &id, &theirs());
    let later = told(&[
        "# Doc",
        "A del agente",
        "medio",
        "otro nuevo",
        "Z del agente",
    ]);
    agent_writes(&session, &id, &later);

    let done = merged_held(&mut session, id.clone(), Some(&base()), &mine(), true).unwrap();

    assert_eq!(woven(done).seen, tisty_core::docs::print_of_text(&later));
}

#[test]
fn without_standing_by_mine_a_clash_writes_nothing_and_says_how_many_places() {
    let (_tmp, mut session) = session();
    let id = filed(&mut session, &base());
    agent_writes(&session, &id, &theirs());

    let done = merged_held(&mut session, id.clone(), Some(&base()), &mine(), false).unwrap();

    assert!(matches!(done, Merge::Torn { torn: Some(1), .. }));
    assert_eq!(on_disk(&session, &id), theirs());
}

#[test]
fn a_clash_with_no_base_to_weave_from_says_the_whole_page_would_go_back() {
    let (_tmp, mut session) = session();
    let id = filed(&mut session, &base());
    agent_writes(&session, &id, &theirs());

    let done = merged_held(&mut session, id.clone(), None, &mine(), false).unwrap();

    assert!(matches!(done, Merge::Torn { torn: None, .. }));
    assert_eq!(on_disk(&session, &id), theirs());
}

#[test]
fn the_agent_writing_between_the_clash_and_the_click_is_woven_against_the_new_disk() {
    let (_tmp, mut session) = session();
    let id = filed(&mut session, &base());
    agent_writes(&session, &id, &theirs());
    let seen = merged_held(&mut session, id.clone(), Some(&base()), &mine(), false).unwrap();
    assert!(matches!(seen, Merge::Torn { torn: Some(1), .. }));
    let later = told(&[
        "# Doc",
        "A del agente",
        "medio",
        "otro nuevo",
        "Z del agente",
    ]);
    agent_writes(&session, &id, &later);

    merged_held(&mut session, id.clone(), Some(&base()), &mine(), true).unwrap();

    assert_eq!(
        on_disk(&session, &id),
        told(&["# Doc", "A mia", "medio", "otro nuevo", "Z del agente"]),
        "what the agent wrote after the bar was shown was written over blind"
    );
}

#[test]
fn standing_by_mine_keeps_what_it_replaced_as_the_step_back() {
    let (_tmp, mut session) = session();
    let id = filed(&mut session, &base());
    agent_writes(&session, &id, &theirs());

    merged_held(&mut session, id.clone(), Some(&base()), &mine(), true).unwrap();

    assert_eq!(one_step_back(&session, &id), Some(theirs()));
}

#[test]
fn the_whole_page_put_back_for_lack_of_a_base_is_kept_as_a_version_to_go_back_to() {
    let (_tmp, mut session) = session();
    let id = filed(&mut session, &base());
    agent_writes(&session, &id, &theirs());

    let done = merged_held(&mut session, id.clone(), None, &mine(), true).unwrap();

    assert_eq!(woven(done).body, mine());
    assert_eq!(on_disk(&session, &id), mine());
    assert_eq!(
        one_step_back(&session, &id),
        Some(theirs()),
        "the agent's words were erased with no way back"
    );
}

#[test]
fn if_the_version_cannot_be_kept_nothing_is_written() {
    let (_tmp, mut session) = session();
    let id = filed(&mut session, &base());
    agent_writes(&session, &id, &theirs());
    let history = session.paths.data().join(tisty_core::history::FOLDER);
    let _ = std::fs::remove_dir_all(&history);
    std::fs::write(&history, "not a folder").unwrap();

    let done = merged_held(&mut session, id.clone(), Some(&base()), &mine(), true);

    assert!(done.is_err(), "it wrote without keeping what it replaced");
    assert_eq!(on_disk(&session, &id), theirs());
}

#[test]
fn the_same_turn_sent_again_weaves_to_the_same_page_and_keeps_the_same_step_back() {
    let (_tmp, mut session) = session();
    let id = filed(&mut session, &base());
    agent_writes(&session, &id, &theirs());
    let go = |session: &mut Session| {
        super::super::turns::in_turn(
            session,
            &id,
            turn(1),
            |session| merged_held(session, id.clone(), Some(&base()), &mine(), true),
            |done| matches!(done, Merge::Woven(_)),
        )
        .unwrap()
    };

    go(&mut session);
    let once = on_disk(&session, &id);
    go(&mut session);

    assert_eq!(on_disk(&session, &id), once);
    assert_eq!(one_step_back(&session, &id), Some(theirs()));
}

#[test]
fn a_page_kept_with_crlf_stays_so_after_standing_by_mine() {
    let (_tmp, mut session) = session();
    let crlf = |text: String| text.replace('\n', "\r\n");
    let id = filed(&mut session, &crlf(base()));
    agent_writes(&session, &id, &crlf(theirs()));

    merged_held(&mut session, id.clone(), Some(&base()), &mine(), true).unwrap();

    let now = on_disk(&session, &id);
    assert_eq!(
        now,
        crlf(told(&["# Doc", "A mia", "medio", "otro", "Z del agente"]))
    );
    assert!(!now.replace("\r\n", "").contains('\n'), "{now:?}");
}

#[cfg(windows)]
#[test]
fn a_page_another_program_shares_for_reading_is_held_open_not_a_failure_whichever_way_it_is_saved()
{
    use std::os::windows::fs::OpenOptionsExt;

    for (share, mine_stands) in [(1u32, true), (1, false), (3, true), (3, false)] {
        let (_tmp, mut session) = session();
        let id = filed(&mut session, &base());
        agent_writes(
            &session,
            &id,
            &told(&["# Doc", "A", "medio", "otro", "Z del agente"]),
        );
        let file = tisty_core::docs::resolve(&session.paths.docs(), &id).unwrap();
        let _held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(share)
            .open(&file)
            .unwrap();

        let refused = merged_held(
            &mut session,
            id.clone(),
            Some(&base()),
            &mine(),
            mine_stands,
        )
        .err()
        .expect("a held page cannot be written");

        assert_eq!(
            refused.code, "documentHeldOpen",
            "share {share} mine {mine_stands}"
        );
    }
}

#[test]
fn a_clash_where_both_changed_the_properties_says_so_and_one_where_only_the_words_clashed_does_not()
{
    let (_tmp, mut session) = session();
    let with_title = |title: &str, body: &str| format!("---\ntitle: {title}\n---\n\n{body}");
    let base = with_title("uno", &base());
    let id = filed(&mut session, &base);
    agent_writes(&session, &id, &with_title("tres", &theirs()));
    let mine_front = with_title("dos", &mine());

    let both = merged_held(&mut session, id.clone(), Some(&base), &mine_front, false).unwrap();
    assert!(matches!(
        both,
        Merge::Torn {
            torn: Some(1),
            front: true
        }
    ));

    agent_writes(&session, &id, &with_title("uno", &theirs()));
    let words_only =
        merged_held(&mut session, id.clone(), Some(&base), &mine_front, false).unwrap();
    assert!(matches!(
        words_only,
        Merge::Torn {
            torn: Some(1),
            front: false
        }
    ));
}

#[test]
fn standing_by_mine_keeps_the_agents_words_in_the_block_beside_the_clash() {
    let (_tmp, mut session) = session();
    let base = told(&["p1", "p2", "p3", "p4", "p5", "p6"]);
    let mine = told(&["M1", "p2", "p3", "p4", "p5", "M6"]);
    let theirs = told(&["T1", "T2", "p3", "T4", "p5", "T6"]);
    let id = filed(&mut session, &base);
    agent_writes(&session, &id, &theirs);

    let done = merged_held(&mut session, id.clone(), Some(&base), &mine, true).unwrap();

    let expected = told(&["M1", "T2", "p3", "T4", "p5", "M6"]);
    assert_eq!(on_disk(&session, &id), expected);
    assert_eq!(woven(done).body, expected);
}

const SKILL_LINES: &str = "---\nagent: claude/skill/review/SKILL.md\n---\n";
const SKILL_HEADER: &str = "---\nname: review\ndescription: Reads a diff\n---\n";
const SKILL_WORDS: &str = "# Review\n";

fn skill(header: &str, words: &str) -> String {
    format!("{SKILL_LINES}{header}{words}")
}

fn broken_headers() -> [(&'static str, &'static str, Option<&'static str>); 3] {
    [
        (
            "---\nname: review\ndescription: Reads a diff\n",
            "agentHeaderOpen",
            None,
        ),
        (
            "---\nname: review\ndescription: Reads a diff\nnme review\n---\n",
            "agentHeaderLine",
            Some("nme review"),
        ),
        (
            "---\nname: review\n---\n",
            "agentHeaderLacks",
            Some("description"),
        ),
    ]
}

fn on_file(session: &Session, id: &str) -> std::path::PathBuf {
    session.paths.docs().join(format!("{id}.md"))
}

fn saved_held(session: Session, id: &str, body: &str) -> (Session, Answer<()>) {
    let held = std::sync::Mutex::new(session);
    let said = crate::answers::laying::saved(&held, id.to_string(), body.into(), None, None, None);
    (held.into_inner().unwrap(), said.map(|_| ()))
}

#[test]
fn a_save_that_breaks_a_skills_header_is_refused_and_leaves_the_file_as_it_was() {
    for (header, code, name) in broken_headers() {
        let (_tmp, mut session) = session();
        let id = filed(&mut session, &skill(SKILL_HEADER, SKILL_WORDS));
        let before = std::fs::read(on_file(&session, &id)).unwrap();

        let (session, said) = saved_held(session, &id, &skill(header, SKILL_WORDS));

        let refused = said.unwrap_err();
        assert_eq!(refused.code, code);
        assert_eq!(refused.name.as_deref(), name, "{code}");
        assert_eq!(std::fs::read(on_file(&session, &id)).unwrap(), before);
    }
}

#[test]
fn a_weave_that_breaks_a_skills_header_is_refused_and_leaves_the_file_as_it_was() {
    for (header, code, name) in broken_headers() {
        for mine_stands in [false, true] {
            let (_tmp, mut session) = session();
            let was = skill(SKILL_HEADER, SKILL_WORDS);
            let id = filed(&mut session, &was);
            let before = std::fs::read(on_file(&session, &id)).unwrap();

            let mine = skill(header, SKILL_WORDS);
            let done = merged_held(&mut session, id.clone(), Some(&was), &mine, mine_stands);

            let Err(refused) = done else {
                panic!("{code} went through");
            };
            assert_eq!(refused.code, code);
            assert_eq!(refused.name.as_deref(), name, "{code}");
            assert_eq!(std::fs::read(on_file(&session, &id)).unwrap(), before);
        }
    }
}

#[test]
fn saving_or_weaving_the_same_skill_leaves_its_file_untouched_however_its_lines_end() {
    for ending in ["\n", "\r\n"] {
        let (_tmp, mut session) = session();
        let body = skill(SKILL_HEADER, SKILL_WORDS).replace('\n', ending);
        let id = filed(&mut session, &body);
        std::fs::write(on_file(&session, &id), &body).unwrap();
        let logged = |session: &Session| {
            tisty_core::store::read_all(session.paths.store())
                .unwrap()
                .len()
        };
        let told_before = logged(&session);

        let (mut session, said) = saved_held(session, &id, &body);
        said.unwrap();
        assert_eq!(
            std::fs::read(on_file(&session, &id)).unwrap(),
            body.as_bytes()
        );

        assert_eq!(logged(&session), told_before);
        merged_held(&mut session, id.clone(), Some(&body), &body, false).unwrap();
        assert_eq!(
            std::fs::read(on_file(&session, &id)).unwrap(),
            body.as_bytes()
        );
    }
}

#[test]
fn a_header_already_broken_does_not_hold_back_the_words_under_it() {
    for (header, code, _) in broken_headers() {
        let (_tmp, mut session) = session();
        let id = filed(&mut session, &skill(header, SKILL_WORDS));
        let next = skill(header, "# Review\n\nMore.\n");

        let (session, said) = saved_held(session, &id, &next);

        assert!(said.is_ok(), "{code}: {:?}", said.err().map(|one| one.code));
        assert_eq!(on_disk(&session, &id), next);

        let mut session = session;
        let woven_next = skill(header, "# Review\n\nMore.\n\nLast.\n");
        let done = merged_held(&mut session, id.clone(), Some(&next), &woven_next, false);
        assert!(done.is_ok(), "{code}: {:?}", done.err().map(|one| one.code));
        assert_eq!(on_disk(&session, &id), woven_next);
    }
}
