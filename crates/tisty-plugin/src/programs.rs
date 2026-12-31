/// What a program, a library of one or its installer is called on the systems Tisty runs on. A script in text is none of
/// them: it is served as words, and nothing of a package is ever run.
pub const ENDINGS: &[&str] = &[
    "apk",
    "appimage",
    "appx",
    "appxbundle",
    "com",
    "cpl",
    "deb",
    "dll",
    "dmg",
    "drv",
    "dylib",
    "exe",
    "flatpak",
    "jar",
    "msi",
    "msix",
    "msixbundle",
    "msp",
    "node",
    "ocx",
    "pkg",
    "rpm",
    "scr",
    "snap",
    "so",
    "sys",
];

/// How one begins, and within how many bytes it has a zero, for the one that begins with two plain letters.
pub const STARTS: &[(&[u8], usize)] = &[
    (b"MZ", 64),
    (b"\x7fELF", 0),
    (&[0xfe, 0xed, 0xfa, 0xce], 0),
    (&[0xfe, 0xed, 0xfa, 0xcf], 0),
    (&[0xce, 0xfa, 0xed, 0xfe], 0),
    (&[0xcf, 0xfa, 0xed, 0xfe], 0),
    (&[0xca, 0xfe, 0xba, 0xbe], 0),
    (&[0xca, 0xfe, 0xba, 0xbf], 0),
];

pub(crate) fn is_program(path: &str, bytes: &[u8]) -> bool {
    let named = path
        .rsplit_once('.')
        .is_some_and(|(_, ending)| ENDINGS.iter().any(|one| ending.eq_ignore_ascii_case(one)));
    named
        || STARTS.iter().any(|&(start, within)| {
            bytes.starts_with(start)
                && (within == 0 || bytes.iter().take(within).any(|&one| one == 0))
        })
}

#[cfg(test)]
#[path = "programs_test.rs"]
mod tests;
