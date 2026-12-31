//! What a page or a drawing would run, read from every place a tag could begin: a comment, a style or a quote hides
//! some of them from one reader and not from another, so none of it is trusted to hide them.

use std::borrow::Cow;

const RUN: &[&str] = &[
    "script",
    "handler",
    "listener",
    "iframe",
    "frame",
    "fencedframe",
    "portal",
    "object",
    "embed",
    "applet",
];
const PLAIN: &[&str] = &["once", "one", "ongoing", "online", "only"];
/// What a declaration could add to a document once it is read.
const DECLARES: &[&str] = &["<!entity", "<!attlist", "<?xml-stylesheet"];
const LEADS: &[&str] = &[
    "href",
    "src",
    "action",
    "formaction",
    "data",
    "to",
    "from",
    "by",
    "values",
    "target",
];
/// What a page brings by itself as it opens.
const BRINGS: &[&str] = &["src", "poster", "background"];
/// Several, one for each size. A page may ask for one before it knows that it may not.
const BRINGS_SEVERAL: &[&str] = &["srcset", "imagesrcset"];
const BRINGS_BY_LINK: &[&str] = &["image", "feimage", "use"];
/// What a page only says of itself with a link. A browser may ask ahead for the next page and the one before.
const TELLS: &[&str] = &[
    "canonical",
    "alternate",
    "author",
    "license",
    "help",
    "bookmark",
    "tag",
    "me",
];
const SHOWN: &[&str] = &["http://www.w3.org/1999/xhtml", "http://www.w3.org/2000/svg"];
const SCHEMES: &[&str] = &["javascript:", "vbscript:"];
const REACHES_AHEAD: &[&str] = &["fetch", "connect", "load", "render", "import"];
/// How many times over a text is read before it is taken for one made to keep its reader busy.
const TIMES: usize = 8;
const READ_ANYWAY: usize = 64 * 1024;

#[derive(Debug, Default)]
pub(super) struct Tag<'a> {
    pub name: &'a str,
    pub attributes: Vec<(&'a str, &'a str)>,
    whole: bool,
}

impl<'a> Tag<'a> {
    pub fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    pub fn said(&self, attribute: &str) -> Option<Cow<'a, str>> {
        self.attributes
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(attribute))
            .map(|(_, value)| decoded(value))
    }

    fn runs(&self) -> bool {
        RUN.iter().any(|one| self.is(one))
            || self
                .attributes
                .iter()
                .any(|(name, value)| handles(name) || (leads(name) && calls(value)))
            || (self.is("meta") && self.says("http-equiv", &["refresh"]))
            || (self.is("link") && self.says("rel", REACHES_AHEAD))
    }

    fn brings(&self) -> Option<Cow<'a, str>> {
        let by_link = BRINGS_BY_LINK.iter().any(|one| self.is(one))
            || (self.is("link") && self.says("rel", &["stylesheet", "icon"]));
        let named = |name: &str, all: &[&str]| all.iter().any(|one| name.eq_ignore_ascii_case(one));
        self.attributes.iter().find_map(|(name, value)| {
            let value = decoded(value);
            let to = value.trim();
            let inside = if named(name, BRINGS_SEVERAL) {
                are_inside(to)
            } else if named(name, BRINGS) || (by_link && named(name, &["href"])) {
                is_inside(to)
            } else if self.is("link") && named(name, &["href"]) {
                self.only_tells() || is_inside(to) || is_near(to)
            } else {
                true
            };
            (!inside).then(|| Cow::Owned(to.to_owned()))
        })
    }

    fn only_tells(&self) -> bool {
        self.said("rel").is_some_and(|rel| {
            let rel = rel.to_ascii_lowercase();
            !rel.trim().is_empty() && rel.split_whitespace().all(|one| TELLS.contains(&one))
        })
    }

    fn says(&self, attribute: &str, words: &[&str]) -> bool {
        self.said(attribute).is_some_and(|value| {
            let value = value.to_ascii_lowercase();
            words.iter().any(|one| value.contains(one))
        })
    }
}

