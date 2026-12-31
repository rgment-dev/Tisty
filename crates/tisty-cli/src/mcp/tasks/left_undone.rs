use tisty_core::Task;

use crate::mcp::kept::refused::Refused;

const UNTICKED_NAMED: usize = 5;

/// A mark beside an unticked checklist reads as work nobody did.
pub(in crate::mcp) fn unticked(task: &Task, own: bool) -> Option<Refused> {
    let left: Vec<&str> = task
        .steps
        .iter()
        .filter(|step| step.open())
        .map(|step| step.text.trim())
        .collect();
    if left.is_empty() {
        return None;
    }
    let mut named: Vec<String> = left
        .iter()
        .take(UNTICKED_NAMED)
        .map(|one| format!("{:?}", one.chars().take(80).collect::<String>()))
        .collect();
    if left.len() > UNTICKED_NAMED {
        named.push(format!("and {} more", left.len() - UNTICKED_NAMED));
    }
    let next = match own {
        true => {
            "A step only the person can do — trying it by hand, a real device, publishing, \
             merging, deciding — is theirs: hand it over with `task_edit_steps` (`action: \"remove\"`, \
             `to_person: true`), then `task_resolve` (`outcome: \"done\"`)."
        }
        false => {
            "It is the person's task: a `task_edit_steps` (`action: \"tick\"`) of yours on a step \
             gives your word, and the steps you did not do stay theirs, so say what you did with \
             `task_note` instead."
        }
    };
    Some(Refused::Tool(format!(
        "{:?} still has {} step(s) unticked: {}. Tick the ones you did with `task_edit_steps`. \
         {next} One that will not be done: `task_edit_steps` (`action: \"discard\"`, `why`); it \
         stays in sight.{}",
        task.title,
        left.len(),
        named.join(", "),
        records_open(task)
    )))
}

/// A record handed on with no step left has no step open to say it: the task names it instead.
fn records_open(task: &Task) -> String {
    let open: Vec<String> = task
        .records
        .iter()
        .filter(|one| one.stage.open())
        .map(|one| {
            let kind = match one.kind {
                tisty_core::model::RecordKind::Pr if one.is_branch() => "branch",
                tisty_core::model::RecordKind::Pr => "pull request",
                tisty_core::model::RecordKind::Issue => "issue",
                tisty_core::model::RecordKind::Pending => "pending item",
            };
            let stage = serde_json::to_value(one.stage)
                .ok()
                .and_then(|said| said.as_str().map(str::to_string))
                .unwrap_or_default();
            format!(
                "{kind} {:?} ({stage})",
                one.title.chars().take(80).collect::<String>()
            )
        })
        .collect();
    let all = open.len();
    if all == 0 {
        return String::new();
    }
    let mut named: Vec<String> = open.into_iter().take(UNTICKED_NAMED).collect();
    if all > UNTICKED_NAMED {
        named.push(format!("and {} more", all - UNTICKED_NAMED));
    }
    format!(" Still open on it: {}.", named.join(", "))
}
