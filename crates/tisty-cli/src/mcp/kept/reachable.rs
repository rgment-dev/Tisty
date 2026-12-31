use tisty_core::Paths;
use tisty_core::api::mcp::agent;

use super::refused::Refused;

// Saying nothing is there outside the reachable folders would tell what exists anywhere on the disk.
pub(in crate::mcp) fn nothing_there(asked: &std::path::Path) -> bool {
    if asked.exists() {
        return false;
    }
    let roots = agent::reachable();
    asked
        .ancestors()
        .skip(1)
        .filter(|up| !up.as_os_str().is_empty())
        .find_map(|up| up.canonicalize().ok())
        .is_some_and(|up| roots.iter().any(|root| up.starts_with(root)))
}

pub(in crate::mcp) fn reachable_or(
    paths: &Paths,
    said: &str,
    asked: &std::path::Path,
    doing: &str,
) -> Result<std::path::PathBuf, Refused> {
    agent::may_reach(asked, paths).map_err(|_| {
        if nothing_there(asked) {
            return Refused::Tool(format!(
                "nothing is at {said:?}, so nothing was done. Check the name and the folder: \
                 the folder it would be in is one an assistant may reach."
            ));
        }
        Refused::Tool(format!(
            "{said:?} is not somewhere an assistant may {doing}. Those are the person's {} \
             folders, and the temporary folder.",
            agent::reachable()
                .iter()
                .skip(1)
                .filter_map(|one| one
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned()))
                .collect::<Vec<_>>()
                .join(", ")
        ))
    })
}
