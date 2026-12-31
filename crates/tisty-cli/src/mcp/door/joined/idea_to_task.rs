use serde_json::Value;
use tisty_core::Paths;

use crate::mcp::documents::ideas::made_a_task;
use crate::mcp::kept::asked::Takes;
use crate::mcp::kept::refused::Refused;
use crate::mcp::tasks::chores;

pub(in crate::mcp) fn propose(
    paths: &Paths,
    taken: Option<&Takes>,
    args: &Value,
) -> Result<Value, Refused> {
    chores::propose(paths, taken, args, made_a_task)
}
