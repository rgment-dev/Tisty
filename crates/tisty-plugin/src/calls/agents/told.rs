use serde_json::json;

use super::cards::{
    AgentBackup, AgentChanges, AgentCopy, AgentDoc, AgentFront, AgentHere, AgentLine, AgentNamed,
    AgentOf, AgentPlace, AgentPlaceState, AgentSide, AgentWords,
};
use super::hooks::{
    HookEvent, HookListed, HookLook, HookPlace, HookPlaceState, HookState, HookTools, HookTried,
    HookWarning,
};
use super::meters::{AgentsMeters, HookMeter, MeterCounts, MeterDay, MeterSlow, SkillMeter};
use super::rows::{
    AgentClient, AgentDraft, AgentFound, AgentKind, AgentLead, AgentMade, AgentRow, AgentSessions,
    AgentsImported, AgentsReaders, AgentsState, AgentsWaiting, HookAgent, SkillChange, SkillFolder,
    SkillReader, SkillReaderSaid, SkillShort,
};
use super::*;
use crate::calls::contract::{Described, Example, Text as Words, Who};
use crate::calls::docs::Body;
use crate::calls::{Answer, Refused};

const RULE: &str = "2026-12-01-how-i-write.md";
const SKILL: &str = "2026-12-02-release-notes.md";
const HOOK: &str = "2026-12-03-guard.md";
const DRAFT: &str = "01KDDV4Q8ZC7R2M5T9XBWN3HFA";
const PRINT: &str = "5f1d7a84db00d2fce00b31a7fc73224f";

impl Described for AgentsAddLead {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person to put back the line Gemini reads the shared rules through.",
        description: "It writes too the files that waited for that line. Tisty shows the person every document and file that would change, and only their yes does it, for what was shown alone. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "answered",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::AgentsOff,
                "Agents, or the assistant it is for, is off on this computer.",
            ),
            (
                Refused::Missing,
                "The person has no AGENTS folder, or docs.read does not reach every document it touches.",
            ),
            (
                Refused::Unfit,
                "It holds words the person has not approved, or it carries something else than the call is for.",
            ),
            (
                Refused::Locked,
                "A document it would change is locked or put away.",
            ),
            (
                Refused::Changed,
                "Something moved while the person looked, so nothing was written.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![Example {
            name: "The person said yes",
            args: json!({}),
            value: Answered {
                answer: Answer::Done,
            },
        }]
    }
}

impl Described for AgentsCheck {
    const TEXT: Words = Words {
        summary: "Tells whether Agents is on in this computer, and which assistants it found.",
        description: "It looks inside no folder of an assistant before the person says yes to Agents here.",
        who: Who::Tisty,
        since: "1.0",
        result: "state",
        refusals: &[(
            Refused::Denied,
            "The plugin lacks the permission, or docs.read over the AGENTS folder.",
        )],
        limits: &[],
    };

    fn examples() -> Vec<Example<AgentsState>> {
        vec![Example {
            name: "On for one of two",
            args: json!({}),
            value: AgentsState {
                folder: Some("01MA3F81190CDZEWHHNPBFQJR8".to_owned()),
                held: 12,
                consented: true,
                all_on: true,
                door_open: true,
                agents: vec![
                    AgentFound {
                        id: "claude".to_owned(),
                        name: "Claude Code".to_owned(),
                        on: true,
                    },
                    AgentFound {
                        id: "codex".to_owned(),
                        name: "Codex".to_owned(),
                        on: false,
                    },
                ],
                hook_agents: vec![
                    HookAgent {
                        id: "claude-code".to_owned(),
                        name: "Claude Code".to_owned(),
                        connected: true,
                    },
                    HookAgent {
                        id: "codex".to_owned(),
                        name: "Codex".to_owned(),
                        connected: false,
                    },
                ],
                home: None,
            },
        }]
    }
}

impl Described for AgentsCopyRule {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person to add the words of a shared rule at the end of an assistant's own rule.",
        description: "Tisty shows the person every document and file that would change, and only their yes does it, for what was shown alone. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "made",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::Invalid,
                "The id or the assistant is missing, or that assistant takes no copy.",
            ),
            (
                Refused::AgentsOff,
                "Agents, or the assistant it is for, is off on this computer.",
            ),
            (
                Refused::Missing,
                "There is no such document, or docs.read does not reach every document it touches.",
            ),
            (
                Refused::Unfit,
                "It holds words the person has not approved, or it carries something else than the call is for.",
            ),
            (
                Refused::Locked,
                "A document it would change is locked or put away.",
            ),
            (
                Refused::Changed,
                "Something moved while the person looked, so nothing was written.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<AgentMade>> {
        vec![Example {
            name: "Copied for Copilot",
            args: json!({"id": "2026-12-01-how-i-write.md", "to": "copilot"}),
            value: AgentMade {
                answer: Answer::Done,
                id: Some("2026-12-05-copilot.md".to_owned()),
            },
        }]
    }
}

