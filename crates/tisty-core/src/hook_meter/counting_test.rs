use super::*;
use crate::hook_meter::{Declared, Meter, counted_with};
use crate::hook_runs::{Calls, Outcome, Run};

fn now() -> jiff::Timestamp {
    "2026-12-28T12:00:00Z".parse().unwrap()
}

fn ago(days: i64) -> jiff::Timestamp {
    days_before(now(), days).unwrap()
}

fn call(days: i64, version: Option<&str>, outcome: Outcome) -> Run {
    let mut run = Run::asked(ago(days), "guard.sh", "claude", "before-tool");
    run.version = version.map(str::to_string);
    run.outcome = outcome;
    run.took_ms = Some(100);
    run.timeout_s = 10;
    run
}

fn many(count: usize, days: i64, version: &str, outcome: Outcome) -> Vec<Run> {
    (0..count)
        .map(|_| call(days, Some(version), outcome))
        .collect()
}

fn hourly(version: &str, days: i64) -> Vec<Run> {
    (0..120)
        .map(|n| {
            let mut run = call(days, Some(version), Outcome::Ran);
            run.at += jiff::SignedDuration::from_mins(n * 10);
            run
        })
        .collect()
}

fn in_distro(mut run: Run) -> Run {
    run.distro = Some("ubuntu".to_string());
    run
}

fn told(runs: &[Run], running: &str, period: Period, mark: Option<jiff::Timestamp>) -> Meter {
    let marks = mark.map(|at| ("guard.sh".to_string(), at));
    let counting = Counting {
        period,
        marks: marks.into_iter().collect(),
    };
    let declared = |_: &str| {
        Some(Declared {
            version: Some(running.to_string()),
            event: "before-tool".to_string(),
            tools: "any".to_string(),
            ..Declared::default()
        })
    };
    let zone = jiff::tz::TimeZone::UTC;
    let mut all = counted_with(&Calls::of(runs), now(), &zone, &declared, &counting);
    assert_eq!(all.len(), 1);
    all.remove(0)
}

#[test]
fn since_the_change_no_figure_holds_a_call_of_the_version_before() {
    let mut runs = many(6, 3, "old", Outcome::Failed);
    runs.extend(many(4, 1, "new", Outcome::Ran));
    let change = told(&runs, "new", Period::Change, None);
    assert_eq!(
        (change.times.calls, change.ran, change.total_ms),
        (4, 4, 400)
    );
    assert_eq!((change.times.unchecked, change.counts.failed), (0, 0));
    assert_eq!(change.warning, None);
    assert_eq!(change.days.len(), 1);
    assert_eq!(change.first, ago(1));
    let month = told(&runs, "new", Period::Month, None);
    assert_eq!((month.times.calls, month.times.unchecked), (10, 6));
    assert_eq!(month.warning.unwrap().unchecked, 6);
}

#[test]
fn a_version_that_comes_back_counts_from_its_return() {
    let mut runs = many(5, 9, "one", Outcome::Ran);
    runs.extend(many(3, 6, "two", Outcome::Ran));
    runs.extend(many(2, 2, "one", Outcome::Ran));
    let meter = told(&runs, "one", Period::Change, None);
    assert_eq!((meter.times.calls, meter.first), (2, ago(2)));
}

#[test]
fn undoing_a_change_starts_the_grade_the_speed_and_the_figures_over_together() {
    let mut runs = hourly("one", 12);
    for run in &mut runs {
        run.acted = Some(true);
    }
    assert!(
        told(&runs, "one", Period::Month, None)
            .score
            .unwrap()
            .grade
            .is_some()
    );
    runs.extend(hourly("two", 6));
    runs.extend(many(12, 1, "one", Outcome::Ran));
    let change = told(&runs, "one", Period::Change, None);
    assert_eq!((change.ran, change.acted, change.times.timed), (12, 0, 12));
    for period in [Period::Change, Period::Week, Period::Month] {
        let meter = told(&runs, "one", period, None);
        let score = meter.score.unwrap();
        assert_eq!((score.grade, score.since), (None, Some(change.first)));
        assert_eq!(score.wait.unwrap().calls, change.ran);
        assert!(score.parts.iter().all(|part| part.count.is_none()));
        assert!(score.before.is_some());
        assert_eq!(meter.times.slow_ms, change.times.slow_ms);
    }
}

#[test]
fn a_distribution_still_on_the_earlier_version_does_not_move_the_change() {
    let mut runs = many(4, 3, "new", Outcome::Ran);
    runs.push(in_distro(call(1, Some("old"), Outcome::Ran)));
    let meter = told(&runs, "new", Period::Change, None);
    assert_eq!((meter.times.calls, meter.first), (4, ago(3)));
}

#[test]
fn lines_from_before_versions_were_kept_all_count_since_the_change() {
    let runs = [call(9, None, Outcome::Ran), call(1, None, Outcome::Ran)];
    assert_eq!(told(&runs, "new", Period::Change, None).times.calls, 2);
}

#[test]
fn calls_refused_before_the_new_version_ever_ran_still_warn_since_the_change() {
    let mut runs = many(5, 4, "old", Outcome::Ran);
    runs.extend((0..3).map(|_| call(1, None, Outcome::Unregistered)));
    runs.push(in_distro(call(1, None, Outcome::DistroUnread)));
    runs.push(in_distro(call(6, None, Outcome::DistroUnread)));
    let meter = told(&runs, "new", Period::Change, None);
    assert_eq!((meter.times.calls, meter.times.unchecked), (4, 4));
    assert_eq!(meter.warning.unwrap().unchecked, 4);
}

