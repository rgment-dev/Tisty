use proptest::prelude::*;

use super::*;
use crate::agent::{a_secret_of_a_source, holds_a_secret};

const KEY: &str = "Abc123XyZ987qRs456TuVwX789yZ";

// The filter as it was when it read only what follows the last address opened: what it did for a link with no key left
// in it is what is kept already on every computer.
mod before {
    use super::super::{cut, kept_params, routed, secret_named};

    pub fn names_someone(url: &str) -> bool {
        let before_host = url.split_once("://").is_some_and(|(_, rest)| {
            let rest = rest.split(['?', '#']).next().unwrap_or_default();
            rest.split('/').next().unwrap_or_default().contains('@')
        });
        let (_, query, fragment) = cut(url);
        let parts = [query, fragment].into_iter().flatten();
        before_host
            || parts
                .into_iter()
                .any(|part| part.split('&').any(secret_named))
    }

    pub fn without_someone(url: &str) -> String {
        if !names_someone(url) {
            return url.to_string();
        }
        let (scheme, rest) = url.split_once("://").unwrap();
        let ends = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, after) = rest.split_at(ends);
        let host = authority
            .rsplit_once('@')
            .map_or(authority, |(_, host)| host);
        let (path, query, fragment) = cut(after);
        let mut out = format!("{scheme}://{host}{path}");
        for (mark, part) in [('?', query), ('#', fragment)] {
            if let Some(kept) = part.map(kept_params).filter(|one| !one.is_empty()) {
                out.push(mark);
                out.push_str(&kept);
            }
        }
        out
    }

    pub fn without_params(url: &str, drop: impl Fn(&str) -> bool) -> String {
        let (path, query, fragment) = cut(url);
        let mut out = path.to_string();
        let mut any = false;
        for (mark, part) in [('?', query), ('#', fragment)] {
            let Some(part) = part else {
                continue;
            };
            let (route, params) = routed(part);
            any |= params.split('&').any(&drop);
            let kept: Vec<&str> = params.split('&').filter(|one| !drop(one)).collect();
            if !route.is_empty() || !kept.is_empty() {
                out.push(mark);
                out.push_str(route);
                out.push_str(&kept.join("&"));
            }
        }
        if any { out } else { url.to_string() }
    }

    pub fn secret_params(url: &str) -> Vec<&str> {
        let (_, query, fragment) = cut(url);
        [query, fragment]
            .into_iter()
            .flatten()
            .flat_map(|part| routed(part).1.split('&'))
            .filter(|one| secret_named(one))
            .collect()
    }
}

fn a_link(pieces: &'static [&'static str]) -> impl Strategy<Value = String> {
    let host = prop_oneof![
        Just("https://e.com/a"),
        Just("https://e.com"),
        Just("https://github.com/o/r/pull/5"),
        Just("https://ana@e.com/ñ"),
    ];
    let mark = prop_oneof![3 => Just("&"), 2 => Just("?"), 1 => Just("#")];
    let piece = (mark, proptest::sample::select(pieces));
    (host, proptest::collection::vec(piece, 0..7)).prop_map(|(host, all)| {
        let mut out = host.to_owned();
        for (at, (mark, piece)) in all.into_iter().enumerate() {
            out.push_str(if at == 0 && mark == "&" { "?" } else { mark });
            out.push_str(piece);
        }
        out
    })
}

const HARMLESS: &[&str] = &[
    "",
    "tab=1",
    "q=rust%20ñ",
    "next=/home",
    "next=https://e.com/b",
    "utm_source=mail",
    "code=200",
    "key=name",
    "session=fall",
    "token",
    "token_type=bearer",
    "page2",
    "V2",
    "token=$TOKEN",
    "token_url=https://id2.e.com/T",
    "token_url=https%3A%2F%2Fid.e.com%2Ft",
    "/settings",
    "!route",
    "a=b=c",
    "monkey=1",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    #[test]
    fn a_link_with_no_key_is_treated_as_it_always_was(link in a_link(HARMLESS)) {
        let tracking = |one: &str| one.starts_with("utm_");
        let source = |one: &str| tracking(one) || a_secret_of_a_source(one);
        prop_assert_eq!(names_someone(&link), before::names_someone(&link));
        prop_assert_eq!(without_someone(&link), before::without_someone(&link));
        prop_assert_eq!(without_params(&link, tracking), before::without_params(&link, tracking));
        prop_assert_eq!(without_params(&link, source), before::without_params(&link, source));
        prop_assert_eq!(
            without_params(&link, holds_a_secret),
            before::without_params(&link, holds_a_secret)
        );
        let names = |all: Vec<&str>| {
            all.into_iter().filter(|one| holds_a_secret(one) || a_secret_of_a_source(one)).count()
        };
        prop_assert_eq!(names(secret_params(&link)), names(before::secret_params(&link)));
    }

    #[test]
    fn a_key_is_told_and_goes_whole_wherever_it_is(
        start in a_link(HARMLESS),
        mark in proptest::sample::select(&["&", "?", "#"][..]),
        name in proptest::sample::select(&["token", "access_token", "password", "session", "api_key"][..]),
        rest in proptest::collection::vec(
            (proptest::sample::select(&["&", "?", "#"][..]), proptest::sample::select(HARMLESS)),
            0..4,
        ),
    ) {
        let mark = if start.contains(['?', '#']) || mark != "&" { mark } else { "?" };
        let mut link = format!("{start}{mark}{name}={KEY}");
        for (mark, piece) in rest {
            link.push_str(mark);
            link.push_str(piece);
        }
        let told = |all: Vec<&str>| all.into_iter().any(holds_a_secret);
        prop_assert!(told(secret_params(&link)), "{}", link);
        prop_assert!(names_someone(&link), "{}", link);
        prop_assert!(!keepable(&link), "{}", link);
        let source = |one: &str| one.starts_with("utm_") || a_secret_of_a_source(one);
        prop_assert_eq!(
            without_params(&before::without_params(&link, source), source),
            without_params(&link, source),
            "a source kept before still answers for its page"
        );
        let clean = without_params(&link, holds_a_secret);
        prop_assert!(!clean.contains(KEY), "{} from {}", clean, link);
        let clean = without_someone(&link);
        prop_assert!(!clean.contains(KEY), "{} from {}", clean, link);
        prop_assert!(!names_someone(&clean), "{} from {}", clean, link);
    }
}