impl Described for AgentsCreateHook {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person to make a hook, or to bring one found in a file of an assistant.",
        description: "A new one starts with a script that lets every call through, and neither runs until it is registered. A new one says its name, event, tools, timeoutSeconds, agents and everyone, and one to bring says its key. With any of them missing, it answers invalid. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "made",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::Invalid,
                "What it says of the hook is not all there, does not fit together, or comes with a kind that does not take it.",
            ),
            (
                Refused::Missing,
                "The person has no AGENTS folder, there is no such hook to bring, or docs.read does not reach every document it touches.",
            ),
            (
                Refused::Unfit,
                "There is a hook with that name, or the one found cannot be brought.",
            ),
            (
                Refused::AgentsOff,
                "Agents, or the assistant it is for, is off on this computer.",
            ),
            (
                Refused::Locked,
                "A document it would change is locked or put away.",
            ),
            (
                Refused::Changed,
                "Something moved while the person looked, so nothing was written.",
            ),
        ],
        limits: &[
            ("agents", MOST_HOOK_AGENTS as u64),
            ("timeoutSecondsMost", LONGEST_HOOK_SECONDS as u64),
        ],
    };

    fn examples() -> Vec<Example<AgentMade>> {
        vec![
            Example {
                name: "One is made",
                args: json!({
                    "kind": "new",
                    "name": "guard.sh",
                    "event": "before-tool",
                    "tools": "shell",
                    "timeoutSeconds": 10,
                    "agents": ["codex"],
                    "everyone": false,
                }),
                value: AgentMade {
                    answer: Answer::Done,
                    id: Some(HOOK.to_owned()),
                },
            },
            Example {
                name: "One is brought, and they said no",
                args: json!({"kind": "found", "key": "5f1d7a84db00d2fce00b31a7fc73224f"}),
                value: AgentMade {
                    answer: Answer::Declined,
                    id: None,
                },
            },
        ]
    }
}

impl Described for AgentsCreateRule {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person to make an empty rule.",
        description: "Tisty shows the person every document and file that would change, and only their yes does it, for what was shown alone. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "made",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (Refused::Invalid, "Nobody goes by that id."),
            (
                Refused::AgentsOff,
                "Agents, or the assistant it is for, is off on this computer.",
            ),
            (
                Refused::Missing,
                "The person has no AGENTS folder, or docs.read does not reach every document it touches.",
            ),
            (
                Refused::Unfit,
                "That assistant takes one rule alone and has it.",
            ),
            (
                Refused::Locked,
                "A document it would change is locked or put away.",
            ),
            (
                Refused::Changed,
                "Something moved while the person looked, so nothing was written.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<AgentMade>> {
        vec![Example {
            name: "One for Claude Code",
            args: json!({"to": "claude"}),
            value: AgentMade {
                answer: Answer::Done,
                id: Some("2026-12-05-claude.md".to_owned()),
            },
        }]
    }
}

impl Described for AgentsCreateSkill {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person to make a skill.",
        description: "It says its name, what it does and whom it is for. With any of them missing, it answers invalid. Tisty shows the person every document and file that would change, and only their yes does it, for what was shown alone. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "made",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::Invalid,
                "The name, what it does or whom it is for is missing, the name is not one a skill can have, or what it does is too long or takes more than a line.",
            ),
            (
                Refused::AgentsOff,
                "Agents, or the assistant it is for, is off on this computer.",
            ),
            (
                Refused::Missing,
                "The person has no AGENTS folder, or docs.read does not reach every document it touches.",
            ),
            (
                Refused::Unfit,
                "The name is taken in Agents or on this computer, or is one Tisty keeps for its own. Also when what it does holds a password or a key Tisty knows, or characters that hide.",
            ),
            (
                Refused::Locked,
                "A document it would change is locked or put away.",
            ),
            (
                Refused::Changed,
                "Something moved while the person looked, so nothing was written.",
            ),
        ],
        limits: &[("aboutCharacters", LONGEST_ABOUT as u64)],
    };

    fn examples() -> Vec<Example<AgentMade>> {
        vec![
            Example {
                name: "One told whole",
                args: json!({"name": "release-notes", "about": "Writes the notes of a release.", "to": "global"}),
                value: AgentMade {
                    answer: Answer::Done,
                    id: Some(SKILL.to_owned()),
                },
            },
            Example {
                name: "Only for this computer, and they said no",
                args: json!({
                    "name": "commits",
                    "about": "Writes the message of a commit.",
                    "to": "global",
                    "everyone": false,
                }),
                value: AgentMade {
                    answer: Answer::Declined,
                    id: None,
                },
            },
        ]
    }
}

