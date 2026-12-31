use serde_json::json;

use super::*;
use crate::calls::contract::{Described, Example, Text, Who};
use crate::calls::{Answer, Refused};

const DOC: &str = "4nnctnme-0354";
const FOLDER: &str = "01JH2ZB7E5T8QH3MWK6XVN4D0R";
const PRINT: &str = "5f2c1b7a9d3e4f60a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718";

fn card() -> DocCard {
    DocCard {
        id: DOC.to_owned(),
        title: Some("Trip to Valdivia".to_owned()),
        folder: None,
        page_of: None,
        kind: "doc".to_owned(),
        tags: vec!["travel".to_owned()],
        language: Some("en".to_owned()),
        created_at: Some("2026-12-01T12:00:00Z".to_owned()),
        changed_at: Some("2026-12-21T18:08:00Z".to_owned()),
        locked: false,
        archived: false,
        flagged: false,
    }
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
fn listed(card: DocCard) -> Listed<DocCard> {
    Listed::whole(vec![card])
}

#[cfg(tisty_flag = "plugin_api_next")]
fn listed(card: DocCard) -> DocsListed {
    DocsListed {
        items: vec![DocListed {
            card,
            above: None,
            position: 0,
            fields: None,
            words_fields: None,
        }],
        next: None,
        apart: Vec::new(),
    }
}

impl DocCard {
    pub(crate) fn example() -> Self {
        card()
    }
}

fn written() -> DocWritten {
    DocWritten {
        id: DOC.to_owned(),
        print: PRINT.to_owned(),
        #[cfg(tisty_flag = "plugin_api_next")]
        entry: None,
    }
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
fn agreed() -> DocWritten {
    written()
}

#[cfg(tisty_flag = "plugin_api_next")]
fn agreed() -> DocAgreed {
    DocAgreed {
        answer: crate::calls::things::Outcome::Done,
        id: DOC.to_owned(),
        print: PRINT.to_owned(),
        things: Vec::new(),
        entry: None,
        review: None,
    }
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
macro_rules! asks {
    ($said:literal, $_next:literal) => {
        $said
    };
}
#[cfg(tisty_flag = "plugin_api_next")]
macro_rules! asks {
    ($said:literal, $next:literal) => {
        concat!($said, $next)
    };
}

macro_rules! lists {
    () => {
        "A day in the diary, a note in the sheet of ideas or in a document seen as notes, and in any other what goes from a heading to the next one. The title and the fields at the top are left out. Up to 200 at a time, in the order of the document, and an answer always holds one at least. A locked or archived document is read only with docs.locked."
    };
}
#[cfg(not(tisty_flag = "plugin_api_next"))]
const LISTS: &str = lists!();
#[cfg(tisty_flag = "plugin_api_next")]
const LISTS: &str = concat!(
    lists!(),
    " To a plugin made for 1.1 each entry and each piece comes with an id that lasts and a print of its own, and the title of a note comes apart from its words."
);

macro_rules! draws {
    () => {
        "HTML ready to put on the page, to be seen with words.css of the sdk: its pictures from an address of the plugin that Tisty serves as the page shows each, its formulas as MathML and its diagrams drawn, in the light or dark Tisty wears now. Up to 20 entries and 8 million characters at a time, and next brings what did not fit or was not ready in time. A task or a document it cites shows the words written in the document. A sound and a film play in place or are a card that opens them, by the computer, and a page never counts on which element brings them. Put it on the page as it comes: with its elements or their attributes taken out or changed, a sound, a film or the preview of a link may stop working. Only loading may be changed, in a picture, to bring it before it is seen. Each address lasts until the plugin closes. A page shows or plays what is there and learns how large and how long it is, but may not read its bytes. A file on a line of its own is a card, and so is a picture only the cloud holds. In a sentence they are links, and so is a picture from the internet: nothing is asked of it. A link to another document also carries data-glance: kept as it is, Tisty shows a preview of that document when the person rests the pointer on the link, and the page is told nothing of it. A widget is a card too. docs.openLink opens what a card stands for. A note among the words of a day keeps its paper, its color, its tilt and its pin or tape. The headings are left out: docs.listEntries says them. Takes no words of the plugin, only entries."
    };
}
#[cfg(not(tisty_flag = "plugin_api_next"))]
const DRAWS: &str = draws!();
#[cfg(tisty_flag = "plugin_api_next")]
const DRAWS: &str = concat!(
    draws!(),
    " Entries go by the ids docs.listEntries gives, and with no print they are drawn as they are now. htmlCharacters counts the characters of the HTML before its diagrams are drawn, so what arrives may be longer, and the first item comes whole even when it alone passes it."
);

#[cfg(not(tisty_flag = "plugin_api_next"))]
const ADDS: &str = "Under today for a type written by days, or one more for a type written by entries. It is the person's own word when they pressed or typed in the sheet of the plugin they chose for that type right before, once for each write, or when its words are the ones they wrote in the quick capture; otherwise it is the plugin's, and in the diary its words go under the minute and the plugin's name. An idea or a note holds up to 140 characters.";
#[cfg(tisty_flag = "plugin_api_next")]
const ADDS: &str = "Under today for a type written by days, or one more for a type written by entries. It is the person's own word when they pressed or typed in the sheet of the plugin they chose for that type right before, once for each write, or when its words are the ones they wrote in the quick capture. In a document that is there already, it is only while that sheet shows that very document. Otherwise it is the plugin's, and in a type written by days its words go under the minute and the plugin's name. A note under a day holds up to 140 characters, and an entry as many as its type takes. With doc in place of kind, it goes in any document docs.listEntries reads: a note where the document is seen as notes, and a section anywhere else. A document written by days takes its entries by kind. No byte of the others changes, and the answer names the new one by an id that lasts.";

macro_rules! moves {
    () => {
        "It is written there first and taken off here next, so it may be in both places, never in none: removed says which. A task also needs tasks.write, and is the person's. It is the person's own word on the terms docs.addEntry says. In a task, its words are read as Tisty reads the ones a person captures: a date, a tag or the name of a list there is becomes the task's."
    };
}
#[cfg(not(tisty_flag = "plugin_api_next"))]
const MOVES: &str = moves!();
#[cfg(tisty_flag = "plugin_api_next")]
const MOVES: &str = concat!(
    moves!(),
    " With no kind it stays in its document and goes before another, and no byte of the others changes: a section goes with the ones under it, a note goes among the notes or between the entries it can be in, and a day stays by its date."
);

macro_rules! updates {
    () => {
        "In any document docs.listEntries reads, the diary too. A whole entry keeps its heading and its notes, which go after the words; the words of others in it go with the ones it had. A note keeps its day, its colour and its side. Once for each click or key in the sheet of the plugin, within a second. Tisty keeps what the document said before in its history. It is the person's own word on the terms docs.addEntry says."
    };
}
#[cfg(not(tisty_flag = "plugin_api_next"))]
const UPDATES: &str = updates!();
#[cfg(tisty_flag = "plugin_api_next")]
const UPDATES: &str = concat!(
    updates!(),
    " Its words, its colour and its mark change apart: what is left out stays, and no other byte of the document changes. In a plugin made for 1.1 a note keeps its title too, and only a type no plugin rewrites whole asks for the click or the key."
);

macro_rules! deletes {
    () => {
        "Tisty shows the person the lines that would go, and only their yes takes them out. A whole entry goes with its heading, and a day with the last of its pieces, unless keepNotes leaves its notes. Once for a click or a key in the sheet of the plugin, within a second. Tisty keeps what the document said before in its history."
    };
}
#[cfg(not(tisty_flag = "plugin_api_next"))]
const DELETES: &str = deletes!();
#[cfg(tisty_flag = "plugin_api_next")]
const DELETES: &str = concat!(
    deletes!(),
    " No other byte of the document changes, but for the blank lines the entry leaves behind."
);

#[cfg(not(tisty_flag = "plugin_api_next"))]
const WRONG_LIST: &str = "The folder is not an id, or after is not what next said.";
#[cfg(tisty_flag = "plugin_api_next")]
const WRONG_LIST: &str = "The folder is not an id, after is not what next said, or every asks for something Tisty cannot look for.";

macro_rules! all {
    () => {
        "Up to 500 at a time, oldest first, without their words. A locked or archived one comes only with docs.locked. A folder that is not there, or out of its reach, gives none."
    };
}
#[cfg(not(tisty_flag = "plugin_api_next"))]
const ALL: &str = all!();
#[cfg(tisty_flag = "plugin_api_next")]
const ALL: &str = concat!(
    all!(),
    " With every, only those that meet it, none when it names a folder or a document out of reach, and apart names the ones nobody can tell yet. They come by age: to show them as the sidebar does, take every page and sort by position."
);

impl Described for DocsList {
    const MAY: &'static [&'static str] = &["docs.locked"];
    const TEXT: Text = Text {
        summary: "Lists the documents the plugin reaches.",
        description: ALL,
        who: Who::Tisty,
        since: "1.0",
        result: "documents",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (Refused::Invalid, WRONG_LIST),
        ],
        limits: &[("itemsAtOnce", 500)],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "The documents of a folder",
            args: json!({ "folder": FOLDER }),
            value: listed(DocCard {
                folder: Some(FOLDER.to_owned()),
                ..card()
            }),
        }]
    }
}

