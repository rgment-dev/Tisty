use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION_TYPE, TOKEN_QUERY, TokenElevationType,
    TokenElevationTypeFull,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Whether the person let this process past their usual reach. An account that has only the full reach was let past none.
#[allow(unsafe_code)]
pub fn elevated() -> std::io::Result<bool> {
    let mut token = HANDLE::default();
    let mut said = TOKEN_ELEVATION_TYPE::default();
    let size = std::mem::size_of::<TOKEN_ELEVATION_TYPE>() as u32;
    let mut written = 0;
    // SAFETY: the token is ours from the first call to the last, and the answer is written into a local of its own size.
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token)?;
        let asked = GetTokenInformation(
            token,
            TokenElevationType,
            Some((&raw mut said).cast()),
            size,
            &raw mut written,
        );
        let _ = CloseHandle(token);
        asked?;
    }
    Ok(said == TokenElevationTypeFull)
}
