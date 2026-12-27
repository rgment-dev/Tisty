use std::path::Path;

use tisty_share_proto::cloud::CloudKey;

const PAST_KEY: &str = "past-key";

/// Kept when a machine takes a later key of a cloud than the one it had: the log goes on naming that one until the new
/// key reads what the others wrote since.
pub fn went_on(
    home: &Path,
    cloud: &str,
    logged: Option<&str>,
    (was, key): (&CloudKey, &CloudKey),
) -> std::io::Result<()> {
    let Some(logged) = logged.filter(|_| key.turned() > was.turned()) else {
        return Ok(());
    };
    match was.named_for(cloud) == logged || is_past(home, logged) {
        true => tisty_core::store::write_atomic(&home.join(PAST_KEY), logged.as_bytes())
            .map_err(std::io::Error::other),
        false => Ok(()),
    }
}

/// Whether the key the log names is one this machine already left for a later one.
pub fn is_past(home: &Path, logged: &str) -> bool {
    std::fs::read_to_string(home.join(PAST_KEY)).is_ok_and(|past| past == logged)
}

#[cfg(test)]
#[path = "past_key_test.rs"]
mod tests;
