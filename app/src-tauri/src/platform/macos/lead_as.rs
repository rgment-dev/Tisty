use std::io::Result;
use std::path::PathBuf;

/// The program that is the guard, and how it is told to be: Tisty itself, which knows by what it finds around it.
#[cfg(not(test))]
pub fn guard() -> Result<(PathBuf, &'static [&'static str])> {
    Ok((std::env::current_exe()?, &[]))
}

/// The test program, or the Tisty that was built beside it when the tests are told where it is.
#[cfg(test)]
pub fn guard() -> Result<(PathBuf, &'static [&'static str])> {
    const PART: &[&str] = &[
        "--exact",
        "platform::system::lead::tests::standing_guard",
        "--ignored",
        "--nocapture",
    ];
    match std::env::var_os("TISTY_REAL_GUARD") {
        Some(real) => Ok((real.into(), &[])),
        None => Ok((std::env::current_exe()?, PART)),
    }
}
