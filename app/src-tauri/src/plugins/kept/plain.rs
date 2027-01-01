use tisty_core::api::syncing::agents::invisible;
use tisty_plugin::manifest::hidden_or_reordering;

// What hides or reorders itself, and what is no text, is spelled out, the mark that spells it too: a line never reads
// as another than the one written.
pub fn plain_to_see(bytes: &[u8]) -> Vec<u8> {
    let mut out = String::with_capacity(bytes.len());
    for piece in bytes.utf8_chunks() {
        let mut chars = piece.valid().chars().peekable();
        while let Some(c) = chars.next() {
            let ends_a_line = c == '\r' && chars.peek() == Some(&'\n');
            if matches!(c, '\n' | '\t') || ends_a_line || !unseen(c) {
                out.push(c);
            } else {
                out.push_str(&format!("⟨U+{:04X}⟩", u32::from(c)));
            }
        }
        for byte in piece.invalid() {
            out.push_str(&format!("⟨0x{byte:02X}⟩"));
        }
    }
    out.into_bytes()
}

fn unseen(c: char) -> bool {
    c == '⟨' || c.is_control() || invisible(c) || hidden_or_reordering(c) || drawn_as_nothing(c)
}

fn drawn_as_nothing(c: char) -> bool {
    matches!(c, '\u{17b4}'..='\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{fff0}'..='\u{fff8}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}')
}

/// Whether some line of it ends where no dialog would show it end.
pub fn ends_a_line_unseen(script: &str) -> bool {
    let bare = |(at, _): (usize, &str)| !script[at + 1..].starts_with('\n');
    script.match_indices('\r').any(bare)
        || script.contains(['\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'])
}

/// Whether Python would read it in another encoding than the one it is shown in, where a comment can hold code.
pub fn read_as_other_words(name: &str, script: &str) -> bool {
    let python = tisty_core::api::syncing::agents::extension(name) == Some("py");
    // As Python looks for it: only spaces and tabs may stand before the name, and one with no name is passed over.
    let named = |rest: &str| {
        let name = rest
            .strip_prefix([':', '='])?
            .trim_start_matches([' ', '\t']);
        let end = name.find(|c: char| !c.is_ascii_alphanumeric() && !"-_.".contains(c));
        let name = &name[..end.unwrap_or(name.len())];
        (!name.is_empty()).then(|| name.to_ascii_lowercase().replace('_', "-"))
    };
    let other = |line: &str| {
        let said = line.split_once('#').map_or("", |(_, said)| said);
        let mut after = said.match_indices("coding").map(|(at, _)| &said[at + 6..]);
        let name = after.find_map(named);
        name.is_some_and(|name| !matches!(&*name, "utf-8" | "utf8"))
    };
    python && script.lines().take(2).any(other)
}

#[cfg(test)]
#[path = "plain_test.rs"]
mod tests;
