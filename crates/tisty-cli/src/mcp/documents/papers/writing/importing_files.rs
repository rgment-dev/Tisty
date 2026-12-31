use serde_json::Value;

use tisty_core::Paths;
use tisty_core::api::documents::attach;
use tisty_core::api::documents::beside::{self, Carried};
use tisty_core::api::mcp::agent;

pub(in super::super) fn beside_the_file(
    paths: &Paths,
    from: &std::path::Path,
    body: &str,
) -> (String, Carried) {
    let mut reach = |at: &std::path::Path| {
        agent::may_reach(at, paths)
            .map_err(|_| "it is not somewhere an assistant may take files from".to_string())
    };
    beside::brought(
        paths,
        from,
        body,
        &mut beside::Way {
            reach: &mut reach,
            outside: ", or bring the file in on its own afterwards with `file_transfer` (`action: \"attach\"`)",
            notes: true,
            came: attach::Via::Imported,
        },
    )
}

pub(in super::super) fn said_of(written: &Value) -> String {
    written["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}
