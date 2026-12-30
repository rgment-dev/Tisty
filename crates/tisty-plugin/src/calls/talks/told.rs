use serde_json::json;

use super::*;
use crate::calls::Refused;
use crate::calls::contract::{Described, Example, Made, Text};
use crate::calls::things::told::{
    AT, DENIED, DOC, FULL, ID, INVALID, MISSING, NEXT, NO_CLICK, OFF,
};

fn id() -> Id {
    serde_json::from_value(json!(ID)).expect("the example is an id")
}

fn thing(said: serde_json::Value) -> Thing {
    serde_json::from_value(said).expect("the example is a thing")
}

pub(in crate::calls) fn all(made: &mut Made) -> Result<(), String> {
    made.method::<TalksCheck>()?;
    made.method::<TalksOpen>()?;
    made.method::<TalksList>()?;
    made.method::<TalksFill>()?;
    made.method::<TalksSend>()?;
    made.method::<TalksGet>()?;
    made.method::<TalksSet>()?;
    made.method::<TalksStop>()?;
    made.method::<TalksClose>()?;
    made.method::<TalksHandOff>()?;
    Ok(())
}

impl Described for TalksCheck {
    const TEXT: Text = Text {
        summary: "Tells the agents the person lets the plugin talk with, and what each one takes.",
        description: "The person adds each one in Settings and says there which plugins may have it: a new plugin has none. No plugin is told what runs. Tisty starts each one to know, so it needs a click. Only a plugin Tisty reviewed has any of these calls: to any other they come off, unless the person turned them on in Settings for one they are making.",
        result: "agents",
        refusals: &[NO_CLICK, INVALID, OFF],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<TalkAgent>>> {
        vec![Example {
            name: "One agent",
            args: json!({}),
            value: Listed::whole(vec![TalkAgent {
                agent: "helper".to_owned(),
                name: "Helper".to_owned(),
                ready: AgentReady::Ready,
                takes: vec![AgentTakes::Resume, AgentTakes::HandOff],
                asks: true,
                said: "Ready".to_owned(),
            }]),
        }]
    }
}

impl Described for TalksOpen {
    const TEXT: Text = Text {
        summary: "Opens a conversation with one of the person's agents, or goes on with one.",
        description: "Tisty says which agent, where it may write, what is sent, whether it could tell that the agent asks first, and that the plugin will see all the agent reads. What the agent asks, the person answers to Tisty and never to the plugin. While it holds talks.open, a plugin sends something out only with sends.confirmed, and the person allows each time.",
        result: "opened",
        refusals: &[
            NO_CLICK,
            INVALID,
            MISSING,
            OFF,
            (Refused::Absent, "The agent does not take that."),
            (
                Refused::Unfit,
                "The person has not signed in to the agent. They do in its own program, and Tisty shows how.",
            ),
            (Refused::NotRunning, "The agent could not be started."),
            (Refused::Full, "Too many conversations are open."),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<TalkOpened>> {
        vec![Example {
            name: "About a task",
            args: json!({ "agent": "helper", "of": { "task": ID }, "place": "inbox" }),
            value: TalkOpened {
                answer: Outcome::Done,
                talk: Some(id()),
            },
        }]
    }
}

impl Described for TalksList {
    const TEXT: Text = Text {
        summary: "Lists the conversations that are open, and those that can be gone on with.",
        description: "Only those the plugin opened.",
        result: "talks",
        refusals: &[DENIED, INVALID, OFF],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Listed<TalkCard>>> {
        vec![Example {
            name: "One at rest",
            args: json!({}),
            value: Listed::whole(vec![TalkCard {
                talk: id(),
                agent: "Helper".to_owned(),
                title: Some("Plan the trip".to_owned()),
                of: Some(thing(json!({ "task": ID }))),
                state: TalkState::Resting,
                asks: true,
                resumes: true,
                at: AT.to_owned(),
            }]),
        }]
    }
}

impl Described for TalksFill {
    const TEXT: Text = Text {
        summary: "Puts words and things in the field where the person writes to the agent.",
        description: "Nothing is sent: the person changes it, sends it or deletes it.",
        result: "filled",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            OFF,
            (Refused::NotRunning, "The conversation is closed."),
            (Refused::Absent, "The agent does not take that."),
        ],
        limits: &[("textCharacters", LONGEST_SAID as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<Opened>> {
        vec![Example {
            name: "Words and a document",
            args: json!({ "talk": ID, "text": "What changed here?", "things": [{ "doc": DOC }] }),
            value: Opened {
                answer: Outcome::Done,
            },
        }]
    }
}

impl Described for TalksSend {
    const TEXT: Text = Text {
        summary: "Sends a message to the agent, without the field.",
        description: "The person sees the message, who sends it and a way to stop it.",
        result: "sent",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            OFF,
            (Refused::NotRunning, "The conversation is closed."),
            (Refused::Absent, "The agent does not take that."),
            (
                Refused::Unfit,
                "Tisty could not tell that this agent asks before it does something.",
            ),
            FULL,
        ],
        limits: &[("textCharacters", LONGEST_SAID as u64)],
        ..NEXT
    };

    fn examples() -> Vec<Example<Opened>> {
        vec![Example {
            name: "A message",
            args: json!({ "talk": ID, "text": "Split this task in steps" }),
            value: Opened {
                answer: Outcome::Done,
            },
        }]
    }
}

impl Described for TalksGet {
    const TEXT: Text = Text {
        summary: "Reads what was said in a conversation, in pieces that do not depend on the agent.",
        description: "With live.watch it comes as the agent answers. Passwords and keys come covered without secrets.pass.",
        result: "talk",
        refusals: &[DENIED, INVALID, MISSING, OFF],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<TalkRead>> {
        vec![Example {
            name: "A question and what the agent did",
            args: json!({ "talk": ID }),
            value: TalkRead {
                talk: id(),
                state: TalkState::Working,
                asks: true,
                items: vec![
                    TalkPiece::Sent {
                        id: "1".to_owned(),
                        text: "What changed here?".to_owned(),
                        mine: false,
                        things: 0,
                    },
                    TalkPiece::Tool {
                        id: "2".to_owned(),
                        title: "Reads trip.md".to_owned(),
                        does: ToolDoes::Read,
                        step: TalkStep::Done,
                        paths: vec!["trip.md".to_owned()],
                        diffs: vec![],
                        output: None,
                    },
                ],
                options: vec![TalkOption {
                    option: "model".to_owned(),
                    title: "Model".to_owned(),
                    value: "small".to_owned(),
                    values: vec![TalkChoice {
                        value: "small".to_owned(),
                        title: "Small".to_owned(),
                    }],
                }],
                veiled: 0,
                next: None,
            },
        }]
    }
}

impl Described for TalksSet {
    const TEXT: Text = Text {
        summary: "Proposes to change something the agent lets choose, as its model.",
        description: "The person confirms it. Whether the agent asks before it does something is theirs alone.",
        result: "changed",
        refusals: &[
            NO_CLICK,
            INVALID,
            MISSING,
            OFF,
            (Refused::NotRunning, "The conversation is closed."),
            (Refused::Absent, "The agent does not take that."),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Opened>> {
        vec![Example {
            name: "Another model",
            args: json!({ "talk": ID, "option": "model", "value": "small" }),
            value: Opened {
                answer: Outcome::Done,
            },
        }]
    }
}

impl Described for TalksStop {
    const TEXT: Text = Text {
        summary: "Cuts what the agent is answering. The conversation stays open.",
        description: "",
        result: "stopped",
        refusals: &[
            DENIED,
            INVALID,
            MISSING,
            (Refused::NotRunning, "The conversation is closed."),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Opened>> {
        vec![Example {
            name: "One of them",
            args: json!({ "talk": ID }),
            value: Opened {
                answer: Outcome::Done,
            },
        }]
    }
}

impl Described for TalksClose {
    const TEXT: Text = Text {
        summary: "Closes a conversation, and the agent with all it opened.",
        description: "One closed already is no error.",
        result: "closed",
        refusals: &[DENIED, INVALID, MISSING],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Opened>> {
        vec![Example {
            name: "One of them",
            args: json!({ "talk": ID }),
            value: Opened {
                answer: Outcome::Done,
            },
        }]
    }
}

impl Described for TalksHandOff {
    const TEXT: Text = Text {
        summary: "Opens one of the person's agents in the terminal, to go on there.",
        description: "Only those Tisty knows how to open there. The person sees which agent, what is passed of the thing and the whole first line before they say yes. Tisty opens it, or shows the line to paste. No conversation has to be open, and the plugin hears nothing of what is said there.",
        result: "opened",
        refusals: &[
            NO_CLICK,
            INVALID,
            MISSING,
            OFF,
            (Refused::Absent, "The agent does not take that."),
        ],
        limits: &[],
        ..NEXT
    };

    fn examples() -> Vec<Example<Opened>> {
        vec![Example {
            name: "About a task",
            args: json!({ "agent": "helper", "of": { "task": ID }, "firstLine": "Go on with this" }),
            value: Opened {
                answer: Outcome::Done,
            },
        }]
    }
}
