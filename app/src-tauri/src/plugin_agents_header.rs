use serde_json::Value;
use tisty_core::api::mcp::agent::secret_in;
use tisty_core::api::syncing::agents::{
    self, Card, Kind, SKILL_FILE, TIMEOUT_AT_MOST, Tools, Trigger,
};
use tisty_plugin::bridge::holds;
use tisty_plugin::calls::agents::{AgentsSetHeader, LONGEST_HEADER_ABOUT};
use tisty_plugin::calls::{Cause, Fault, Text, read};
use tisty_plugin::record::Installed;

use super::hooks::{event_of, known_agent, tools_of};
use super::write::own;
use crate::answers::agent_skills;
use crate::plugin_bridge::{Refused, lacks};

const HOOKS: &str = "agents.hooks";

/// What a plugin asks to change over the words of a document: a skill has two of them and a hook the rest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Header {
    pub file: String,
    pub print: String,
    name: Option<String>,
    about: Option<String>,
    event: Option<agents::Event>,
    tools: Option<Tools>,
    timeout: Option<u32>,
    agents: Option<Vec<String>>,
}

impl Header {
    pub fn asked(args: &Value) -> Result<Self, Fault> {
        let asked: AgentsSetHeader = read(args)?;
        let one = Self {
            file: asked.id.into_string(),
            print: asked.print.into_string(),
            name: asked.name.0.map(Text::into_string),
            about: asked.about.0,
            event: asked.event.0.map(event_of),
            tools: asked.tools.0.map(tools_of),
            timeout: asked.timeout_seconds.0,
            agents: asked
                .agents
                .0
                .map(|all| all.into_iter().map(Text::into_string).collect()),
        };
        match one.of_a_skill().or_else(|| one.of_a_hook()) {
            Some(_) => Ok(one),
            None => Err(Refused::Invalid.into()),
        }
    }

    /// What a skill is called and what it is for, asked by its own words and not by `agents.setHeader`.
    #[cfg(tisty_flag = "plugin_api_next")]
    pub fn of_words(name: Option<String>, about: Option<String>) -> Self {
        Self {
            name,
            about,
            ..Self::default()
        }
    }

    fn of_a_skill(&self) -> Option<&'static str> {
        [
            ("name", self.name.is_some()),
            ("about", self.about.is_some()),
        ]
        .into_iter()
        .find_map(|(field, told)| told.then_some(field))
    }

    fn of_a_hook(&self) -> Option<&'static str> {
        [
            ("event", self.event.is_some()),
            ("tools", self.tools.is_some()),
            ("timeoutSeconds", self.timeout.is_some()),
            ("agents", self.agents.is_some()),
        ]
        .into_iter()
        .find_map(|(field, told)| told.then_some(field))
    }

    /// The document with what was asked, or as it was when it already says that.
    pub fn over(&self, record: &Installed, card: &Card, body: &str) -> Result<String, Fault> {
        let not_of_it = |field: Option<&'static str>| match field {
            Some(field) => Err(Fault::invalid(field)),
            None => Ok(()),
        };
        match card.kind {
            Kind::Skill if of_the_main_file(card) => {
                not_of_it(self.of_a_hook())?;
                self.over_a_skill(card, body)
            }
            Kind::Hook => {
                if !holds(record, HOOKS) {
                    return Err(lacks::of(record, HOOKS).into());
                }
                not_of_it(self.of_a_skill())?;
                self.over_a_hook(card, body)
            }
            _ => Err(Refused::Unfit.into()),
        }
    }

    fn over_a_skill(&self, card: &Card, body: &str) -> Result<String, Fault> {
        if let Some(name) = &self.name {
            if !agent_skills::name_fits(name) {
                return Err(Fault::invalid("name"));
            }
            if !name_stands(card, name) {
                return Err(Refused::Unfit.into());
            }
        }
        if let Some(about) = &self.about {
            if about.trim().is_empty() || about.chars().count() > LONGEST_HEADER_ABOUT {
                return Err(Fault::invalid("about"));
            }
            if secret_in(about.as_bytes()).is_some() {
                return Err(Refused::For(Cause::Secret).into());
            }
        }
        let lacks = match self.name {
            Some(_) => "about",
            None => "name",
        };
        agents::with_skill_header(body, self.name.as_deref(), self.about.as_deref())
            .ok_or_else(|| Fault::invalid(lacks))
    }

    fn over_a_hook(&self, card: &Card, body: &str) -> Result<String, Fault> {
        let was = card.trigger.as_ref().ok_or(Refused::Unfit)?;
        let event = self.event.unwrap_or(was.event);
        let tools = match (self.tools, event.on_tools()) {
            (Some(tools), false) if tools != Tools::Any => return Err(Fault::invalid("tools")),
            (_, false) => Tools::Any,
            (told, true) => told.unwrap_or(was.tools),
        };
        let timeout = self.timeout.unwrap_or(was.timeout);
        if !(1..=TIMEOUT_AT_MOST).contains(&timeout) {
            return Err(Fault::invalid("timeoutSeconds"));
        }
        let agents = match &self.agents {
            Some(all) if all.is_empty() || !all.iter().all(|id| known_agent(id)) => {
                return Err(Fault::invalid("agents"));
            }
            Some(all) => all.clone(),
            None => was.agents.clone(),
        };
        let now = Trigger {
            event,
            tools,
            timeout,
            agents,
        };
        agents::with_trigger(body, &now).ok_or_else(|| Fault::invalid("agents"))
    }
}

/// A skill brought under one of Tisty's names keeps it, and no other takes one.
pub(crate) fn name_stands(card: &Card, name: &str) -> bool {
    agent_skills::name_fits(name)
        && (!own(name) || agents::skill_of(&card.name).eq_ignore_ascii_case(name))
}

pub(crate) fn heads_a_skill(card: &Card) -> bool {
    card.kind == Kind::Skill && of_the_main_file(card)
}

pub(crate) fn of_the_main_file(card: &Card) -> bool {
    let leaf = card.name.rsplit('/').next().unwrap_or(&card.name);
    leaf.eq_ignore_ascii_case(SKILL_FILE)
}

/// Only the header of a file of a skill.
pub(super) fn above(words: &[u8]) -> &[u8] {
    std::str::from_utf8(words).map_or(words, |words| agents::skill_head(words).as_bytes())
}

/// The lines a change to the header of a hook is shown by: its card, which no agent reads, is no file of theirs.
pub(super) fn runs(card: &Card) -> String {
    card.trigger
        .as_ref()
        .map(Trigger::lines)
        .unwrap_or_default()
}