/// Goes through every tag `text` could hold, until one is `found`. True too when it takes too long to say.
pub(super) fn any(text: &str, mut found: impl FnMut(&Tag<'_>) -> bool) -> bool {
    let mut left = text.len() * TIMES + READ_ANYWAY;
    let mut at = 0;
    while let Some(next) = text[at..].find('<') {
        at += next;
        let (tag, read) = tag(&text[at..]);
        if read > left || tag.is_some_and(|one| found(&one)) {
            return true;
        }
        left -= read;
        at += 1;
    }
    false
}

pub(super) fn runs(text: &str) -> bool {
    let declares = text.match_indices("<!").chain(text.match_indices("<?"));
    declares
        .map(|(at, _)| &text.as_bytes()[at..])
        .any(|rest| DECLARES.iter().any(|one| starts(rest, one)))
        || any(text, |tag| tag.runs())
}

/// The first thing it would bring from outside itself.
pub(super) fn brings(text: &str) -> Option<String> {
    let mut brought = None;
    any(text, |tag| {
        brought = tag.brings().map(Cow::into_owned);
        brought.is_some()
    });
    brought
}

fn is_inside(to: &str) -> bool {
    to.is_empty() || to.starts_with('#') || starts(to.as_bytes(), "data:")
}

/// Whether each address of a list by size is inside: what is not the size of one has to be one.
fn are_inside(all: &str) -> bool {
    all.split_whitespace()
        .map(|one| one.trim_start_matches(','))
        .all(|one| is_a_size(one.trim_end_matches(',')) || starts(one.as_bytes(), "data:"))
}

fn is_a_size(said: &str) -> bool {
    said.is_empty()
        || said
            .strip_suffix(['w', 'x', 'h'])
            .is_some_and(|one| one.parse::<f64>().is_ok())
}

/// Whether an address says no other place than where the page is. One with a letter by a name not known here is not told.
fn is_near(to: &str) -> bool {
    const HERE: &str = "here.invalid";
    let Ok(base) = url::Url::parse(&format!("https://{HERE}/")) else {
        return false;
    };
    let plain: String = to.chars().filter(|one| !one.is_control()).collect();
    !plain.contains('&')
        && url::Url::parse(&plain) == Err(url::ParseError::RelativeUrlWithoutBase)
        && base
            .join(&plain)
            .is_ok_and(|one| one.host_str() == Some(HERE))
}

/// Whether a page or a style says that its letters are not the ones Tisty reads it with.
pub(super) fn is_in_other_letters(text: &str) -> bool {
    let known = |said: &str| {
        let said = said.trim_matches(|one: char| one.is_whitespace() || "\"'=;".contains(one));
        said.get(..5)
            .is_some_and(|one| one.eq_ignore_ascii_case("utf-8"))
            || said.eq_ignore_ascii_case("utf8")
    };
    let other = |said: &str| {
        let said = said.to_ascii_lowercase();
        said.split_once("charset")
            .is_some_and(|(_, rest)| !known(rest))
    };
    let begins = text.trim_start_matches('\u{feff}');
    if starts(begins.as_bytes(), "@charset") {
        return !known(
            begins["@charset".len()..]
                .split(';')
                .next()
                .unwrap_or_default(),
        );
    }
    any(text, |tag| {
        tag.is("meta")
            && (tag.said("charset").is_some_and(|said| !known(&said))
                || (tag.said("http-equiv").is_some()
                    && tag.said("content").is_some_and(|said| other(&said))))
    })
}

/// Whether some data holds what a page shows.
pub(super) fn is_shown(text: &str) -> bool {
    any(text, |tag| {
        let mut said = tag.attributes.iter().map(|(_, value)| decoded(value));
        said.any(|one| SHOWN.contains(&one.trim()))
    })
}

/// The name of the one element that holds all the others, when each one that opens is closed in its turn.
pub(super) fn root(text: &str) -> Option<&str> {
    let mut open: Vec<&str> = Vec::new();
    let mut root = None;
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        if open.is_empty() && !blank(&rest[..at]) {
            return None;
        }
        rest = &rest[at..];
        let unread = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")]
            .into_iter()
            .find(|(opens, _)| rest.starts_with(opens));
        if let Some((opens, shuts)) = unread {
            rest = rest[opens.len()..].split_once(shuts)?.1;
            continue;
        }
        if let Some(name) = rest.strip_prefix("</") {
            let (name, after) = name.split_once('>')?;
            if open.pop()? != local(name.trim_end()) {
                return None;
            }
            rest = after;
            continue;
        }
        let (Some(tag), read) = tag(rest) else {
            return None;
        };
        if open.is_empty() && root.replace(tag.name).is_some() {
            return None;
        }
        if !tag.whole {
            open.push(tag.name);
        }
        rest = &rest[read..];
    }
    (open.is_empty() && blank(rest)).then_some(root)?
}

fn blank(text: &str) -> bool {
    text.trim_start_matches('\u{feff}').trim().is_empty()
}

fn starts(text: &[u8], with: &str) -> bool {
    text.get(..with.len())
        .is_some_and(|one| one.eq_ignore_ascii_case(with.as_bytes()))
}

