use super::*;

const SKILL: &str = "---\nagent: global/skill/review/SKILL.md\n---\n";
const RULE: &str = "---\nagent: project/rule/ts.mdc\n---\n";

fn skill(header: &str) -> String {
    format!("{SKILL}{header}# Review\n")
}

const GOOD: &str = "---\nname: review\ndescription: Reads a change\n---\n";

#[test]
fn a_header_left_as_it_was_or_written_well_is_taken() {
    let was = skill(GOOD);
    assert_eq!(header_fault(&was, &was), None);
    let more = skill(
        "---\nname: review\ndescription: >\n  Reads\n  a change\nallowed-tools:\n  - Read\n---\n",
    );
    assert_eq!(header_fault(&was, &more), None);
    assert_eq!(
        header_fault(&was.replace('\n', "\r\n"), &more.replace('\n', "\r\n")),
        None
    );
}

#[test]
fn the_line_that_fails_is_the_one_named() {
    let was = skill(GOOD);
    let bad = |line: &str| {
        header_fault(
            &was,
            &skill(&GOOD.replacen("---\n", &format!("---\n{line}\n"), 1)),
        )
    };
    assert_eq!(
        bad("allowed tools"),
        Some(HeaderFault::Line("allowed tools".into()))
    );
    assert_eq!(
        bad("model: one: two"),
        Some(HeaderFault::Line("model: one: two".into()))
    );
    assert_eq!(
        bad("name: again"),
        Some(HeaderFault::Line("name: review".into()))
    );
}

#[test]
fn a_skill_needs_its_name_and_what_it_does() {
    let was = skill(GOOD);
    let without = skill("---\nname: review\ndescription: ''\n---\n");
    assert_eq!(
        header_fault(&was, &without),
        Some(HeaderFault::Lacks("description"))
    );
    assert_eq!(
        header_fault(&was, &skill("")),
        Some(HeaderFault::Lacks("name"))
    );
}

#[test]
fn a_header_that_no_longer_closes_or_opens_is_told() {
    let was = skill(GOOD);
    for broken in [
        "---\nname: review\ndescription: Reads a change\n",
        "name: review\ndescription: Reads a change\n---\n",
        "--\nname: review\ndescription: Reads a change\n---\n",
    ] {
        assert_eq!(
            header_fault(&was, &skill(broken)),
            Some(HeaderFault::Open),
            "{broken}"
        );
    }
}

#[test]
fn a_rule_keeps_the_values_its_assistant_takes_and_may_lose_its_header() {
    let was = format!("{RULE}---\nglobs: src/*.ts\n---\nWords\n");
    let globs = format!("{RULE}---\nglobs: *.ts,*.tsx\nalwaysApply: false\n---\nWords\n");
    assert_eq!(header_fault(&was, &globs), None);
    assert_eq!(header_fault(&was, &format!("{RULE}Words\n")), None);
    let bad = format!("{RULE}---\nglobs *.ts\n---\nWords\n");
    assert_eq!(
        header_fault(&was, &bad),
        Some(HeaderFault::Line("globs *.ts".into()))
    );
}

#[test]
fn what_was_broken_already_does_not_hold_the_words() {
    let was = skill("---\nname: review\nodd line\n---\n");
    assert_eq!(
        header_fault(&was, &was.replace("# Review", "# Another")),
        None
    );
    assert_eq!(header_fault(&skill(""), &skill("---\nname: r\n")), None);
}

#[test]
fn a_document_of_no_agent_is_never_looked_at() {
    assert_eq!(header_fault("---\na: b\n---\n", "---\nodd\n---\n"), None);
}