impl Described for AgentsGet {
    const MAY: &'static [&'static str] = &["docs.locked"];
    const TEXT: Words = Words {
        summary: "Tells how a document of Agents stands in each file it is written to on this computer.",
        description: "It is null when the document carries nothing of an assistant. What a file outside Tisty says is told by agents.getDiff, and the words that wait for the person only Tisty shows.",
        who: Who::Tisty,
        since: "1.0",
        result: "doc",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (
                Refused::Missing,
                "There is no such document, or docs.read does not reach it.",
            ),
            (Refused::Invalid, "The id is missing."),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Option<AgentDoc>>> {
        vec![Example {
            name: "A rule whose file changed outside",
            args: json!({"id": "2026-12-01-how-i-write.md"}),
            value: Some(AgentDoc {
                kind: AgentKind::Rule,
                level: "claude".to_owned(),
                level_name: Some("Claude Code".to_owned()),
                name: "CLAUDE.md".to_owned(),
                label: "How I write".to_owned(),
                code: false,
                folder_off: false,
                called: AgentNamed {
                    title: "How I write".to_owned(),
                    of: AgentOf::Everyone,
                },
                rivals: Vec::new(),
                here: AgentHere::Applied,
                print: PRINT.to_owned(),
                places: vec![AgentPlace {
                    agent: "claude".to_owned(),
                    name: "Claude Code".to_owned(),
                    path: "{home}/.claude/CLAUDE.md".to_owned(),
                    state: AgentPlaceState::Outside {
                        mine: true,
                        gone: false,
                    },
                    shared: 1,
                    changed_at: Some("2026-12-21T18:08:00Z".to_owned()),
                    bytes: Some(1204),
                    copies: vec![AgentBackup {
                        copy: 1,
                        bytes: 1180,
                        pinned: false,
                    }],
                    held_by: Vec::new(),
                    clash: false,
                    theirs: None,
                    readers: vec!["Claude Code".to_owned()],
                    folder: "{home}/.claude".to_owned(),
                }],
                proposal: None,
                agreeing: None,
                wrote: None,
                own: AgentFront {
                    about: None,
                    fields: Vec::new(),
                    raw: None,
                },
                missed: Vec::new(),
                unasked: Vec::new(),
                absent: Vec::new(),
                copy_to: Vec::new(),
                clipboard: false,
            }),
        }]
    }
}

impl Described for AgentsGetCopy {
    const MAY: &'static [&'static str] = &["docs.locked"];
    const TEXT: Words = Words {
        summary: "Gives the whole text of a file of an assistant, or of a copy kept of it.",
        description: "Nothing with a password or a key Tisty knows is given. A copy remembers the documents its words came from, and docs.read must reach them all. When nobody can tell which, as for one an earlier Tisty kept, or one of them was deleted for good, it takes docs.locked. Such a copy may hold words of a kind plugins are not shown.",
        who: Who::Tisty,
        since: "1.0",
        result: "copy",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or docs.locked for words that nobody can tell where they came from.",
            ),
            (
                Refused::AgentsOff,
                "The person has not said yes to Agents on this computer.",
            ),
            (Refused::Invalid, "The id or the file is missing."),
            (
                Refused::Missing,
                "The document is not written there, there is no such file or copy, or docs.read does not reach every document in the file or behind its words.",
            ),
            (
                Refused::Unfit,
                "It is not text, lies behind a link, or holds a password or a key Tisty knows.",
            ),
            (Refused::TooBig, "The file is larger than Tisty takes."),
            (
                Refused::Barred,
                "The system does not let Tisty through to it.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<AgentCopy>> {
        vec![Example {
            name: "The file as it is now",
            args: json!({"id": "2026-12-01-how-i-write.md", "path": "{home}/.claude/CLAUDE.md"}),
            value: AgentCopy {
                body: Body {
                    text: "Write short.\n".to_owned(),
                    cut: false,
                },
            },
        }]
    }
}

impl Described for AgentsGetDiff {
    const MAY: &'static [&'static str] = &["docs.locked"];
    const TEXT: Words = Words {
        summary: "Compares what a file of an assistant says now with what Tisty would write there.",
        description: "Nothing comes when both agree. There are more when either is longer than the lines compared.",
        who: Who::Tisty,
        since: "1.0",
        result: "lines",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or docs.locked for words that nobody can tell where they came from.",
            ),
            (Refused::Invalid, "The id or the file is missing."),
            (
                Refused::Missing,
                "The document is not written there, or docs.read does not reach every document in the file or behind its words.",
            ),
            (
                Refused::Unfit,
                "The document cannot be written as a file, or the file holds a password or a key Tisty knows.",
            ),
        ],
        limits: &[("lines", MOST_LINES as u64)],
    };

    fn examples() -> Vec<Example<Partly<AgentLine>>> {
        vec![Example {
            name: "One line added outside",
            args: json!({"id": "2026-12-01-how-i-write.md", "path": "{home}/.claude/CLAUDE.md"}),
            value: Partly {
                items: vec![
                    AgentLine {
                        side: AgentSide::Same,
                        text: "Write short.".to_owned(),
                    },
                    AgentLine {
                        side: AgentSide::File,
                        text: "Say please.".to_owned(),
                    },
                ],
                more: false,
            },
        }]
    }
}

