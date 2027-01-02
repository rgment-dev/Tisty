use super::*;
use crate::mirror::parted::tests::Old;
use crate::mirror::{Answer, Called, EarlierHere, MOST_CALLS, Shell, Side};

const FILE: &str = "s.json";
const LINE: &str = r#""C:\Tisty\tisty.exe" run-script --name one.example:check.sh"#;
const OTHER: &str = "'/opt/tisty' run-script --name one.example:check.sh";

fn call(instead: &str, script: &str) -> serde_json::Value {
    json!({ "instead": instead, "script": script })
}

fn calling(kind: &str, calls: serde_json::Value) -> Union {
    let to = json!([{
        "place": "out", "at": FILE, "part": { "kind": kind, "at": "steps" }, "calls": calls,
    }]);
    read(json!({
        "of": {}, "own": ["step"], "to": to, "ways": { "out": true, "back": false },
    }))
}

fn world(value: serde_json::Value) -> World {
    let mut world = World::new();
    let by = Some(DeviceId(HERE.into()));
    world.owned.insert("step".into(), Owned { value, by });
    world.with(&calling("item", json!([call("{check}", "check.sh")])));
    world.agree("m", &[Hand::Plugin(whose().plugin)]);
    world
}

fn step(run: &str) -> serde_json::Value {
    json!({ "note": "say {check}", "run": run, "{check}": 1 })
}

fn file(world: &World) -> PathBuf {
    world.out.join("out").join(FILE)
}

fn puts(world: &World, steps: &[serde_json::Value]) {
    std::fs::create_dir_all(world.out.join("out")).unwrap();
    std::fs::write(file(world), json!({ "steps": steps }).to_string()).unwrap();
}

fn steps(world: &World) -> serde_json::Value {
    let text = std::fs::read_to_string(file(world)).unwrap();
    serde_json::from_str::<serde_json::Value>(&text).unwrap()["steps"].clone()
}

fn agrees(world: &mut World) {
    let laid = world.due();
    let thing = laid.due[0].thing();
    let home = world.paths.data().join("mirrors");
    let seen = foresee(&home, &world.book, std::slice::from_ref(&thing)).remove(0);
    let yes = Answer {
        keep: Side::Doc,
        here: seen.here.unwrap(),
        there: seen.there,
        anew: false,
    };
    world.book.answer(thing.spot(), yes);
}

#[test]
fn a_piece_that_names_no_approved_script_waits_and_its_file_is_not_even_read() {
    let mut world = world(step("{check}"));
    puts(&world, &[step(LINE)]);
    let laid = world.due();
    assert!(laid.due.is_empty());
    let held = &laid.held[0];
    assert_eq!((held.why, laid.held.len()), (Why::Unapproved, 1));
    assert!(held.at.is_some() && held.part.is_some());
    assert_eq!(world.turn(), []);
    assert_eq!(
        world.book.rows().count(),
        0,
        "written by hand, it is no yes"
    );
}

#[test]
fn each_computer_writes_its_own_line_once_the_person_says_so() {
    let mut world = world(step("{check}"));
    world.approved.insert("check.sh".into(), LINE.into());
    puts(&world, &[json!({ "run": "mine" })]);
    assert_eq!(world.turn(), [Act::Wait(Why::Asks)], "whatever the file is");
    agrees(&mut world);
    assert_eq!(world.turn(), [Act::Write]);
    assert_eq!(steps(&world), json!([{ "run": "mine" }, step(LINE)]));
    assert_eq!(world.turn(), [Act::Rest]);

    let said = serde_json::to_string(&world.state().mirrors().next().unwrap().union).unwrap();
    assert!(said.contains("check.sh") && !said.contains("run-script"));

    world.approved.insert("check.sh".into(), OTHER.into());
    assert_eq!(world.turn(), [Act::Wait(Why::Asks)]);
    agrees(&mut world);
    assert_eq!(world.turn(), [Act::Write]);
    assert_eq!(steps(&world), json!([{ "run": "mine" }, step(OTHER)]));
}

