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

#[cfg(test)]
#[path = "plain_test.rs"]
mod tests;