impl Described for AgentsGetHook {
    const MAY: &'static [&'static str] = &["platform.wsl"];
    const TEXT: Words = Words {
        summary: "Gives a hook of Tisty whole, with how it stands in each assistant.",
        description: "A distribution that is not running is never started for it.",
        who: Who::Tisty,
        since: "1.0",
        result: "hook",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or platform.wsl for a distribution.",
            ),
            (Refused::Invalid, "The id is missing."),
            (
                Refused::Missing,
                "It is no hook, there is no such distribution, or docs.read does not reach the document.",
            ),
            (Refused::NotRunning, "That distribution is not running."),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<HookLook>> {
        vec![Example {
            name: "One registered in Claude Code",
            args: json!({"id": "2026-12-03-guard.md"}),
            value: HookLook {
                id: HOOK.to_owned(),
                name: "guard.sh".to_owned(),
                event: HookEvent::BeforeTool,
                tools: HookTools::Shell,
                timeout_seconds: 20,
                agents: vec!["claude".to_owned()],
                script: Some("exit 0\n".to_owned()),
                state: HookState::Registered,
                door_open: true,
                kept: true,
                version: Some("9b1c2d3e4f50".to_owned()),
                needs: None,
                came: None,
                places: vec![HookPlace {
                    agent: "claude".to_owned(),
                    name: "Claude Code".to_owned(),
                    path: Some("{home}/.claude/settings.json".to_owned()),
                    state: HookPlaceState::There,
                    would_override: None,
                    sought: None,
                    trusted_by_hand: false,
                }],
                distros: Vec::new(),
                originals: Vec::new(),
            },
        }]
    }
}

impl Described for AgentsGetMeters {
    const MAY: &'static [&'static str] = &["platform.wsl"];
    const TEXT: Words = Words {
        summary: "Tells how often each hook and each skill ran in the last month.",
        description: "Only of the ones whose document docs.read reaches. The WSL distributions of a hook come only with platform.wsl.",
        who: Who::Tisty,
        since: "1.0",
        result: "meters",
        refusals: &[(Refused::Denied, "The plugin lacks the permission.")],
        limits: &[],
    };

    fn examples() -> Vec<Example<AgentsMeters>> {
        vec![Example {
            name: "One hook and one skill",
            args: json!({}),
            value: AgentsMeters {
                hooks: vec![HookMeter {
                    name: "guard.sh".to_owned(),
                    doc: Some(HOOK.to_owned()),
                    calls: 40,
                    timed: 40,
                    typical_ms: Some(20),
                    slow_ms: Some(90),
                    slow_share: Some(0.0045),
                    timeout_seconds: Some(20),
                    unchecked: 0,
                    counts: MeterCounts {
                        timed_out: 0,
                        cut_by_agent: 0,
                        failed: 0,
                        changed: 0,
                        no_interpreter: 0,
                        not_started: 0,
                        unregistered: 0,
                        distro_unread: 0,
                        not_allowed: 0,
                        turned_off: 0,
                        published: 0,
                    },
                    ran: 40,
                    total_ms: 980,
                    acted: 2,
                    first_at: "2026-12-01T09:00:00Z".to_owned(),
                    last_at: "2026-12-21T18:08:00Z".to_owned(),
                    days: vec![MeterDay {
                        day: "2026-12-21".to_owned(),
                        calls: 40,
                        unchecked: 0,
                        acted: 2,
                    }],
                    slowest: vec![MeterSlow {
                        at: "2026-12-21T18:08:00Z".to_owned(),
                        tool: Some("Bash".to_owned()),
                        took_ms: 90,
                        acted: false,
                    }],
                    tools: Vec::new(),
                    tools_rest: None,
                    seats: Vec::new(),
                    versions: Vec::new(),
                    version: Some("9b1c2d3e4f50".to_owned()),
                    warning: None,
                    score: None,
                }],
                skills: vec![SkillMeter {
                    name: "release-notes".to_owned(),
                    uses: 6,
                    by_agent: 4,
                    by_person: 2,
                    last_at: Some("2026-12-20T10:00:00Z".to_owned()),
                    used_days: 3,
                    unseen_in: Vec::new(),
                    always_tokens: 40,
                    on_use_tokens: 600,
                }],
                counts_skills: true,
            },
        }]
    }
}

impl Described for AgentsGetChanges {
    const TEXT: Words = Words {
        summary: "Gives the words that wait for the person in a document of Agents, beside the ones before.",
        description: "Both are null when nothing waits. A line that holds a password or a key Tisty knows comes veiled, so what it says is known only to the document. Nothing here approves them: agents.resolveChange asks the person.",
        who: Who::Tisty,
        since: "1.1",
        result: "changes",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (Refused::Invalid, "The id is missing."),
            (
                Refused::Missing,
                "There is no such document, or docs.read does not reach it.",
            ),
        ],
        limits: &[("lines", MOST_LINES as u64)],
    };

    fn examples() -> Vec<Example<AgentChanges>> {
        vec![Example {
            name: "A line an assistant proposes",
            args: json!({"id": RULE}),
            value: AgentChanges {
                proposal: Some(AgentWords {
                    print: PRINT.to_owned(),
                    lines: vec![
                        AgentLine {
                            side: AgentSide::Same,
                            text: "Write short.".to_owned(),
                        },
                        AgentLine {
                            side: AgentSide::File,
                            text: "Say please.".to_owned(),
                        },
                    ],
                    more: false,
                    against: None,
                    signals: Vec::new(),
                }),
                unagreed: None,
            },
        }]
    }
}

