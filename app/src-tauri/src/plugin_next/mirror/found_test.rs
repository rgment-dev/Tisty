use super::*;

#[test]
fn a_name_says_whether_it_is_looked_at() {
    for name in [
        "One.md",
        "a.b.json",
        "LICENSE",
        "año.txt",
        "x.unknown",
        "Dockerfile",
    ] {
        assert!(counts(name) && worded(name), "{name}");
    }
    for name in [
        ".env",
        ".git",
        "~$One.docx",
        "One.md~",
        "One.md.TMP",
        "a.part",
        " a.md",
        "a\u{7}.md",
    ] {
        assert!(!counts(name), "{name:?}");
    }
    for name in ["a.png", "a.PDF", "a.zip", "a.docx", "a.mp4", "a.sqlite.gz"] {
        assert!(!worded(name), "{name}");
    }
}
