use super::*;

const REST: &str = "run-script --name notes:s.sh:a";

fn all(program: &str) -> Written {
    written(program, "notes:s.sh:a")
}

#[test]
fn each_shell_reads_the_program_as_one_word() {
    let plain = all(r"C:\Program Files\Tisty\tisty.exe");
    assert_eq!(
        plain,
        Written {
            cmd: Some(format!(r#""C:\Program Files\Tisty\tisty.exe" {REST}"#)),
            powershell: format!(r"{BEGINS}; & 'C:\Program Files\Tisty\tisty.exe' {REST}; {ENDS}"),
            sh: format!(r"'C:\Program Files\Tisty\tisty.exe' {REST}"),
        }
    );

    let odd = all("/a (b)/Iñaki's ’$HOME`/tisty");
    assert_eq!(
        odd.cmd.unwrap(),
        format!("@\"/a (b)/Iñaki's ’$HOME`/tisty\" {REST}")
    );
    let powershell = format!("{BEGINS}; & '/a (b)/Iñaki''s ’’$HOME`/tisty' {REST}; {ENDS}");
    assert_eq!(odd.powershell, powershell);
    assert_eq!(odd.sh, format!(r"'/a (b)/Iñaki'\''s ’$HOME`/tisty' {REST}"));
}

#[test]
fn inside_more_words_powershell_goes_on_after_the_script() {
    let program = r"C:\Program Files\Tisty\tisty.exe";
    let within = within_powershell(program, "notes:s.sh:a");
    assert_eq!(within, format!("{BEGINS}; & '{program}' {REST}"));
}

#[test]
fn a_path_that_cmd_would_cut_starts_with_no_quote() {
    for path in [r"C:\Tools,v2\t.exe", r"C:\a=b\t.exe", r"\\nas\a;b\t.exe"] {
        assert_eq!(all(path).cmd.unwrap(), format!("@\"{path}\" {REST}"));
    }
}

#[test]
fn a_path_that_cmd_would_change_has_no_line_for_it() {
    for path in [r"C:\%TEMP%\tisty.exe", "/a\"b/tisty", "/a\nb/tisty"] {
        assert_eq!(all(path).cmd, None, "{path}");
    }
}
