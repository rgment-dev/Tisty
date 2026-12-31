use serde_json::Value;
use tisty_core::Paths;

use crate::mcp::documents::papers::reading::export_doc;
use crate::mcp::kept::asked::text;
use crate::mcp::kept::refused::Refused;
use crate::mcp::tasks::note_files::export_task;

pub(in crate::mcp) fn export(paths: &Paths, args: &Value) -> Result<Value, Refused> {
    if let Some(task) = text(args, "task") {
        if text(args, "doc").is_some() {
            return Err(Refused::Tool(
                "exporting takes a `doc` or a `task`, not both: one folder is written for one of them."
                    .into(),
            ));
        }
        return export_task(paths, args, &task);
    }
    export_doc(paths, args)
}
