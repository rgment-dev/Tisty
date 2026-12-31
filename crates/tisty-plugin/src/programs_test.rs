use super::*;

#[test]
fn a_program_is_told_by_its_ending_whatever_it_holds() {
    for path in [
        "setup.exe",
        "bin/Setup.EXE",
        "lib/libone.so",
        "lib/one.dylib",
        "one.node",
        "one.MSI",
    ] {
        assert!(is_program(path, b"words"), "{path}");
    }
}

#[test]
fn a_program_is_told_by_how_it_begins_whatever_it_is_called() {
    let windows = [b"MZ\x90\0".as_slice(), &[0; 60]].concat();
    for bytes in [
        windows.as_slice(),
        b"\x7fELF\x02\x01",
        b"\xcf\xfa\xed\xfe\x0c",
        b"\xca\xfe\xba\xbe\0\0",
    ] {
        assert!(is_program("picture.png", bytes));
        assert!(is_program("README", bytes));
    }
}

#[test]
fn a_script_in_text_web_assembly_and_words_that_begin_alike_are_no_program() {
    for (path, bytes) in [
        ("run.ps1", b"Write-Output 1".as_slice()),
        ("run.sh", b"#!/bin/sh\necho 1"),
        ("one.wasm", b"\0asm\x01\0\0\0"),
        ("one.js", b"MZ=1;export{MZ}"),
        ("short.txt", b"MZ"),
        ("exe", b"words"),
        ("so.md", b"words"),
        ("empty.txt", b""),
    ] {
        assert!(!is_program(path, bytes), "{path}");
    }
}
