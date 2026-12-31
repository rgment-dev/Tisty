pub(in crate::mcp) fn room_for_a_notice(body: &str) -> usize {
    let bom = body.len() - body.trim_start_matches('\u{feff}').len();
    let mut walk = bom;
    let mut started = false;
    for line in body[bom..].split_inclusive('\n') {
        let flat = line.trim();
        match (started, flat.is_empty()) {
            (false, true) => walk += line.len(),
            (false, false) if flat.starts_with('#') => return walk + line.len(),
            (false, false) => {
                started = true;
                walk += line.len();
            }
            (true, true) => return walk,
            (true, false) => walk += line.len(),
        }
    }
    body.len()
}

const WRAPPED: &str = " What came in reads as though it was wrapped to a fixed width. Tisty \
keeps one paragraph on one line, and every break inside one is kept as a break the person has to \
take out by hand. Send each paragraph on a single line.";

/// Three prose lines in a row, all about the width a formatter would pick, and none of them a
/// list, a heading, a table, a quote or code. Warned about rather than joined up: which breaks
/// were meant is not something this can know.
pub(in crate::mcp) fn looks_wrapped(body: &str) -> bool {
    let mut run = 0usize;
    let mut fenced = false;
    for line in body.lines() {
        let bare = line.trim_start();
        if bare.starts_with("```") || bare.starts_with("~~~") {
            fenced = !fenced;
            run = 0;
            continue;
        }
        let prose = !fenced
            && !bare.is_empty()
            && !bare.starts_with(['#', '|', '>', '-', '*', '+'])
            && !line.starts_with("    ")
            && !bare.chars().next().is_some_and(|one| one.is_ascii_digit());
        run = match prose && (55..=90).contains(&line.chars().count()) {
            true => run + 1,
            false => 0,
        };
        if run >= 3 {
            return true;
        }
    }
    false
}

pub(in crate::mcp) fn wrapped(body: &str) -> &'static str {
    match looks_wrapped(body) {
        true => WRAPPED,
        false => "",
    }
}