impl Described for DocsGet {
    const MAY: &'static [&'static str] = &["docs.locked"];
    const TEXT: Text = Text {
        summary: "Reads one document the plugin reaches.",
        description: "A locked or archived document is read only with docs.locked.",
        who: Who::Tisty,
        since: "1.0",
        result: "document",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (
                Refused::Behind,
                "The words of the document have not come down to this computer yet.",
            ),
            (
                Refused::Invalid,
                "The id is missing, empty or too long, or after is not what next said.",
            ),
            (
                Refused::Missing,
                "There is no such document, it is out of the reach of the plugin, or its words are not on this computer.",
            ),
            (Refused::TooBig, "The document is larger than Tisty opens."),
        ],
        limits: &[("bodyCharacters", LONGEST_BODY as u64)],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "A short note",
            args: json!({ "id": DOC }),
            value: DocRead {
                card: card(),
                body: Body {
                    text: "# Trip to Valdivia\n\nThe bus leaves at nine.\n".to_owned(),
                    cut: false,
                },
                next: None,
                print: Some(PRINT.to_owned()),
                ideas_flagged: Vec::new(),
                #[cfg(tisty_flag = "plugin_api_next")]
                fields: Some(crate::calls::things::FieldsRead::default()),
                #[cfg(tisty_flag = "plugin_api_next")]
                words_fields: None,
            },
        }]
    }
}

