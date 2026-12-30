use super::*;

fn pre(first: &str, last: &str) -> String {
    format!("{first}\n\n<pre>\na\n\n\n\nb\n</pre>\n\n{last}\n")
}

#[test]
fn blank_lines_nobody_touched_stay_wherever_they_are() {
    let whole = joined(
        &pre("intro", "tail"),
        &pre("mine", "tail"),
        &pre("intro", "theirs"),
    );
    assert_eq!(whole, Some(pre("mine", "theirs")));

    let deep = |first: &str, last: &str| {
        format!(
            "{first}\n\n    code\n\n\n    goes on\n\n````\n```\nx\n```\n\n\ny\n````\n\n\n{last}"
        )
    };
    let whole = joined(
        &deep("a", "z\n"),
        &deep("a a", "z\n"),
        &deep("a", "z z\n\n\n"),
    );
    assert_eq!(whole, Some(deep("a a", "z z\n\n\n")));
}

#[test]
fn blank_lines_only_one_touched_are_as_that_one_left_them() {
    let said = |gap: &str, last: &str| format!("<pre>\na{gap}b\n</pre>\n\n{last}\n");
    let (two, four) = ("\n\n\n", "\n\n\n\n\n");
    let mine = joined(&said(two, "z"), &said(four, "z"), &said(two, "theirs"));
    assert_eq!(mine, Some(said(four, "theirs")));
    let theirs = joined(&said(two, "z"), &said(two, "mine"), &said(four, "z"));
    assert_eq!(theirs, Some(said(four, "mine")));
}

#[test]
fn a_block_that_comes_beside_one_that_changes_goes_in() {
    let whole = joined(
        "one\n\ntwo\n\nthree\n",
        "one\n\nnew\n\ntwo\n\nthree\n",
        "one\n\n\n\ntwo!\n\nthree\n",
    );
    let whole = whole.unwrap();
    assert_eq!(
        crate::merge::blocks(&whole),
        ["one", "new", "two!", "three"],
        "{whole:?}"
    );
}

#[test]
fn lines_end_as_those_of_the_text_written_over() {
    let ends = |text: &str| text.replace('\n', "\r\n");
    let (base, mine) = (pre("intro", "tail"), pre("mine\nof two lines", "tail"));
    let there = ends(&pre("intro", "theirs"));
    let wanted = ends(&pre("mine\nof two lines", "theirs"));
    assert_eq!(joined(&base, &mine, &there), Some(wanted.clone()));
    assert_eq!(joined(&ends(&base), &mine, &there), Some(wanted));
    let flat = joined(&ends(&base), &ends(&mine), &pre("intro", "theirs"));
    assert_eq!(flat, Some(pre("mine\nof two lines", "theirs")));

    let both = "one\r\n\r\ntwo\n\nthree\r\n";
    let over = written_over(both, "one\n\ntwo\n\nmine\n");
    assert_eq!(over, "one\r\n\r\ntwo\n\nmine\r\n");
    let whole = joined(&both.replace("\r\n", "\n"), "one\n\ntwo\n\nmine\n", both);
    assert_eq!(whole.as_deref(), Some("one\r\n\r\ntwo\n\nmine\r\n"));
}

#[test]
fn the_properties_come_whole_from_who_changed_them() {
    let said = |tag: &str, gap: &str, word: &str| format!("---\ntag: {tag}\n---\n{gap}{word}\n");
    let whole = joined(
        &said("a", "\n\n", "one"),
        &said("a", "\n\n", "mine"),
        &said("b", "\n", "one"),
    );
    assert_eq!(whole, Some(said("b", "\n", "mine")));
    let whole = joined(
        &said("a", "\n\n", "one"),
        &said("b", "\n", "one"),
        &said("a", "\n\n", "theirs"),
    );
    assert_eq!(whole, Some(said("b", "\n", "theirs")));
    let torn = joined(
        &said("a", "", "one"),
        &said("b", "", "one"),
        &said("c", "", "one"),
    );
    assert_eq!(torn, None);
}

#[test]
fn a_mark_of_the_order_of_bytes_and_blanks_at_both_ends_stay() {
    let said = |first: &str, last: &str| format!("\u{feff}\n\n{first}\n \t\n{last}\n\n\n");
    let whole = joined(&said("a", "z"), &said("mine", "z"), &said("a", "theirs"));
    assert_eq!(whole, Some(said("mine", "theirs")));
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % sides
    }
}

const BLOCKS: [&str; 7] = [
    "a",
    "b\nc",
    "<pre>",
    "</pre>",
    "- one",
    "```\nx\n\n\ny\n```",
    "    code",
];
const GAPS: [&str; 5] = ["\n\n", "\n\n\n", "\n \n", "\n\n\n\n\n", "\n\t\n\n"];

/// Where each side changes other blocks, the whole is told in advance: every gap and every block of the rest as it was.
#[test]
fn whatever_the_text_only_what_changed_changes() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let mut joins = 0;
    for turn in 0..4000 {
        let many = 2 + dice.roll(8);
        let mut parts: Vec<(String, &str)> = (0..many)
            .map(|nth| {
                let block = BLOCKS[dice.roll(BLOCKS.len())];
                // Some say the same as others, which is where one is easily taken for another.
                let block = match dice.roll(3) {
                    0 => block.to_owned(),
                    _ => format!("{block} {nth}"),
                };
                (block, GAPS[dice.roll(GAPS.len())])
            })
            .collect();
        parts[many - 1].1 = ["", "\n", "\n\n\n"][dice.roll(3)];
        let who: Vec<usize> = (0..many).map(|_| dice.roll(3)).collect();
        let crlf = dice.roll(3) == 0;
        let text = |mine: bool, theirs: bool| {
            let all = parts.iter().zip(&who).enumerate().map(|(nth, (one, who))| {
                let word = match who {
                    1 if mine => format!("mine{nth} "),
                    2 if theirs => format!("theirs{nth} "),
                    _ => String::new(),
                };
                format!("{word}{}{}", one.0, one.1)
            });
            all.collect::<String>()
        };
        let ends = |text: String| match crlf {
            true => text.replace('\n', "\r\n"),
            false => text,
        };
        let (base, mine, there) = (
            text(false, false),
            text(true, false),
            ends(text(false, true)),
        );
        let whole = joined(&base, &mine, &there);
        assert_eq!(
            whole.is_some(),
            merged(&base, &mine, &there).is_some(),
            "{turn}: {base:?}"
        );
        if let Some(whole) = whole {
            assert_eq!(whole, ends(text(true, true)), "{turn}: {base:?}");
            joins += 1;
        }
    }
    assert!(joins > 2000, "only {joins} joined");
}