impl Described for AgentsResolveChange {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Opens what waits in a document of Agents for the person to approve or discard it.",
        description: "Tisty shows the lines and they choose there: no plugin answers for them. A proposal is approved or discarded, and one over a hook can be registered on this computer with the same yes. The rest is approved or left for later. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.1",
        result: "answered",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::Invalid,
                "The id, the kind or the print is missing, or the button is none of the two.",
            ),
            (
                Refused::Missing,
                "There is no such document, docs.read does not reach it, or nothing of that kind waits in it.",
            ),
            (
                Refused::Changed,
                "It says something else than what print names.",
            ),
            (
                Refused::Locked,
                "The document is locked or put away, and what waits is no proposal: one can still be discarded.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![
            Example {
                name: "The person approved it",
                args: json!({"id": RULE, "kind": "proposal", "print": PRINT, "leaning": "approve"}),
                value: Answered {
                    answer: Answer::Done,
                },
            },
            Example {
                name: "They discarded it, or closed it for later",
                args: json!({"id": RULE, "kind": "proposal", "print": PRINT, "leaning": "discard"}),
                value: Answered {
                    answer: Answer::Declined,
                },
            },
        ]
    }
}

impl Described for AgentsKeep {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person which side stays when a file of an assistant and its document say something else.",
        description: "Tisty shows what would change, and only their yes does it. Where the assistant already had a skill of its own, theirs leaves it and tisty writes over it. A file longer than the lines compared comes in only for a document written to one place alone, and they read all of it first. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "answered",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::AgentsOff,
                "Agents, or the assistant it is for, is off on this computer.",
            ),
            (
                Refused::Invalid,
                "The id or the file is missing, or a copy is named for a side that takes none.",
            ),
            (
                Refused::Missing,
                "The document is not written there, there is no such copy, or docs.read does not reach every document in the file or behind the words it would take.",
            ),
            (
                Refused::Unfit,
                "That side cannot stay: there is nothing to take, or the document or the file may not take it.",
            ),
            (Refused::TooBig, "The file is larger than Tisty takes."),
            (
                Refused::Barred,
                "The system does not let Tisty through to it.",
            ),
            (
                Refused::Changed,
                "Something moved while the person looked, so nothing was written.",
            ),
        ],
        limits: &[("lines", MOST_LINES as u64)],
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![
            Example {
                name: "The document takes what the file says",
                args: json!({"id": "2026-12-01-how-i-write.md", "path": "{home}/.claude/CLAUDE.md", "keep": "file"}),
                value: Answered {
                    answer: Answer::Done,
                },
            },
            Example {
                name: "A copy is put back",
                args: json!({"id": "2026-12-01-how-i-write.md", "path": "{home}/.claude/CLAUDE.md", "keep": "copy", "copy": 1}),
                value: Answered {
                    answer: Answer::Declined,
                },
            },
        ]
    }
}

impl Described for AgentsList {
    const MAY: &'static [&'static str] = &["docs.locked"];
    const TEXT: Words = Words {
        summary: "Lists the documents of the AGENTS folder that carry something of an assistant.",
        description: "They come in the order the person gave them in the sidebar. A document docs.read does not reach is left out.",
        who: Who::Tisty,
        since: "1.0",
        result: "rows",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (Refused::Invalid, "It names too many documents."),
        ],
        limits: &[("documents", MOST_ROWS as u64)],
    };

    fn examples() -> Vec<Example<Listed<AgentRow>>> {
        vec![Example {
            name: "A rule for Claude Code",
            args: json!({}),
            value: Listed::whole(vec![AgentRow {
                id: RULE.to_owned(),
                everyone: true,
                kind: AgentKind::Rule,
                level: "claude".to_owned(),
                name: "CLAUDE.md".to_owned(),
                label: "How I write".to_owned(),
                skill: None,
            }]),
        }]
    }
}