impl Described for DocsListEntries {
    const MAY: &'static [&'static str] = &["docs.locked"];
    const TEXT: Text = Text {
        summary: "Lists the entries of one document the plugin reaches.",
        description: LISTS,
        who: Who::Tisty,
        since: "1.0",
        result: "entries",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (
                Refused::Behind,
                "The words of the document have not come down to this computer yet.",
            ),
            (
                Refused::Invalid,
                "The id is missing, empty or too long, or after is not what next said.",
            ),
            (
                Refused::Missing,
                "There is no such document, it is out of the reach of the plugin, or its words are not on this computer.",
            ),
            (Refused::TooBig, "The document is larger than Tisty opens."),
        ],
        limits: &[
            ("itemsAtOnce", MOST_ENTRIES as u64),
            ("bodyCharacters", LONGEST_BODY as u64),
        ],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        let said = |text: &str| Body {
            text: text.to_owned(),
            cut: false,
        };
        vec![Example {
            name: "A day of the diary with a note",
            args: json!({ "id": DOC }),
            value: DocEntries {
                items: vec![DocEntry {
                    entry: "0".to_owned(),
                    heading: Some("Monday 21".to_owned()),
                    level: Some(2),
                    day: Some("2026-12-21".to_owned()),
                    pieces: vec![
                        DocPiece {
                            entry: "0.0".to_owned(),
                            kind: PieceKind::Words,
                            text: said("The bus left at nine."),
                            via: None,
                            at: None,
                            #[cfg(tisty_flag = "plugin_api_next")]
                            print: None,
                            #[cfg(tisty_flag = "plugin_api_next")]
                            title: None,
                            #[cfg(tisty_flag = "plugin_api_next")]
                            hue: None,
                            #[cfg(tisty_flag = "plugin_api_next")]
                            mark: None,
                        },
                        DocPiece {
                            entry: "0.1".to_owned(),
                            kind: PieceKind::Note,
                            text: said("Buy stamps"),
                            via: None,
                            at: Some("2026-12-21 18:08".to_owned()),
                            #[cfg(tisty_flag = "plugin_api_next")]
                            print: None,
                            #[cfg(tisty_flag = "plugin_api_next")]
                            title: None,
                            #[cfg(tisty_flag = "plugin_api_next")]
                            hue: None,
                            #[cfg(tisty_flag = "plugin_api_next")]
                            mark: None,
                        },
                    ],
                    #[cfg(tisty_flag = "plugin_api_next")]
                    print: None,
                }],
                next: None,
                print: PRINT.to_owned(),
            },
        }]
    }
}

