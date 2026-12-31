use crate::mcp::documents::wrapped::room_for_a_notice;
use tisty_core::Paths;
use tisty_core::api::documents::beside::written_as_code;
use tisty_core::api::documents::docs;
use tisty_core::api::mcp::agent;

const NAMES_IN_A_WARNING: usize = 6;

const A_NAME_AT_MOST: usize = 40;

pub(super) fn warned(paths: &Paths, body: &str) -> Option<String> {
    let told = agent::secrets_in(body.as_bytes());
    if told.is_empty() {
        return None;
    }
    let lang = crate::i18n::Lang::detect(
        tisty_core::Config::load_or_init(paths)
            .ok()
            .and_then(|one| one.locale)
            .as_deref(),
    );
    let mut named: Vec<&str> = Vec::new();
    for one in told.iter().map(|one| one.named.as_str()) {
        let one = &one[..one.len().min(A_NAME_AT_MOST)];
        if !one.is_empty() && !named.contains(&one) {
            named.push(one);
        }
    }
    let over = named.len().saturating_sub(NAMES_IN_A_WARNING);
    named.truncate(NAMES_IN_A_WARNING);
    let what = match (named.is_empty(), over) {
        (true, _) => lang.get("secret-a-key").to_string(),
        (false, 0) => named.join(", "),
        (false, more) => format!("{} +{more}", named.join(", ")),
    };
    Some(format!(
        "> [!CAUTION]\n> {}",
        lang.fill("secret-warning", &[("what", &what)])
    ))
}

pub(super) fn warned_into(before: &str, body: &str, notice: &str) -> Option<String> {
    if already_warned(before) || already_warned(body) {
        return None;
    }
    let whole = format!("{before}{body}");
    let code = written_as_code(&whole);
    let inside = |at: usize| code.get(before.len() + at).copied().unwrap_or(false);

    let at = room_for_a_notice(body);
    let at = match inside(at) {
        false => at,
        true => body.len(),
    };
    if inside(at) || inside(at.saturating_sub(1)) {
        return None;
    }
    let made = put_in(body, at, notice);
    let made = match docs::titled(&made) == docs::titled(body) {
        true => made,
        false => put_in(body, body.len(), notice),
    };
    docs::speaks(&made).is_ok().then_some(made)
}

fn already_warned(body: &str) -> bool {
    body.lines().any(|one| {
        one.trim_start()
            .trim_start_matches('>')
            .trim_start()
            .starts_with("[!CAUTION]")
    })
}

fn put_in(body: &str, at: usize, notice: &str) -> String {
    let (head, tail) = body.split_at(at);
    let head = head.trim_end_matches('\n');
    let tail = tail.trim_start_matches('\n');
    match (head.is_empty(), tail.is_empty()) {
        (true, true) => notice.to_string(),
        (true, false) => format!("{notice}\n\n{tail}"),
        (false, true) => format!("{head}\n\n{notice}\n"),
        (false, false) => format!("{head}\n\n{notice}\n\n{tail}"),
    }
}
