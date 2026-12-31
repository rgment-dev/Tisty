use super::*;

#[test]
fn a_file_is_the_same_on_every_system_and_its_name_is_not_said() {
    let one = file("one.example/m/out", "ana/Caf\u{e9}.md");
    assert_eq!(one, file("one.example/m/out", "Ana/cafe\u{301}.MD"));
    assert_ne!(one, file("one.example/n/out", "ana/Caf\u{e9}.md"));
    assert_ne!(one, file("one.example/m/out", "Caf\u{e9}.md"));
    assert!(one.bytes().all(|byte| byte.is_ascii_hexdigit()), "{one}");
}