impl Described for DocsDraw {
    const MAY: &'static [&'static str] = &["docs.locked"];
    const TEXT: Text = Text {
        summary: "Draws entries of one document the plugin reaches.",
        description: DRAWS,
        who: Who::Tisty,
        since: "1.0",
        result: "drawn",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (
                Refused::Behind,
                "The words of the document have not come down to this computer yet.",
            ),
            (
                Refused::Changed,
                "print no longer names what the document says: ask docs.listEntries again.",
            ),
            (
                Refused::Invalid,
                "The id or print is missing, entries names one the document has not, or after is not what next said.",
            ),
            (
                Refused::Missing,
                "There is no such document, it is out of the reach of the plugin, or its words are not on this computer.",
            ),
            (Refused::TooBig, "The document is larger than Tisty opens."),
        ],
        limits: &[
            ("itemsAtOnce", MOST_DRAWN as u64),
            ("htmlCharacters", MOST_DRAWN_CHARACTERS as u64),
            ("timeoutMs", DRAWN_WITHIN_MS),
        ],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "A note with a link",
            args: json!({ "id": DOC, "print": PRINT, "entries": ["0.1"] }),
            value: DocDrawn {
                items: vec![DrawnEntry {
                    entry: "0.1".to_owned(),
                    html: "<section data-entry=\"0.1\"><p>Buy <a data-link=\"74\">stamps</a></p></section>"
                        .to_owned(),
                }],
                next: None,
#[cfg(tisty_flag = "plugin_api_next")]
print: PRINT.to_owned(),
            },
        }]
    }
}

impl Described for DocsListFolders {
    const TEXT: Text = Text {
        summary: "Lists the folders the plugin reaches.",
        description: "In the person's order. With docs.private alone, the ones that hold a document of its type.",
        who: Who::Tisty,
        since: "1.0",
        result: "folders",
        refusals: &[(Refused::Denied, "The plugin lacks the permission.")],
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "The only folder",
            args: json!({}),
            value: Listed::whole(vec![FolderCard {
                id: FOLDER.to_owned(),
                name: "Travel".to_owned(),
                parent: None,
                icon: None,
                color: Some("green".to_owned()),
                #[cfg(tisty_flag = "plugin_api_next")]
                shown: false,
                #[cfg(tisty_flag = "plugin_api_next")]
                computer: None,
            }]),
        }]
    }
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
const OPENS: &str = "Once for a click or a key in the frame that asks, within a second, or once for a command the person ran while it runs. Tisty reads where the link leads from the document, so the plugin never chooses the address. It opens as it does from the page: a document or a task in Tisty, a file in its program, and an address in the browser.";
#[cfg(tisty_flag = "plugin_api_next")]
const OPENS: &str = "Once for a click or a key in the frame that asks, within a second, or once for a command the person ran while it runs. Tisty reads where the link leads from the document, so the plugin never chooses the address. It opens as it does from the page: a document or a task in Tisty, a file in its program, and an address in the browser. Tisty shows the person the whole address first, unless they wrote it or said to always open that site, and the answer says nothing of what they decide. In a document the plugin wrote in they see each one, until they approve what it says, as they do in the page of a task, and so they do of a plugin that may talk with an agent, or ever did, when it is not theirs.";

impl Described for DocsOpenLink {
    const OR: &'static [&'static str] = &["docs.private"];
    const ALSO: &'static [&'static str] = &["ui.open"];
    const MAY: &'static [&'static str] = &["docs.locked"];
    const TEXT: Text = Text {
        summary: "Opens one link of a document the plugin reads, by its number.",
        description: OPENS,
        who: Who::Window,
        since: "1.0",
        result: "nothing",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks a permission it needs, or no click, key or command of the person is behind the call.",
            ),
            (
                Refused::Missing,
                "There is no such document, it is out of the reach of the plugin, or no link of it has that number.",
            ),
            (
                Refused::Invalid,
                "An id is missing, or link is not a whole number from 0.",
            ),
            (
                Refused::Changed,
                "The document says something else than print names, so its links have other numbers.",
            ),
            (Refused::Failed, "Nothing on this computer took the link."),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "A link was pressed",
            args: json!({ "id": DOC, "print": PRINT, "link": 214 }),
            value: (),
        }]
    }
}