#[test]
fn a_week_leaves_out_what_is_older() {
    let mut runs = many(5, 8, "one", Outcome::Failed);
    runs.extend(many(2, 7, "one", Outcome::Ran));
    let meter = told(&runs, "one", Period::Week, None);
    assert_eq!((meter.times.calls, meter.counts.failed), (2, 0));
}

#[test]
fn no_period_counts_what_is_before_the_mark() {
    let mut runs = many(120, 3, "one", Outcome::Failed);
    runs.extend(many(2, 1, "one", Outcome::Ran));
    for period in [Period::Change, Period::Week, Period::Month] {
        let meter = told(&runs, "one", period, Some(ago(2)));
        assert_eq!((meter.times.calls, meter.times.unchecked), (2, 0));
        assert_eq!((meter.warning, meter.marked_at), (None, Some(ago(2))));
        let score = meter.score.unwrap();
        assert_eq!((score.grade, score.since), (None, Some(ago(1))));
    }
}

#[test]
fn a_hook_with_no_call_since_its_mark_is_told_with_none() {
    let runs = many(9, 3, "one", Outcome::Failed);
    let meter = told(&runs, "one", Period::Month, Some(now()));
    assert_eq!((meter.times.calls, meter.ran, meter.total_ms), (0, 0, 0));
    assert_eq!((meter.first, meter.last), (now(), ago(3)));
    assert_eq!(meter.score.unwrap().grade, None);
    assert!(meter.days.is_empty() && meter.slowest.is_empty() && meter.warning.is_none());
}

#[test]
fn a_hook_with_no_call_in_the_period_says_from_when_it_counts() {
    let runs = many(9, 9, "one", Outcome::Ran);
    let week = told(&runs, "one", Period::Week, None);
    assert_eq!(
        (week.times.calls, week.first, week.last),
        (0, ago(7), ago(9))
    );
    let marked = told(&runs, "one", Period::Week, Some(ago(2)));
    assert_eq!(marked.first, ago(2));
    let registered = told(&runs, "new", Period::Change, None);
    assert_eq!((registered.times.calls, registered.first), (0, ago(9)));
}

#[test]
fn the_period_moves_neither_the_grade_nor_the_speed_that_explains_it() {
    let mut runs = hourly("one", 12);
    runs.push(call(1, Some("one"), Outcome::Ran));
    let month = told(&runs, "one", Period::Month, None);
    let week = told(&runs, "one", Period::Week, None);
    assert_eq!((week.times.calls, week.times.timed), (1, 1));
    assert!(week.score.as_ref().unwrap().grade.is_some());
    assert_eq!(week.score, month.score);
    assert!(week.times.slow_ms.is_some());
    assert_eq!(week.times.slow_ms, month.times.slow_ms);
}

#[test]
fn the_grade_before_stays_since_the_change_and_goes_with_a_mark_after_it() {
    let mut runs = hourly("old", 6);
    runs.extend(hourly("new", 3));
    let before = |mark| {
        let meter = told(&runs, "new", Period::Change, mark);
        meter.score.unwrap().before
    };
    let month = told(&runs, "new", Period::Month, None);
    assert!(before(None).is_some());
    assert_eq!(before(None), month.score.unwrap().before);
    assert_eq!(before(Some(ago(3))), None);
}

#[test]
fn a_mark_is_kept_moved_and_taken_away_for_its_hook_alone() {
    let cache = tempfile::tempdir().unwrap();
    let at = cache.path();
    mark(at, "guard.sh", true, ago(2)).unwrap();
    mark(at, "other.sh", true, ago(1)).unwrap();
    mark(at, "guard.sh", true, ago(0)).unwrap();
    let both = [("guard.sh", ago(0)), ("other.sh", ago(1))];
    assert_eq!(
        marks(at, now()),
        both.map(|(n, t)| (n.to_string(), t)).into()
    );
    mark(at, "guard.sh", false, now()).unwrap();
    assert_eq!(marks(at, now()), [("other.sh".to_string(), ago(1))].into());
}

#[test]
fn a_mark_older_than_the_calls_kept_or_ahead_of_the_clock_says_nothing() {
    let cache = tempfile::tempdir().unwrap();
    mark(cache.path(), "guard.sh", true, ago(31)).unwrap();
    assert_eq!(marks(cache.path(), now()), Marks::new());
    mark(cache.path(), "guard.sh", true, now()).unwrap();
    assert_eq!(marks(cache.path(), ago(1)), Marks::new());
}

#[test]
fn marks_that_cannot_be_read_count_every_call_and_can_be_written_again() {
    let cache = tempfile::tempdir().unwrap();
    mark(cache.path(), "guard.sh", true, now()).unwrap();
    std::fs::write(marks_file(cache.path()), "{").unwrap();
    assert_eq!(marks(cache.path(), now()), Marks::new());
    mark(cache.path(), "guard.sh", true, now()).unwrap();
    assert_eq!(marks(cache.path(), now()).len(), 1);
}

#[test]
fn marks_that_cannot_be_opened_are_not_written_over() {
    let cache = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(marks_file(cache.path())).unwrap();
    assert!(mark(cache.path(), "guard.sh", true, now()).is_err());
    assert!(marks_file(cache.path()).is_dir());
}

#[test]
fn a_call_kept_on_a_new_day_leaves_the_marks_and_the_calls_there() {
    let cache = tempfile::tempdir().unwrap();
    assert!(crate::hook_runs::kept(
        cache.path(),
        &call(2, None, Outcome::Ran)
    ));
    mark(cache.path(), "guard.sh", true, ago(1)).unwrap();
    assert!(crate::hook_runs::kept(
        cache.path(),
        &call(0, None, Outcome::Ran)
    ));
    assert_eq!(marks(cache.path(), now()).len(), 1);
    assert_eq!(crate::hook_runs::read(cache.path(), ago(9)).len(), 2);
}
