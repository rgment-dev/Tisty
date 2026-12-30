use serde::{Deserialize, Serialize};

use super::ScriptState;
use crate::calls::things::Outcome;
use crate::calls::{Call, Few, Listed, Text};

pub const MOST_EARLIER: usize = 50;
pub const LONGEST_EARLIER: usize = 200;

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ProcessesListEarlier {}

/// A script the person approved in a Tisty before 1.1, when only Tisty put them where other programs call them. Which plugin asked for it was not kept.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct EarlierScript {
    /// What processes.dropEarlier names it by. Two of the same name, one in a Linux distribution, have each their own.
    pub earlier: String,
    /// Its name.
    pub script: String,
    /// The Linux distribution of WSL it runs in, by its name, or null when it runs on this computer.
    pub distro: Option<String>,
    /// The programs it was approved for, as the person knows them.
    pub programs: Vec<String>,
    /// How long it may take, in seconds, or null when that cannot be read.
    pub seconds: Option<u32>,
    /// Whether a call would run it now.
    pub state: ScriptState,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ProcessesDropEarlier {
    /// Which ones, as processes.listEarlier names them. The person says yes to all of them at once, and to no other.
    pub scripts: Few<Text<LONGEST_EARLIER>, MOST_EARLIER>,
    /// Whether something else is already in the place of each. Then only the approval goes, and one a program still calls stays. Left out, Tisty also takes out of the files of those programs what calls them, and on this computer it puts back there what the person had before.
    #[serde(default)]
    pub replaced: bool,
}

/// How one of them ended.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct EarlierEnd {
    /// Which one, as it was named.
    pub earlier: String,
    /// Whether its approval is gone. When it is not, it goes on running as before: a program calls it still, it changed meanwhile, or a file could not be read or written.
    pub dropped: bool,
}

/// How a request to take back earlier scripts ended.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct EarlierDropped {
    /// How it ended. It is done when the person said yes, though one of them may have stayed.
    pub answer: Outcome,
    /// Each one, in the order they were named. None when the person said no.
    pub items: Vec<EarlierEnd>,
}

impl Call for ProcessesListEarlier {
    const NAME: &'static str = "processes.listEarlier";
    type Value = Listed<EarlierScript>;
}

impl Call for ProcessesDropEarlier {
    const NAME: &'static str = "processes.dropEarlier";
    type Value = EarlierDropped;
}