impl Described for DocsUpdate {
    const TEXT: Text = Text {
        summary: "Puts a text in place of all a document says.",
        description: "Only while print names what it says now. Tisty keeps what it said before in its history, and tells the person unless the entry is their own.",
        who: Who::Tisty,
        since: "1.0",
        result: "written",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (
                Refused::Missing,
                "There is no such document, or it is out of the reach of the plugin.",
            ),
            (
                Refused::Invalid,
                "The text is empty or has control characters, or an entry in it is too long.",
            ),
            (
                Refused::Changed,
                "The document says something else than print names. What it says now is in data.print.",
            ),
            (
                Refused::Locked,
                "The document, or what holds it, is locked or archived.",
            ),
            (Refused::TooBig, "The document would pass 500 KB."),
            (
                Refused::Unfit,
                "The document also lives outside Tisty, waits for the person to keep a shorter version, takes only entries, or would turn into another type.",
            ),
            (
                Refused::Busy,
                "The document is being written by someone else right now.",
            ),
            (
                Refused::Behind,
                "The person's computers do not run the same Tisty, and nothing is written until they do.",
            ),
        ],
        limits: &[("documentBytes", MOST_BYTES)],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "A line more",
            args: json!({ "id": DOC, "print": PRINT, "text": "# Trip to Valdivia\n\nThe bus leaves at ten.\n" }),
            value: written(),
        }]
    }
}

#[cfg(not(tisty_flag = "plugin_api_next"))]
const REVIEWED: &[&str] = &[];
#[cfg(tisty_flag = "plugin_api_next")]
const REVIEWED: &[&str] = &["reviews.propose"];

impl Described for DocsAppend {
    const MAY: &'static [&'static str] = REVIEWED;
    const TEXT: Text = Text {
        summary: "Adds a text at the end of a document.",
        description: asks!(
            "Tisty keeps what it said before in its history, and tells the person unless the entry is their own.",
            " In one an assistant obeys, only for a plugin that may add in the folder of assistants itself, and the person reads it whole before it is written. With no click or key of the person, a plugin with reviews.propose leaves it waiting for them, and the answer names it in review; they read it as it would be when they open it."
        ),
        who: Who::Tisty,
        since: "1.0",
        result: "written",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (
                Refused::Missing,
                "There is no such document, or it is out of the reach of the plugin.",
            ),
            (
                Refused::Invalid,
                "The text is empty or has control characters.",
            ),
            (
                Refused::Locked,
                "The document, or what holds it, is locked or archived.",
            ),
            (Refused::TooBig, "The document would pass 500 KB."),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::Full,
                "Too much of the plugin waits for the person already.",
            ),
            (
                Refused::Unfit,
                "The document also lives outside Tisty, waits for the person to keep a shorter version, takes only entries, or would turn into another type.",
            ),
            (
                Refused::Busy,
                "The document is being written by someone else right now.",
            ),
            (
                Refused::Behind,
                "The person's computers do not run the same Tisty, and nothing is written until they do.",
            ),
        ],
        limits: &[("documentBytes", MOST_BYTES)],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "One more line",
            args: json!({ "id": DOC, "text": "Take the blue bag." }),
            value: agreed(),
        }]
    }
}

impl Described for DocsAddEntry {
    const TEXT: Text = Text {
        summary: "Adds an entry to a type, the way that type is written.",
        description: ADDS,
        who: Who::Tisty,
        since: "1.0",
        result: "written",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (
                Refused::Missing,
                "The type is out of the reach of the plugin.",
            ),
            (
                Refused::TooBig,
                "The text is longer than an entry of the type may be.",
            ),
            (Refused::Invalid, WRONG_ENTRY),
            (
                Refused::Behind,
                "Another of the person's computers may hold something newer of this type.",
            ),
            (
                Refused::Locked,
                "The document, or what holds it, is locked or archived.",
            ),
            (
                Refused::Unfit,
                "The type takes no entries, or its document also lives outside Tisty or cannot grow more.",
            ),
            (
                Refused::Busy,
                "The document is being written by someone else right now.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "An idea",
            args: json!({ "kind": "ideas", "title": "Ideas", "text": "A map of every bus stop." }),
            value: written(),
        }]
    }
}

