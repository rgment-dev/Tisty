use serde_json::json;

use super::hooks::{
    HookEvent, HookListed, HookLook, HookPlace, HookPlaceState, HookState, HookTools, HookTried,
    HookWarning,
};
use super::meters::{AgentsMeters, HookMeter, MeterCounts, MeterDay, MeterSlow, SkillMeter};
use super::rows::AgentMade;
use super::*;
use crate::calls::contract::{Described, Example, Text as Words, Who};
use crate::calls::docs::Body;
use crate::calls::{Answer, Refused};

const HOOK: &str = "2026-12-03-guard.md";
const PRINT: &str = "5f1d7a84db00d2fce00b31a7fc73224f";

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
        summary: "Tells how often each hook and each skill ran in the last month, or in a part of it for the hooks.",
        description: "Only of the ones whose document docs.read reaches. The WSL distributions of a hook come only with platform.wsl. A hook called in the last month with no call counted comes with calls at 0. Nothing before the mark the person put with agents.setMeterMark counts, in any period. The grade, and how long it takes, are of the version that runs now, whatever the period.",
        who: Who::Tisty,
        since: "1.0",
        result: "meters",
        refusals: &[
            (Refused::Denied, "The plugin lacks the permission."),
            (Refused::Invalid, "There is no such period."),
        ],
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
                    marked_at: None,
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

impl Described for AgentsSetMeterMark {
    const ASKS_THE_PERSON: bool = true;
    const TEXT: Words = Words {
        summary: "Counts a hook from now on, or all its calls again.",
        description: "It asks for no confirmation. It is a mark of this computer: no call kept is deleted, and it says nothing once 30 days have gone by. Until it is taken away, agents.getMeters counts nothing before it, and neither does Tisty where it warns of a hook. On again, it moves to now. Once for a click or a key in the frame that asks, within a second, or while one of its commands runs.",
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
                "The id is missing, or whether it counts from now on.",
            ),
            (
                Refused::Missing,
                "It is no hook measured here, or docs.read does not reach the document.",
            ),
        ],
        limits: &[],
    };

    fn examples() -> Vec<Example<Answered>> {
        vec![
            Example {
                name: "From now on",
                args: json!({"id": HOOK, "on": true}),
                value: Answered {
                    answer: Answer::Done,
                },
            },
            Example {
                name: "All its calls again",
                args: json!({"id": HOOK, "on": false}),
                value: Answered {
                    answer: Answer::Done,
                },
            },
        ]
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