fn local(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, name)| name)
}

/// A tag as it is read when one begins here, and how much of the text that took.
fn tag(text: &str) -> (Option<Tag<'_>>, usize) {
    let bytes = text.as_bytes();
    let until = |from: usize, ends: &dyn Fn(u8) -> bool| {
        let rest = bytes.get(from..).unwrap_or_default();
        from + rest.iter().position(|one| ends(*one)).unwrap_or(rest.len())
    };
    let space = |one: u8| one.is_ascii_whitespace();
    let mut at = until(1, &|one| space(one) || matches!(one, b'/' | b'>'));
    if at == 1 || matches!(bytes.get(1), Some(b'!' | b'?')) {
        return (None, at);
    }
    let mut tag = Tag {
        name: local(&text[1..at]),
        ..Tag::default()
    };
    loop {
        at = until(at, &|one| !space(one) && one != b'/');
        match bytes.get(at) {
            None => return (None, at),
            Some(b'>') => {
                tag.whole = bytes[at - 1] == b'/';
                return (Some(tag), at + 1);
            }
            Some(_) => {}
        }
        // The first letter is the name's whatever it is, an equals sign too.
        let named = until(at + 1, &|one| {
            space(one) || matches!(one, b'/' | b'>' | b'=')
        });
        let Some(name) = text.get(at..named) else {
            return (None, named);
        };
        let equals = until(named, &|one| !space(one));
        if bytes.get(equals) != Some(&b'=') {
            tag.attributes.push((local(name), ""));
            at = named;
            continue;
        }
        let from = until(equals + 1, &|one| !space(one));
        let (from, to, after) = match bytes.get(from) {
            Some(&quote @ (b'"' | b'\'')) => {
                let to = until(from + 1, &|one| one == quote);
                (from + 1, to, to + 1)
            }
            _ => {
                let to = until(from, &|one| space(one) || one == b'>');
                (from, to, to)
            }
        };
        let Some(value) = text.get(from..to) else {
            return (None, to);
        };
        tag.attributes.push((local(name), value));
        at = after;
    }
}

// Any name it could answer to, those a later page brings too, but for a few words that data says of itself.
fn handles(name: &str) -> bool {
    starts(name.as_bytes(), "on")
        && name.len() > 2
        && !PLAIN.iter().any(|one| name.eq_ignore_ascii_case(one))
}

fn leads(name: &str) -> bool {
    let ends_in_url = name
        .len()
        .checked_sub(3)
        .is_some_and(|at| name.as_bytes()[at..].eq_ignore_ascii_case(b"url"));
    ends_in_url || LEADS.iter().any(|one| name.eq_ignore_ascii_case(one))
}

// Spaces and line ends inside a scheme are skipped by who follows it.
fn calls(value: &str) -> bool {
    decoded(value).split(';').any(|one| {
        let plain: String = one
            .chars()
            .filter(|c| !c.is_whitespace() && !c.is_control())
            .take(16)
            .collect::<String>()
            .to_ascii_lowercase();
        SCHEMES.iter().any(|scheme| plain.starts_with(scheme))
    })
}

fn decoded(value: &str) -> Cow<'_, str> {
    if !value.contains('&') {
        return Cow::Borrowed(value);
    }
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let (said, after) = reference(rest).unwrap_or(('&', &rest[1..]));
        out.push(said);
        rest = after;
    }
    out.push_str(rest);
    Cow::Owned(out)
}

// The numbers, which a page reads with no semicolon after them, and the names that could spell a scheme.
fn reference(text: &str) -> Option<(char, &str)> {
    const NAMED: &[(&str, char)] = &[
        ("&colon;", ':'),
        ("&Tab;", '\t'),
        ("&NewLine;", '\n'),
        ("&amp;", '&'),
        ("&semi;", ';'),
    ];
    if let Some((name, said)) = NAMED.iter().find(|(name, _)| text.starts_with(name)) {
        return Some((*said, &text[name.len()..]));
    }
    let digits = text.strip_prefix("&#")?;
    let (digits, base) = match digits.strip_prefix(['x', 'X']) {
        Some(digits) => (digits, 16),
        None => (digits, 10),
    };
    let ends = digits
        .find(|one: char| !one.is_digit(base))
        .unwrap_or(digits.len());
    let said = char::from_u32(u32::from_str_radix(&digits[..ends], base).ok()?)?;
    let after = &digits[ends..];
    Some((said, after.strip_prefix(';').unwrap_or(after)))
}