impl Described for DocsCreate {
    const MAY: &'static [&'static str] = REVIEWED;
    const TEXT: Text = Text {
        summary: "Creates a document in a folder the plugin reaches, or loose.",
        description: asks!(
            "Loose is only for a plugin that reaches every document: one kept to a folder has to name it. Tisty tells the person.",
            " One whose header has agent is for an assistant: only a plugin that may add in the folder of assistants itself makes it, once the person read it whole and said yes. Left out, its folder is the one its header asks for, and there on-{computer} stands for this computer. With no click or key of the person, a plugin with reviews.propose leaves it waiting for them, and the answer names it in review; they read it as it would be when they open it."
        ),
        who: Who::Tisty,
        since: "1.0",
        result: "written",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (
                Refused::Missing,
                "There is no such folder, or it is out of the reach of the plugin.",
            ),
            (
                Refused::Invalid,
                "The text is empty or has control characters, or the folder is not an id.",
            ),
            (Refused::Locked, "The folder is locked or archived."),
            (Refused::TooBig, "The document would pass 500 KB."),
            #[cfg(tisty_flag = "plugin_api_next")]
            (
                Refused::Full,
                "Too much of the plugin waits for the person already.",
            ),
            (
                Refused::Unfit,
                asks!(
                    "The text claims a type that is not the plugin's own, or the folder takes no such document.",
                    " Or a file a document for assistants would reach already says something else, and leaveTaken was not sent."
                ),
            ),
            (
                Refused::Behind,
                "The person's computers do not run the same Tisty, and nothing is written until they do.",
            ),
        ],
        limits: &[("documentBytes", MOST_BYTES)],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "A loose document",
            args: json!({ "text": "# Trip to Valdivia\n" }),
            value: agreed(),
        }]
    }
}

impl Described for DocsUnflag {
    const TEXT: Text = Text {
        summary: "Lifts the mark an assistant left on an idea.",
        description: "The words stay as they are.",
        who: Who::Tisty,
        since: "1.0",
        result: "written",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (Refused::Invalid, "The heading or the text is missing."),
            (
                Refused::Missing,
                "There is no such mark on it, no such document, or it is out of the reach of the plugin.",
            ),
            (
                Refused::Locked,
                "The document, or what holds it, is locked or archived.",
            ),
            (
                Refused::Behind,
                "The person's computers do not run the same Tisty, and nothing is written until they do.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "A mark that was seen",
            args: json!({ "doc": DOC, "heading": "2026-12-21 09:30 · teal", "text": "A map of every bus stop." }),
            value: written(),
        }]
    }
}

impl Described for DocsMoveEntry {
    const MAY: &'static [&'static str] = &["tasks.write"];
    const TEXT: Text = Text {
        summary: "Moves an entry from a document written by entries, such as the ideas, or shown as notes, to a task, another document or the diary.",
        description: MOVES,
        who: Who::Tisty,
        since: "1.0",
        result: "moved",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or tasks.write for a task.",
            ),
            (Refused::Invalid, WRONG_WAY),
            (
                Refused::Changed,
                "The document says something else than print names. What it says now is in data.print.",
            ),
            (
                Refused::Missing,
                "There is no entry with that heading on it, one of the two is not there or out of the reach of the plugin, or the diary has no page yet for the month of that day.",
            ),
            (
                Refused::Behind,
                "Another of the person's computers may hold something newer of the diary.",
            ),
            (
                Refused::Locked,
                "One of the two documents, or what holds it, is locked or archived.",
            ),
            (Refused::TooBig, "The other document would pass 500 KB."),
            (
                Refused::Unfit,
                "The document is neither written by entries nor shown as notes, several entries have that heading and text is none of theirs, the entry is empty, its words set the task a deadline or an end already past, one of the two waits for the person to keep a shorter version, or where it goes is a diary, a sheet of ideas or another that does not take the change.",
            ),
            (
                Refused::AgentsOff,
                "The task would be an assistant's, and the person turned assistants off in Settings, Agents.",
            ),
            (
                Refused::Busy,
                "One of the documents is being written by someone else right now, or the plugin changed the tasks too many times in a while.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "An idea that becomes a task",
            args: json!({ "doc": DOC, "print": PRINT, "heading": "2026-12-21 09:30 · teal", "kind": "task", "to": FOLDER }),
            value: EntryMoved {
                id: "01JH2Z8Q4W3N7RV5KX0M9TCDEF".to_owned(),
                removed: true,
                title: Some("A map of every bus stop.".to_owned()),
                #[cfg(tisty_flag = "plugin_api_next")]
                print: PRINT.to_owned(),
                #[cfg(tisty_flag = "plugin_api_next")]
                entry: None,
            },
        }]
    }
}