#[test]
fn what_is_beside_a_key_stays_where_it_was() {
    for (link, clean) in [
        ("?token=KEY&next=/home?tab=1", "?next=/home?tab=1"),
        ("?a=1&token=KEY&next=/home?tab=1", "?a=1&next=/home?tab=1"),
        ("?next=/home?tab=1&token=KEY#top", "?next=/home?tab=1#top"),
        ("?auth=/login?token=KEY", "?auth=/login?"),
        ("?password=KEY?Xy9&tab=1", "?tab=1"),
        ("#access_token=KEY&state=/home?tab=1", "#state=/home?tab=1"),
        ("#/callback?x=1#access_token=KEY", "#/callback?x=1"),
        ("#/a?token=KEY", "#/a?"),
        ("?token=KEY#/a?b=1", "#/a?b=1"),
    ] {
        let link = format!("https://e.com/a{}", link.replace("KEY", KEY));
        assert_eq!(
            without_params(&link, holds_a_secret),
            format!("https://e.com/a{clean}"),
            "{link}"
        );
    }
}

#[test]
fn a_secret_name_with_no_secret_inside_another_address_changes_nothing() {
    for link in [
        "https://e.com/a?next=/cb?token_url=https://id2.e.com/T",
        "https://e.com/a?next=/cb?token_url=https%3A%2F%2Fid.e.com%2Ft",
        "https://e.com/a?next=/cb?token_url=https%253A%252F%252Fid2.e.com%252FT",
        "https://e.com/login?next=/oauth?token_type=bearer",
        "https://e.com/login?next=/reset?token=$TOKEN",
        "https://e.com/a?next=/oauth?token_type=bearer?page2",
    ] {
        assert!(keepable(link), "{link}");
        assert_eq!(without_someone(link), link);
    }
}

#[test]
fn a_link_cleaned_twice_is_the_one_cleaned_once() {
    let drop = |one: &str| one.starts_with("utm_") || a_secret_of_a_source(one);
    let link = format!("https://e.com/setup?utm_source=mail&token={KEY}?v=2&tab=1");
    let once = without_params(&link, drop);
    assert_eq!(once, "https://e.com/setup?tab=1");
    assert_eq!(without_params(&once, drop), once);
    let kept = "https://e.com/setup?utm_source=mail&token_url=https://id.e.com/t?v=2&tab=1";
    assert_eq!(
        without_params(kept, drop),
        before::without_params(kept, drop)
    );
}

#[test]
fn an_address_that_carries_a_key_goes_whole() {
    for inside in [
        "https://hooks.slack.com/services/T0/B0/Abc123XyZ987",
        &format!("https%3A%2F%2Fid.e.com%2Ft%3Ftoken%3D{KEY}"),
        &format!("https://ana:{KEY}@e.com"),
        &format!("https://ghp_{KEY}@github.com/o/r"),
        &format!("https://ghp_{KEY}:x-oauth-basic@github.com/o/r"),
        &format!("https://{KEY}:@e.com/T"),
        &format!("https%3A%2F%2F{KEY}%40e.com"),
        &format!("https://e.com/T1/ghp_{KEY}"),
        "https%3A%2F%2Fe.com%2Fx%3Fpassword%3DAbc123%2520Xyz987",
        "https%3A%2F%2Fe.com%2Fx%3Fpassword%3DAb1%2526Xyz98765",
        "https%3A%2F%2Fe.com%2Fx%3Fpassword%3DAb1%2523Xyz98765",
        &format!("https%253A%252F%252Fe.com%252Ft%253Ftoken%253D{KEY}"),
    ] {
        let link = format!("https://e.com/a?next=/cb?token_url={inside}");
        assert_eq!(without_someone(&link), "https://e.com/a?next=/cb", "{link}");
    }
}

#[test]
fn a_long_text_made_to_be_slow_is_read_once() {
    let many = 20_000;
    let link = format!(
        "https://e.com/a?a?b=1{}",
        format!("&b=1?token={KEY}").repeat(many)
    );
    let asked = std::cell::Cell::new(0);
    let clean = without_params(&link, |one| {
        asked.set(asked.get() + 1);
        holds_a_secret(one)
    });
    assert_eq!(
        clean,
        format!("https://e.com/a?a?b=1{}", "&b=1".repeat(many))
    );
    assert!(asked.get() <= 8 * many, "{}", asked.get());
}

#[test]
fn addresses_one_inside_another_have_a_floor() {
    let mut inside = format!("token={KEY}");
    for _ in 0..12 {
        inside = format!("jwt=a://E1?{inside}")
            .replace('%', "%25")
            .replace('?', "%3F");
    }
    assert_eq!(
        without_someone(&format!("https://e.com/a?b=/c?{inside}")),
        "https://e.com/a?b=/c"
    );
}
