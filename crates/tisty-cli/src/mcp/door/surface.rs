mod arguments;
mod document_calls;
mod task_calls;
mod workspace_calls;

use serde_json::Value;
use tisty_core::Paths;

use super::super::Refused;
use super::super::asked::Takes;
pub(in crate::mcp) use super::super::kept::merging::merge_answers;
use super::super::looking::catch_up;
use super::super::papers::writing::write_doc;
use super::joined::idea_to_task::propose;
use super::joined::linked_writing::spoken;
use document_calls::{doc_annotate, doc_edit, doc_edit_table, doc_organize, file_transfer};
use task_calls::{task_edit_steps, task_note, task_resolve, task_update};
use workspace_calls::{workspace_help, workspace_read, workspace_search};

pub(in crate::mcp) fn dispatch(
    paths: &Paths,
    name: &str,
    args: Value,
    taken: Option<&Takes>,
) -> Result<Value, Refused> {
    match name {
        "workspace_resume" => catch_up(paths, &args),
        "workspace_search" => workspace_search(paths, &args),
        "workspace_read" => workspace_read(paths, &args),
        "workspace_help" => workspace_help(paths, &args),
        "task_create" => spoken(paths, name, &args, "description", |args| {
            propose(paths, taken, args)
        }),
        "task_update" => {
            super::super::tending::task_update(paths, &args, |args| task_update(paths, args))
        }
        "task_edit_steps" => task_edit_steps(paths, &args),
        "task_note" => task_note(paths, &args),
        "task_resolve" => task_resolve(paths, &args),
        "doc_create" => spoken(paths, name, &args, "body", |args| write_doc(paths, args)),
        "doc_edit" => doc_edit(paths, &args),
        "doc_edit_table" => doc_edit_table(paths, &args),
        "doc_organize" => doc_organize(paths, &args),
        "doc_annotate" => doc_annotate(paths, &args),
        "file_transfer" => file_transfer(paths, &args),
        _ => Err(Refused::Protocol(-32602, format!("unknown tool: {name}"))),
    }
}
