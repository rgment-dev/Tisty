use std::path::Path;

/// What a plugin's page may load and reach, where `own` is the address of its folder, closing slash included, `lent` that of
/// the files it may only show or play, and `frames` the one place it may put in a frame, if any.
pub fn policy(own: &str, lent: Option<&str>, frames: Option<&str>) -> String {
    let lent = lent.map(|one| format!(" {one}")).unwrap_or_default();
    let frames = frames.unwrap_or("'none'");
    format!(
        "default-src 'none'; script-src {own} 'wasm-unsafe-eval'; worker-src blob:; style-src {own} 'unsafe-inline'; img-src {own}{lent} data: blob:; font-src {own}; media-src {own}{lent} blob:; connect-src {own}; frame-src {frames}; form-action 'none'; base-uri 'none'; object-src 'none'; webrtc 'block'; sandbox allow-scripts"
    )
}

/// What a folder or a file has to be called for a plugin's page to be given it.
pub fn segment_well_formed(segment: &str) -> bool {
    !segment.is_empty()
        && !segment.starts_with('.')
        && segment
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// The headers every file of a plugin is served with: Tisty's own, and those `tisty-check-plugin` loads it under.
pub fn headers(policy: &str, file: &Path) -> [(&'static str, String); 6] {
    [
        ("Content-Type", kind(file).to_owned()),
        ("Content-Security-Policy", policy.to_owned()),
        ("Access-Control-Allow-Origin", "*".to_owned()),
        ("X-Content-Type-Options", "nosniff".to_owned()),
        ("Referrer-Policy", "no-referrer".to_owned()),
        ("Cache-Control", "no-store".to_owned()),
    ]
}

/// Every ending a plugin's file is told apart by.
pub const ENDINGS: &[&str] = &[
    "html", "js", "mjs", "css", "json", "wasm", "svg", "png", "jpg", "jpeg", "gif", "webp", "woff",
    "woff2", "ttf", "txt", "md",
];

fn kind(file: &Path) -> &'static str {
    match file
        .extension()
        .and_then(|one| one.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        Some("txt" | "md") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
