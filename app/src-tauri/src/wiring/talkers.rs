use std::path::{Path, PathBuf};

use super::here;

/// The very file a command runs: that file when it is said whole, and otherwise what the person's own terminal would find.
pub fn found(command: &str) -> Option<PathBuf> {
    let said = Path::new(command);
    if said.is_absolute() {
        return said.is_file().then(|| said.to_path_buf());
    }
    // One said halfway would hang from wherever Tisty happens to run.
    if command.contains(['/', '\\', ':']) || command.trim().is_empty() {
        return None;
    }
    here()?.on_path(command).filter(|at| at.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::found;

    #[test]
    fn a_program_is_found_by_its_name_or_by_where_it_is_and_never_halfway() {
        let this = std::env::current_exe().unwrap();
        assert_eq!(found(&this.to_string_lossy()), Some(this.clone()));
        let gone = this.with_file_name("no-such-program");
        assert_eq!(found(&gone.to_string_lossy()), None);
        for halfway in ["./mine", "tools/mine", "..\\mine", "", " "] {
            assert_eq!(found(halfway), None, "{halfway}");
        }
        assert_eq!(found("definitely-not-a-program-tisty"), None);
        assert!(["cmd", "sh"].into_iter().any(|one| found(one).is_some()));
    }
}