impl Described for AgentsListHooks {
    const TEXT: Words = Words {
        summary: "Lists the hooks of Tisty, or the ones found in the files of the assistants.",
        description: "One of Tisty whose document docs.read does not reach is left out.",
        who: Who::Tisty,
        since: "1.0",
        result: "hooks",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (
                Refused::Invalid,
                "The kind is missing or is not one of the two.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Listed<HookListed>>> {
        vec![
            Example {
                name: "One of Tisty",
                args: json!({"kind": "tisty"}),
                value: Listed::whole(vec![HookListed::Tisty {
                    id: HOOK.to_owned(),
                    name: "guard.sh".to_owned(),
                    event: HookEvent::BeforeTool,
                    tools: HookTools::Shell,
                    timeout_seconds: 20,
                    agents: vec!["claude".to_owned()],
                    state: HookState::Registered,
                    everyone: false,
                }]),
            },
            Example {
                name: "One found",
                args: json!({"kind": "found"}),
                value: Listed::whole(vec![HookListed::Found {
                    key: PRINT.to_owned(),
                    name: Some("lint.py".to_owned()),
                    command: Some("python3 {home}/hooks/lint.py".to_owned()),
                    agents: vec!["claude".to_owned()],
                    event: Some(HookEvent::AfterTool),
                    tools: Some(HookTools::Write),
                    timeout_seconds: 60,
                    unfit: None,
                    matcher: Some("Edit|Write".to_owned()),
                    fits: Vec::new(),
                    warns: vec![HookWarning::Speaks],
                }]),
            },
        ]
    }
}

impl Described for AgentsGetReaders {
    const TEXT: Words = Words {
        summary: "Tells which assistants read the skills that are for all, and which skills fall short.",
        description: "It comes empty until the person says yes to Agents on this computer.",
        who: Who::Tisty,
        since: "1.0",
        result: "readers",
        refusals: &[(
            Refused::Denied,
            "The plugin lacks the permission, or docs.read over the AGENTS folder.",
        )],
        limits: &[],
    };

    fn examples() -> Vec<Example<AgentsReaders>> {
        vec![Example {
            name: "One the person has not decided on",
            args: json!({}),
            value: AgentsReaders {
                readers: vec![SkillReader {
                    id: "kiro".to_owned(),
                    name: "Kiro".to_owned(),
                    folder: "{home}/.kiro/skills".to_owned(),
                    said: SkillReaderSaid::Unasked,
                    clashes: Vec::new(),
                }],
                short: vec![SkillShort {
                    name: "release-notes".to_owned(),
                    id: SKILL.to_owned(),
                    readers: vec!["Codex".to_owned()],
                }],
            },
        }]
    }
}

impl Described for AgentsListSessions {
    const TEXT: Words = Words {
        summary: "Tells which assistants worked on a task.",
        description: "The task has to be one tasks.read reaches.",
        who: Who::Tisty,
        since: "1.0",
        result: "sessions",
        refusals: &[
            (Refused::Denied, "The plugin lacks either permission."),
            (
                Refused::Missing,
                "There is no such task, or tasks.read does not reach it.",
            ),
            (Refused::Invalid, "The id is missing or is no id."),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<AgentSessions>> {
        vec![Example {
            name: "One that still leads it",
            args: json!({"task": "01MA3F81190CDZEWHHNPBFQJR8"}),
            value: AgentSessions {
                items: vec![AgentClient {
                    name: Some("Claude Code".to_owned()),
                    first_at: "2026-12-20T10:00:00Z".to_owned(),
                    last_at: "2026-12-21T18:08:00Z".to_owned(),
                    notes: 3,
                    records: 1,
                }],
                next: None,
                lead: Some(AgentLead {
                    at: "2026-12-21T18:08:00Z".to_owned(),
                    open: true,
                    leading: true,
                }),
            },
        }]
    }
}

impl Described for AgentsGetWaiting {
    const TEXT: Words = Words {
        summary: "Tells what the assistants have on this computer that could still come into the AGENTS folder.",
        description: "It names the files and says nothing of what they hold. To bring any, agents.openImport.",
        who: Who::Tisty,
        since: "1.0",
        result: "waiting",
        refusals: &[(
            Refused::Denied,
            "The plugin lacks the permission, or docs.read over the AGENTS folder.",
        )],
        limits: &[],
    };

    fn examples() -> Vec<Example<AgentsWaiting>> {
        vec![Example {
            name: "One file",
            args: json!({}),
            value: AgentsWaiting {
                files: Some(vec!["{home}/.codex/AGENTS.md".to_owned()]),
                memories: Vec::new(),
            },
        }]
    }
}

impl Described for AgentsMoveSkill {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person to change whom a skill is for.",
        description: "All its files move at once, or none. The copies in the folders it leaves stay there, and so does a file already in its new place with other words: the person is told of both. Tisty shows the person every document and file that would change, and only their yes does it, for what was shown alone. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "answered",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::Invalid,
                "It names no document, or more than one, or nobody it can be for.",
            ),
            (
                Refused::AgentsOff,
                "Agents, or the assistant it is for, is off on this computer.",
            ),
            (
                Refused::Missing,
                "There is no such document, or docs.read does not reach every document it touches.",
            ),
            (
                Refused::Unfit,
                "It holds words the person has not approved, or it carries something else than the call is for.",
            ),
            (
                Refused::Locked,
                "A document it would change is locked or put away.",
            ),
            (
                Refused::Changed,
                "Something moved while the person looked, so nothing was written.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![Example {
            name: "For every assistant",
            args: json!({"id": "2026-12-02-release-notes.md", "to": "global"}),
            value: Answered {
                answer: Answer::Done,
            },
        }]
    }
}