#[test]
fn what_called_the_script_before_goes_on_until_the_yes_and_leaves_in_that_write() {
    let mut world = world(step("{check}"));
    world.approved.insert("check.sh".into(), LINE.into());
    let old = Old {
        said: r#"{"run":"old"},"#,
        goes: Ok(()),
    };
    world.earlier = EarlierHere(Some(std::rc::Rc::new(old)));
    let (before, mine) = (json!({ "run": "old" }), json!({ "run": "mine" }));
    puts(&world, &[before.clone(), mine.clone()]);
    assert_eq!(world.turn(), [Act::Wait(Why::Asks)]);
    assert_eq!(steps(&world), json!([before, mine]));
    agrees(&mut world);
    assert_eq!(world.turn(), [Act::Write]);
    assert_eq!(steps(&world), json!([mine, step(LINE)]));
    assert_eq!(world.turn(), [Act::Rest]);
}

#[test]
fn a_piece_that_leaves_its_script_for_another_command_waits_for_the_person_too() {
    let mut world = world(step("{check}"));
    world.approved.insert("check.sh".into(), LINE.into());
    world.turn();
    agrees(&mut world);
    assert_eq!(world.turn(), [Act::Write]);
    world.owned.get_mut("step").unwrap().value = step("some other command");
    assert_eq!(world.turn(), [Act::Wait(Why::Asks)]);
    assert_eq!(steps(&world), json!([step(LINE)]));
}

#[test]
fn once_the_yes_is_taken_back_what_was_written_stays_and_nothing_new_goes_out() {
    let mut world = world(step("{check}"));
    world.approved.insert("check.sh".into(), LINE.into());
    world.turn();
    agrees(&mut world);
    assert_eq!(world.turn(), [Act::Write]);
    world.approved.clear();
    let more = json!({ "run": "{check}", "more": true });
    world.owned.get_mut("step").unwrap().value = more;
    assert_eq!(world.whys(), [Why::Unapproved]);
    assert_eq!(world.turn(), []);
    assert_eq!(steps(&world), json!([step(LINE)]));
    assert!(world.due().left(&world.book).is_empty());
}

#[test]
fn only_the_scripts_a_piece_names_count_for_it() {
    let mut world = world(json!({ "run": "echo {check}", "{check}": "none" }));
    assert_eq!(world.turn(), [Act::Wait(Why::Asks)], "it may name one");
    agrees(&mut world);
    assert_eq!(world.turn(), [Act::Write], "no text is that one alone");
    assert_eq!(steps(&world)[0]["run"], "echo {check}");

    let (one, two) = (call("{check}", "check.sh"), call("{done}", "done.sh"));
    world.with(&calling("item", json!([one, two])));
    world.agree("m", &[Hand::Plugin(whose().plugin)]);
    world.approved.insert("check.sh".into(), LINE.into());
    let both = json!([{ "run": "{check}" }, { "run": "{done}" }]);
    world.owned.get_mut("step").unwrap().value = both;
    assert_eq!(world.whys(), [Why::Unapproved]);
    world.approved.insert("done.sh".into(), OTHER.into());
    let laid = world.due();
    let words: serde_json::Value = serde_json::from_str(laid.due[0].thing().words).unwrap();
    assert_eq!(words, json!([{ "run": LINE }, { "run": OTHER }]));
}

#[test]
fn a_call_names_a_script_of_its_own_plugin_in_a_piece_of_json_and_nothing_else() {
    let fits = |calls| calling("key", calls).fits();
    let named = |line: &str| json!([{ "instead": "x", "script": "a.sh", "line": line }]);
    assert_eq!(fits(json!([call("x", "a.sh")])), Ok(()));
    assert_eq!(fits(named("start")), Ok(()));
    let many: Vec<_> = (0..=MOST_CALLS)
        .map(|one| call(&format!("{one}"), "a.sh"))
        .collect();
    for wrong in [
        json!([call("x", "other.example:a.sh")]),
        json!([call("x", "../a.sh")]),
        json!([call("x", "a.txt")]),
        json!([call("", "a.sh")]),
        json!([call("x", "a.sh"), call("x", "b.sh")]),
        named("a:b"),
        json!(many),
    ] {
        assert_eq!(fits(wrong.clone()), Err(Unset::Calls), "{wrong}");
    }
    let one: Called = serde_json::from_value(call("x", "a.sh")).unwrap();
    assert_eq!(one.windows, Shell::Sh);
    let mut whole = calling("key", json!([call("x", "a.sh")]));
    whole.to[0].part = None;
    assert_eq!(whole.fits(), Err(Unset::Calls));
    let mut line = calling("line", json!([call("x", "a.sh")]));
    line.to[0].at = "s.txt".into();
    assert_eq!(line.fits(), Err(Unset::Calls));
}