const NOT_PRESSED: (Refused, &str) = (
    Refused::Denied,
    "The plugin lacks the permission, or no click or key of the person in its sheet is behind the call.",
);
const BY_ENTRIES: &[(Refused, &str)] = &[
    NOT_PRESSED,
    (
        Refused::Missing,
        "There is no such document, it is out of the reach of the plugin, or it has no such entry.",
    ),
    (
        Refused::Changed,
        "The document says something else than print names. What it says now is in data.print.",
    ),
    (
        Refused::Locked,
        "The document, or what holds it, is locked or archived.",
    ),
    (
        Refused::Unfit,
        "The document also lives outside Tisty, is of an assistant, waits for the person to keep a shorter version, or would turn into another type; or the words leave something open that takes in what follows them, as code or a comment.",
    ),
    (
        Refused::Busy,
        "The document is being written by someone else right now.",
    ),
    (
        Refused::Behind,
        "The person's computers do not run the same Tisty, and nothing is written until they do.",
    ),
];

#[cfg(not(tisty_flag = "plugin_api_next"))]
const WRONG_ENTRY: &str = "There is no such type, the text is empty, title is missing where the type asks for it, or note goes with a type not written by days.";
#[cfg(tisty_flag = "plugin_api_next")]
const WRONG_ENTRY: &str = "There is no such type, the text is empty, title is missing where the type asks for it, or note goes with a type not written by days. Or it names both kind and doc or neither, heading is missing over a section, hue goes with one, or before is no entry it can go before.";
#[cfg(not(tisty_flag = "plugin_api_next"))]
const WRONG_WAY: &str =
    "kind is none of the three, or to is missing, not the id of a list, or not a day up to today.";
#[cfg(tisty_flag = "plugin_api_next")]
const WRONG_WAY: &str = "kind is none of the three, or to is missing, not the id of a list, or not a day up to today. Or it names both entry and heading or neither, or before goes with a kind or is no entry it can go before.";

#[cfg(not(tisty_flag = "plugin_api_next"))]
const WRONG_WORDS: &str =
    "The text is empty or has control characters, or is too long for an entry of that type.";
#[cfg(tisty_flag = "plugin_api_next")]
const WRONG_WORDS: &str = "The text has control characters, is too long for an entry of that type or leaves one that is no note empty, only a note has a colour or a mark, or nothing changes. The entry may also not be named as docs.listEntries names them.";

impl Described for DocsUpdateEntry {
    const TEXT: Text = Text {
        summary: "Puts other words in one entry of a document, or in one piece of it.",
        description: UPDATES,
        who: Who::Tisty,
        since: "1.0",
        result: "written",
        refusals: &[
            BY_ENTRIES[0],
            BY_ENTRIES[1],
            BY_ENTRIES[2],
            BY_ENTRIES[3],
            BY_ENTRIES[4],
            BY_ENTRIES[5],
            BY_ENTRIES[6],
            (Refused::Invalid, WRONG_WORDS),
            (Refused::TooBig, "The document would pass 500 KB."),
        ],
        limits: &[("documentBytes", MOST_BYTES)],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "Other words for a day",
            args: json!({ "id": DOC, "print": PRINT, "entry": "0", "text": "The bus left at ten." }),
            value: written(),
        }]
    }
}

impl Described for DocsDeleteEntry {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Text = Text {
        summary: "Asks the person to take one entry out of a document, or one piece of it.",
        description: DELETES,
        who: Who::Window,
        since: "1.0",
        result: "deleted",
        refusals: &[
            BY_ENTRIES[0],
            BY_ENTRIES[1],
            BY_ENTRIES[2],
            BY_ENTRIES[3],
            BY_ENTRIES[4],
            BY_ENTRIES[5],
            BY_ENTRIES[6],
            (
                Refused::Invalid,
                "The entry is not named as docs.listEntries names them, or keepNotes comes with a piece or with an entry that has no notes or no words.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<<Self as Call>::Value>> {
        vec![Example {
            name: "A note taken off a day",
            args: json!({ "id": DOC, "print": PRINT, "entry": "0.1" }),
            value: EntryDeleted {
                answer: Answer::Done,
                print: "8a1d0c5e7b2f4936a0c1d2e3f4051627384950617283940a1b2c3d4e5f607182"
                    .to_owned(),
            },
        }]
    }
}