impl Described for AgentsListDrafts {
    const TEXT: Words = Words {
        summary: "Lists what the assistants of this computer proposed to make and waits for the person.",
        description: "A draft is no document yet, so agents.list does not tell it. Its words are shown only by Tisty, when the person opens it with agents.resolveDraft.",
        who: Who::Tisty,
        since: "1.1",
        result: "drafts",
        refusals: &[(
            Refused::Denied,
            "The plugin lacks the permission, or docs.read over the AGENTS folder.",
        )],
        limits: &[],
    };

    fn examples() -> Vec<Example<Listed<AgentDraft>>> {
        vec![Example {
            name: "A skill Claude Code proposed",
            args: json!({}),
            value: Listed::whole(vec![AgentDraft {
                id: DRAFT.to_owned(),
                print: PRINT.to_owned(),
                kind: AgentKind::Skill,
                name: "release-notes".to_owned(),
                at: "2026-12-26T14:05:00Z".to_owned(),
                via: Some("Claude Code".to_owned()),
            }]),
        }]
    }
}

impl Described for AgentsResolveDraft {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Opens a draft of an assistant for the person to approve or discard it.",
        description: "Tisty shows all it would make and whom it would be for, and they choose. Approving makes its documents, and none runs or is registered with it. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.1",
        result: "made",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::Invalid,
                "The id or the print is missing, or leaning is neither of its two.",
            ),
            (
                Refused::Missing,
                "There is no such draft on this computer, or the person settled it already.",
            ),
            (Refused::Changed, "The draft says something else now."),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<AgentMade>> {
        vec![
            Example {
                name: "The person approved it",
                args: json!({"id": DRAFT, "print": PRINT, "leaning": "approve"}),
                value: AgentMade {
                    answer: Answer::Done,
                    id: Some("2026-12-02-release-notes.md".to_owned()),
                },
            },
            Example {
                name: "They discarded it, or closed it for later",
                args: json!({"id": DRAFT, "print": PRINT}),
                value: AgentMade {
                    answer: Answer::Declined,
                    id: None,
                },
            },
        ]
    }
}

impl Described for AgentsOpenImport {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Opens the dialog where the person picks which rules, skills and memories of their assistants to bring.",
        description: "The plugin names no file and is told of none: only how many came in. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "imported",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::AgentsOff,
                "The person has not turned Agents on in this computer.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<AgentsImported>> {
        vec![Example {
            name: "Two came in",
            args: json!({}),
            value: AgentsImported {
                answer: Answer::Done,
                brought: 2,
            },
        }]
    }
}

impl Described for AgentsPlanSkill {
    const TEXT: Words = Words {
        summary: "Tells the folders a skill would be written to, against where it is now.",
        description: "It writes nothing.",
        who: Who::Tisty,
        since: "1.0",
        result: "folders",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or docs.read over the AGENTS folder.",
            ),
            (
                Refused::Invalid,
                "The name is missing, or nobody goes by whom it is for.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Listed<SkillFolder>>> {
        vec![Example {
            name: "A new one for Claude Code",
            args: json!({"name": "release-notes", "to": "claude"}),
            value: Listed::whole(vec![SkillFolder {
                folder: "{home}/.claude/skills/release-notes".to_owned(),
                readers: vec!["Claude Code".to_owned()],
                change: SkillChange::Add,
            }]),
        }]
    }
}

impl Described for AgentsRunHook {
    const MAY: &'static [&'static str] = &["platform.wsl"];
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person to run a hook once for real, with a sample of what an assistant would send.",
        description: "It registers nothing. They read the script to its end every time, a notice with a button stops it while it runs, and it ends with the call. In a distribution, which starts if it was stopped, what it runs may last until its time is up even so. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "ended",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or platform.wsl for a distribution, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (Refused::Invalid, "The id is missing."),
            (
                Refused::Missing,
                "It is no hook, there is no such distribution, nothing here runs its kind of script, or docs.read does not reach the document.",
            ),
            (
                Refused::Unfit,
                "It has words the person has not approved, is of another computer, or ends a line in a way they would not see.",
            ),
            (
                Refused::Changed,
                "Something moved while the person looked, so nothing was written.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<HookTried>> {
        vec![
            Example {
                name: "It let the call through",
                args: json!({"id": "2026-12-03-guard.md"}),
                value: HookTried {
                    answer: Answer::Done,
                    code: Some(0),
                    error: Some(Body {
                        text: "".to_owned(),
                        cut: false,
                    }),
                    timed_out: false,
                    took_ms: Some(21),
                    needs: None,
                },
            },
            Example {
                name: "The person said no",
                args: json!({"id": "2026-12-03-guard.md"}),
                value: HookTried {
                    answer: Answer::Declined,
                    code: None,
                    error: None,
                    timed_out: false,
                    took_ms: None,
                    needs: None,
                },
            },
        ]
    }
}

