use tisty_core::Paths;

// Off unless the person turned on community plugins on this computer, in Settings › Plugins.
pub(crate) fn community_on(paths: &Paths) -> bool {
    community_said(paths) == Some(true)
}

/// The same, or none when the settings do not read now.
pub(crate) fn community_said(paths: &Paths) -> Option<bool> {
    let config = tisty_core::Config::load(&paths.config_file()).ok()?;
    Some(config.is_some_and(|config| config.community_plugins()))
}
