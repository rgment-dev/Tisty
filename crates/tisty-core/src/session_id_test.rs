use super::*;

const UUID: &str = "0f8e2c1a-1111-4222-8333-944455556666";
const UUID_OF_36_BYTES_WITH_ONE_WIDE_LETTER: &str = "é8e2c1a-1111-4222-8333-944455556666";
const LOOSE_CLIENTS: [&str; 6] = ["cursor", "qwen", "factory", "opencode", "devin", "someone"];

fn every_client() -> impl Iterator<Item = &'static str> {
    UUID_CLIENTS.into_iter().chain(LOOSE_CLIENTS)
}

#[test]
fn no_client_takes_an_id_that_could_pass_for_anything_but_an_id() {
    assert_eq!(UUID_OF_36_BYTES_WITH_ONE_WIDE_LETTER.len(), UUID_LEN);
    let written = [
        "",
        " ",
        " ses_abc",
        "ses_abc ",
        "ses abc",
        "ses_abc\n",
        "\nses_abc",
        "--dangerously-skip-permissions",
        "-r",
        "_abc",
        "abc;ls",
        "abc&ls",
        "abc|ls",
        "abc`ls`",
        "abc$(ls)",
        "abc\"",
        "abc'",
        "abc%PATH%",
        "abc^",
        "abc=1",
        "abc/def",
        "abc\\def",
        "..",
        "../abc",
        "abc.def",
        "abc\0",
        "s\u{e9}ance",
        "\u{ff41}bc",
        "abc\u{663}",
        "\u{2013}r",
        "abc\u{2011}1",
        "{0f8e2c1a-1111-4222-8333-944455556666}",
        "urn:uuid:0f8e2c1a-1111-4222-8333-944455556666",
        "0f8e2c1a-1111-4222-8333-944455556666 --flag",
        "0f8e2c1a-1111-4222-8333-944455556666\n",
        " 0f8e2c1a-1111-4222-8333-944455556666",
        UUID_OF_36_BYTES_WITH_ONE_WIDE_LETTER,
    ];
    let too_long = "a".repeat(LOOSE_AT_MOST + 1);
    for said in written.into_iter().chain([too_long.as_str()]) {
        for client in every_client() {
            assert_eq!(SessionId::read(client, said), None, "{client}: {said:?}");
        }
    }
}

#[test]
fn a_client_that_names_sessions_by_uuid_takes_no_other_shape() {
    for said in [
        "abc123",
        "ses_abc-1",
        "0f8e2c1a111142228333944455556666",
        "0f8e2c1a1-111-4222-8333-944455556666",
        "0f8e2c1a-1111-4222-8333-94445555666-",
        "0f8e2c1a-1111-4222-8333-94445555666",
        "0f8e2c1a-1111-4222-8333-9444555566667",
        "0f8e2c1g-1111-4222-8333-944455556666",
        "0f8e2c1a_1111_4222_8333_944455556666",
    ] {
        for client in UUID_CLIENTS {
            assert_eq!(SessionId::read(client, said), None, "{client}: {said:?}");
        }
    }
}

#[test]
fn every_client_keeps_a_uuid_exactly_as_it_was_written() {
    for said in [UUID, &UUID.to_uppercase()] {
        for client in every_client() {
            let read = SessionId::read(client, said);
            assert_eq!(read.as_ref().map(SessionId::as_str), Some(said), "{client}");
        }
    }
}

#[test]
fn a_client_with_ids_of_its_own_may_write_them_in_any_plain_way() {
    let longest = "a".repeat(LOOSE_AT_MOST);
    for said in ["ses_abc-1", "A", "7", "ABC_def", longest.as_str()] {
        for client in LOOSE_CLIENTS {
            let read = SessionId::read(client, said);
            assert_eq!(read.as_ref().map(SessionId::as_str), Some(said), "{client}");
        }
    }
}

#[test]
fn a_key_is_no_session_of_any_client() {
    for said in [
        "ghp_abcdefghijklmnopqrstuvwxyz0123456789",
        "sk-abcdefghijklmnopqrstuvwxyz0123456789",
    ] {
        for client in every_client() {
            assert_eq!(SessionId::read(client, said), None, "{client}: {said}");
        }
    }
}