impl Described for AgentsSetHere {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person whether a rule or a skill applies on this computer.",
        description: "With false the file of a rule stays as it is, and a skill that applied goes with all its documents: the copies nobody changed are deleted, with a backup. Tisty shows the person every document and file that would change, and only their yes does it, for what was shown alone. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "answered",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::Invalid,
                "The id is missing, or whether it applies.",
            ),
            (
                Refused::AgentsOff,
                "Agents, or the assistant it is for, is off on this computer.",
            ),
            (
                Refused::Missing,
                "There is no such document, or docs.read does not reach every document it touches.",
            ),
            (
                Refused::Unfit,
                "It holds words the person has not approved, or it carries something else than the call is for.",
            ),
            (
                Refused::Locked,
                "A document it would change is locked or put away.",
            ),
            (
                Refused::Changed,
                "Something moved while the person looked, so nothing was written.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![Example {
            name: "It applies from now on",
            args: json!({"id": "2026-12-01-how-i-write.md", "here": true}),
            value: Answered {
                answer: Answer::Done,
            },
        }]
    }
}

impl Described for AgentsSetHeader {
    const MAY: &'static [&'static str] = &["agents.hooks"];
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person to change the name of a skill or what it is for, or when a hook runs.",
        description: "What is left out stays as it is, and so does the rest of the document. A header of a skill that is missing or cannot be read is written again with what the call says. A hook goes on running as each computer registered it until the person registers it again. Tisty shows the person the lines and every file that would change, and only their yes does it, for what was shown alone. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.1",
        result: "answered",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or agents.hooks for a hook, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::Invalid,
                "It says nothing to change, or something the document does not have, or what it says does not fit, or it leaves out what the header lacks.",
            ),
            (Refused::AgentsOff, "Agents is off on this computer."),
            (
                Refused::Missing,
                "There is no such document, or docs.read does not reach every document it touches.",
            ),
            (
                Refused::Unfit,
                "It is neither the main file of a skill nor a hook, it holds words the person has not approved, it is of another computer, or the name is one of Tisty's.",
            ),
            (Refused::Locked, "The document is locked or put away."),
            (
                Refused::Changed,
                "Its words are no longer the ones print names, or something moved while the person looked. Nothing was written.",
            ),
        ],
        limits: &[
            ("aboutCharacters", LONGEST_HEADER_ABOUT as u64),
            ("agents", MOST_HOOK_AGENTS as u64),
            ("timeoutSecondsMost", LONGEST_HOOK_SECONDS as u64),
        ],
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![
            Example {
                name: "What a skill is for",
                args: json!({"id": "2026-12-02-release-notes.md", "print": "5f0c1e", "about": "Writes the notes of a release"}),
                value: Answered {
                    answer: Answer::Done,
                },
            },
            Example {
                name: "When a hook runs",
                args: json!({"id": "2026-12-03-guard.md", "print": "9b2d7a", "event": "stop", "timeoutSeconds": 30}),
                value: Answered {
                    answer: Answer::Done,
                },
            },
        ]
    }
}

impl Described for AgentsSetHook {
    const MAY: &'static [&'static str] = &["platform.wsl"];
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person to register a hook in the assistants it names, or to take it out of them.",
        description: "It registers what its document says now. Taken out, the person says whether the entries it was brought from go back. In a distribution, which starts if it was stopped, it does so there. Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "answered",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or platform.wsl for a distribution, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::AgentsOff,
                "Agents, or the assistant it is for, is off on this computer.",
            ),
            (
                Refused::Invalid,
                "The id is missing, or whether it is registered.",
            ),
            (
                Refused::Missing,
                "It is no hook, there is no such distribution, or docs.read does not reach the document.",
            ),
            (
                Refused::Unfit,
                "It has words the person has not approved, is of another computer, or ends a line in a way they would not see.",
            ),
            (
                Refused::Changed,
                "Something moved while the person looked, so nothing was written.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![Example {
            name: "Registered",
            args: json!({"id": "2026-12-03-guard.md", "on": true}),
            value: Answered {
                answer: Answer::Done,
            },
        }]
    }
}

impl Described for AgentsSetHookEntry {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Asks the person to take out the entry a hook was brought from, once Tisty runs it, or to put it back.",
        description: "Once for a click or a key in the view that asks, within a second, or while one of its commands runs; a yes makes room for one more.",
        who: Who::Window,
        since: "1.0",
        result: "answered",
        refusals: &[
            (
                Refused::Denied,
                "The plugin lacks the permission, or no click or key of the person, nor a command they ran, is behind the call.",
            ),
            (
                Refused::AgentsOff,
                "Agents, or the assistant it is for, is off on this computer.",
            ),
            (Refused::Invalid, "Something of the entry is missing."),
            (
                Refused::Missing,
                "It is no hook, it was not brought from there, or docs.read does not reach every document it touches.",
            ),
            (Refused::Unfit, "The entry does not allow it as it stands."),
            (
                Refused::Changed,
                "Something moved while the person looked, so nothing was written.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![Example {
            name: "Taken out",
            args: json!({"id": "2026-12-03-guard.md", "agent": "claude", "path": "{home}/.claude/settings.json", "do": "take"}),
            value: Answered {
                answer: Answer::Done,
            },
        }]
    }
}
