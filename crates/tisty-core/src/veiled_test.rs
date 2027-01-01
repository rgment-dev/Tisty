use super::*;
use crate::agent::secrets_in;

const TOKEN: &str = "ghp_FAKEsecretTOKEN1234567890abcdefgh";

fn seal() -> Seal {
    Seal::new([7; 32], "place/notes.md")
}

fn hid(text: &str) -> Veiled {
    veiled(text, Hides::Known, &seal())
}

fn names(said: &Veiled) -> Vec<&str> {
    said.found.iter().map(|one| one.named.as_str()).collect()
}

fn pem(kind: &str, end: bool) -> String {
    let dashes = "-".repeat(5);
    let row = format!("{}Qz09+/=a", "MIIEvQIB".repeat(8));
    let tail = match end {
        true => format!("{dashes}END {kind}{dashes}"),
        false => String::new(),
    };
    format!("{dashes}BEGIN {kind}{dashes}\n{row}\n{row}\n{tail}")
}

#[test]
fn each_secret_goes_under_a_mark_and_is_told_by_name_and_line() {
    let said = hid(&format!(
        "# Notes\nDB_PASSWORD=Tr0ub4dor3xK\nSMTP_PASSWORD=h4nsel4ndGretel\nsee {TOKEN} here\n"
    ));

    assert_eq!(names(&said), ["DB_PASSWORD", "SMTP_PASSWORD", "ghp_"]);
    assert_eq!(
        said.found.iter().map(|one| one.line).collect::<Vec<_>>(),
        [2, 3, 4]
    );
    for gone in ["Tr0ub4dor3xK", "h4nsel4ndGretel", TOKEN] {
        assert!(!said.text.contains(gone), "{}", said.text);
    }
    assert!(said.text.starts_with("# Notes\nDB_PASSWORD=••••••••"));
    assert!(said.text.ends_with(" here\n"));
    assert!(holds_a_mark(&said.text));
}

#[test]
fn a_text_with_no_secret_is_left_as_it_is() {
    for clean in [
        "",
        "Su clave de contacto PGP: 0xAB12CD34.",
        "API_TOKEN=${API_TOKEN}\nMAX_TOKENS=1048576\n",
        "https://example.com/api?code=200&key=value&session=fall",
        "{\"author\":\"juan2024perez\",\"hotkey\":\"Ctrl+Shift+Alt+F12+Something9\"}",
        "{\"signature\":\"EqRkCkYIBRgCKkBabcDEF1234567890ghiJKL\",\"author_check\":\"abcDEF1234567890abcDEF1234567890\"}",
        "-----BEGIN CERTIFICATE-----\nMIIEvQIBADANBgkqhkiG9w0B\n-----END CERTIFICATE-----\n",
    ] {
        let said = hid(clean);
        assert_eq!(said.text, clean);
        assert!(said.found.is_empty(), "{clean}");
        assert!(!holds_a_mark(&said.text));
    }
}

#[test]
fn dots_typed_by_hand_are_no_mark() {
    for typed in [
        "••••••••",
        "••••••••4f2k9q7m1x3c5v8w",
        "•••••••••••••••• 0000000000000000",
        "••••••••4f2k",
        "••••••••ñandú y pingüino",
    ] {
        assert!(!holds_a_mark(typed), "{typed}");
    }
}

#[test]
fn the_same_text_of_the_same_place_reads_the_same_twice() {
    let text = format!("one {TOKEN}\ntwo PASSWORD=Tr0ub4dor3xK\n");
    assert_eq!(hid(&text), hid(&text));
}

#[test]
fn a_mark_says_nothing_of_what_it_hides() {
    let one = hid("PASSWORD=Tr0ub4dor3xK");
    let other = hid("PASSWORD=h4nsel4ndGretel");
    assert_eq!(one.text, other.text);

    let elsewhere = veiled(
        "PASSWORD=Tr0ub4dor3xK",
        Hides::Known,
        &Seal::new([7; 32], "place/other.md"),
    );
    assert_ne!(one.text, elsewhere.text);
}

#[test]
fn a_mark_is_known_on_a_computer_that_did_not_give_it() {
    let theirs = Seal::new([9; 32], "another computer");
    let said = veiled(TOKEN, Hides::Known, &theirs);
    assert!(holds_a_mark(&format!(
        "pasted into a document: {}.",
        said.text
    )));
}

#[test]
fn what_is_hidden_already_stays_as_it_is() {
    let once = hid(&format!("API_KEY={TOKEN}\nPASSWORD: Tr0ub4dor3xK\n"));
    let twice = hid(&once.text);
    assert_eq!(twice.text, once.text);
    assert!(twice.found.is_empty());
}

#[test]
fn secrets_inside_an_object_of_one_line_go_and_the_object_still_reads() {
    let line = serde_json::json!({
        "password": "Tr0ub4dor3xK",
        "said": "export DB_PASSWORD=h4nsel4ndGretel\ncurl -H 'Authorization: Bearer abcDEF123456ghiJKL789012mno' https://u:p4ssw0rdLarga@host.example.com/x?token=abcDEF1234567890",
        "nested": "{\"api_key\":\"abcDEF1234567890\"}",
        "kept": "words",
    })
    .to_string();

    let said = hid(&line);

    for gone in [
        "Tr0ub4dor3xK",
        "h4nsel4ndGretel",
        "abcDEF1234",
        "p4ssw0rdLarga",
    ] {
        assert!(!said.text.contains(gone), "{gone}: {}", said.text);
    }
    let read: serde_json::Value = serde_json::from_str(&said.text).unwrap();
    assert_eq!(read["kept"], "words");
    assert!(
        read["said"]
            .as_str()
            .unwrap()
            .contains("host.example.com/x")
    );
}

#[test]
fn a_link_that_lost_its_secret_holds_a_mark_too() {
    for link in [
        "https://github.com/acme/ci?token=ghs_FAKEtokenInLink0987654321",
        concat!("postgres:", "//admin:Tr0ub4dor3xK@db.example.com:5432/shop"),
        "https://hooks.slack.com/services/T00000000/B00000000/abcdEFGH1234",
    ] {
        let said = hid(&format!("see {link} now"));
        assert!(holds_a_mark(&said.text), "{}", said.text);
        assert!(said.text.ends_with(" now"), "{}", said.text);
    }
}

#[test]
fn a_private_key_goes_whole_and_the_words_around_it_stay() {
    for end in [true, false] {
        let key = pem("RSA PRIVATE KEY", end);
        let said = hid(&format!("before\n{key}\nafter all of it\n"));
        assert!(said.text.starts_with("before\n••••••••"), "{}", said.text);
        assert!(said.text.ends_with("\nafter all of it\n"), "{}", said.text);
        assert!(!said.text.contains("MIIEvQIB"), "{}", said.text);
        assert_eq!(names(&said), ["PRIVATE KEY"]);
    }
}

#[test]
fn a_private_key_inside_a_string_leaves_the_object_whole() {
    for end in [true, false] {
        let line = serde_json::json!({ "said": pem("PRIVATE KEY", end), "kept": "words" });
        let said = hid(&line.to_string());
        assert!(!said.text.contains("MIIEvQIB"), "{}", said.text);
        let read: serde_json::Value = serde_json::from_str(&said.text).unwrap();
        assert_eq!(read["kept"], "words");
    }
}

#[test]
fn a_key_that_would_fall_between_two_parts_is_hidden_before_it_is_cut() {
    let text = format!("{}{TOKEN} end", "word ".repeat(2_000));
    let said = hid(&text).text;
    let at = said.floor_char_boundary(10_010);
    let (one, other) = said.split_at(at);
    for part in [one, other] {
        assert!(!part.contains("FAKE") && !part.contains("TOKEN"));
    }
}

#[test]
fn a_file_of_variables_hides_every_value() {
    for name in [
        ".env",
        ".env.local",
        "production.ENV",
        ".ENV",
        ".envrc",
        ".env_local",
        ".env-prod",
        "app.env.local",
        "shop/.env",
        "shop\\.env.production",
    ] {
        assert_eq!(Hides::of(name), Hides::Every, "{name}");
    }
    for name in [
        "env",
        "environment.md",
        "notes.env.md",
        ".env/notes.md",
        ".environment",
    ] {
        assert_eq!(Hides::of(name), Hides::Known, "{name}");
    }

    let text = "# Shop\nPORT=3000\nexport NAME=\"two words\" # a note\n#OLD=plainvalue\nLONG=\"first\nsecond \\\" third\nlast\"\nEMPTY=\nloose\nAFTER='x'\n";
    let said = veiled(text, Hides::Every, &seal());

    assert_eq!(
        names(&said),
        ["PORT", "NAME", "OLD", "LONG", "", "AFTER"],
        "{}",
        said.text
    );
    for gone in [
        "3000",
        "two words",
        "plainvalue",
        "first",
        "second",
        "last",
        "loose",
        "'x'",
    ] {
        assert!(!said.text.contains(gone), "{gone}: {}", said.text);
    }
    assert!(said.text.starts_with("# Shop\nPORT=••••••••"));
    assert!(said.text.contains("\nEMPTY=\n"));
    assert_eq!(said.found.last().unwrap().line, 10);
}

#[test]
fn four_megabytes_in_lines_are_hidden_in_one_go() {
    let line = serde_json::json!({
        "type": "said", "text": "some words and https://example.com/a?b=c ".repeat(20),
    })
    .to_string();
    let mut text = format!("{line}\n").repeat(4 * 1024 * 1024 / line.len());
    text.push_str(TOKEN);

    let began = std::time::Instant::now();
    let said = hid(&text);

    assert_eq!(names(&said), ["ghp_"]);
    assert!(began.elapsed().as_secs() < 30, "{:?}", began.elapsed());
}

fn dashed(said: &str) -> String {
    let dashes = "-".repeat(5);
    format!("{dashes}{said}{dashes}")
}

const ROW: &str = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC7VJTUt9Us8cKj";

// Each text with what must not be left of it.
fn attacks() -> Vec<(String, Vec<&'static str>)> {
    let open = dashed("BEGIN PRIVATE KEY");
    let shut = dashed("END PRIVATE KEY");
    let rsa = dashed("BEGIN RSA PRIVATE KEY");
    let half: String = ROW.chars().take(32).collect();
    let mut all: Vec<(String, Vec<&'static str>)> = vec![
        (format!("{open}\n{ROW}\n{ROW}"), vec!["MIIEvQ"]),
        (format!("{rsa}\nProc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,0A1B2C\n\n{ROW}\n{ROW}\n"), vec!["MIIEvQ"]),
        (format!("{rsa}\nVersion: 1\nComment: mine\n\n{ROW}\nabc=\n"), vec!["MIIEvQ", "abc="]),
        (format!("   1→{open}\n   2→{ROW}\n   3→{ROW}\n"), vec!["MIIEvQ"]),
        (format!("{open}<br>{ROW}<br>{ROW}"), vec!["MIIEvQ"]),
        (format!("\t{open}\n\t{ROW}\n\t{ROW}\n"), vec!["MIIEvQ"]),
        (format!("[\n  \"{open}\",\n  \"{ROW}\",\n  \"{ROW}\"\n]"), vec!["MIIEvQ"]),
        (format!("- {open}\n- {ROW}\n- {ROW}\n"), vec!["MIIEvQ"]),
        (format!("> {open}\n> {ROW}\n> {ROW}\n> {shut}\n"), vec!["MIIEvQ"]),
        (format!("{open}\n{half}\n{half}\n"), vec!["MIIEvQ"]),
        (format!("{open} {ROW} {ROW} {shut} after"), vec!["MIIEvQ"]),
        (serde_json::json!({ "a": format!("{open}\n{ROW}\n{ROW}"), "b": 1 }).to_string(), vec!["MIIEvQ"]),
        (serde_json::json!({ "a": serde_json::json!({ "k": format!("{open}\n{ROW}\n{shut}\n") }).to_string() }).to_string(), vec!["MIIEvQ"]),
        (format!("---- BEGIN SSH2 ENCRYPTED PRIVATE KEY ----\nComment: \"mine\"\n{ROW}\n---- END SSH2 ENCRYPTED PRIVATE KEY ----\n"), vec!["MIIEvQ"]),
        (format!("PuTTY-User-Key-File-2: ssh-rsa\nPrivate-Lines: 2\n{ROW}\n{ROW}\nPrivate-MAC: ab\n"), vec!["MIIEvQ"]),
        (format!("const k =\n  \"{open}\\n\" +\n  \"{ROW}\\n\" +\n  \"{ROW}\\n\" +\n  \"{shut}\\n\";\n"), vec!["MIIEvQ"]),
        (format!("'{open}\\n'\n'{ROW}\\n'\n'{ROW}\\n'\n"), vec!["MIIEvQ"]),
        ("password = \"\"\"\nmore\\nof it\nTr0ub4\n\"\"\"\n".into(), vec!["of it", "Tr0ub4"]),
        ("password: |\n  more\\nof it\n  Tr0ub4\n".into(), vec!["of it", "Tr0ub4"]),
    ];
    for before in [
        "\\n",
        "\\t",
        "\\r\\n",
        "\\\\n",
        "\\\\\\\\n",
        "\u{1b}[32m",
        "\\u001b[32m",
        "\\x1b[1;32m",
        "\\e[32m",
        "\\033[32m",
        "\\u003d",
        "%3D",
        "%22",
        "%09",
        "\\b",
        "\\f",
        "\\v",
        "&#x3D;",
        "&#61;",
        "&quot;",
        "\\u2014",
        "é",
        "•",
        "••••",
        "#",
        "=",
        "\\\"",
    ] {
        all.push((format!("said{before}{TOKEN} end"), vec!["FAKEsecret"]));
    }
    let short: &[(&str, &'static str)] = &[
        ("DB_PASS=Tr0ub4dor3xK", "Tr0ub4"),
        ("passphrase: Tr0ub4dor3xK", "Tr0ub4"),
        ("<password>Tr0ub4dor3xK</password>", "Tr0ub4"),
        (
            "<add key=\"DbPassword\" value=\"Tr0ub4dor3xK\" />",
            "Tr0ub4",
        ),
        ("<user name=\"a\" password=\"Tr0ub4dor3xK\"/>", "Tr0ub4"),
        (
            "{\"name\":\"DB_PASSWORD\",\"value\":\"Tr0ub4dor3xK\"}",
            "Tr0ub4",
        ),
        (
            "{\n  \"name\": \"DB_PASSWORD\",\n  \"value\": \"Tr0ub4dor3xK\"\n}",
            "Tr0ub4",
        ),
        (
            "env:\n  - name: DB_PASSWORD\n    value: Tr0ub4dor3xK\n",
            "Tr0ub4",
        ),
        (
            "<key>Password</key>\n<string>Tr0ub4dor3xK</string>",
            "Tr0ub4",
        ),
        (
            "password: |\n  Tr0ub4dor3xK\n  more of it\nnext: 1\n",
            "Tr0ub4",
        ),
        (
            "{\"a\":\"password: |\\n  Tr0ub4dor3xK\\nnext: 1\"}",
            "Tr0ub4",
        ),
        ("'password' => 'Tr0ub4dor3xK',", "Tr0ub4"),
        ("password := \"Tr0ub4dor3xK\"", "Tr0ub4"),
        ("cfg[\"password\"] = \"Tr0ub4dor3xK\"", "Tr0ub4"),
        ("define('DB_PASSWORD', 'Tr0ub4dor3xK');", "Tr0ub4"),
        ("password: str = \"Tr0ub4dor3xK\"", "Tr0ub4"),
        ("let password: &str = \"Tr0ub4dor3xK\";", "Tr0ub4"),
        ("tool --password Tr0ub4dor3xK --go", "Tr0ub4"),
        ("tool --password hunter2", "hunter2"),
        ("curl -u admin:Tr0ub4dor3xK https://example.com", "Tr0ub4"),
        ("machine example.com login me password hunter2", "hunter2"),
        ("| DB password | Tr0ub4dor3xK |", "Tr0ub4"),
        ("PASSWORD=$Tr0ub4dor3xK", "Tr0ub4"),
        ("Server=x;Uid=y;Password={Tr0;ub4dor3xK};Port=1", "ub4dor"),
        ("Server=x;Uid=y;Password=Tr0ub4dor3xK;Port=1", "Tr0ub4"),
        ("PASSWORD=supersecretword", "supersecretword"),
        ("password: hunter2", "hunter2"),
        ("\"password\": \"hunter2\"", "hunter2"),
        ("password = \"my dog has Tr0ub4dor fleas\"", "Tr0ub4"),
        (
            concat!("postgres:", "//admin:supersecretword@db/shop"),
            "supersecretword",
        ),
        ("postgres://admin:Tr0ub@4dor3xK@db/shop", "4dor3xK"),
        (
            "https://9f8e7d6c5b4a39281706f5e4d3c2b1a0AB@git.example.com/x",
            "9f8e7d6c",
        ),
        ("Authorization: Basic YWRtaW46VHIwdWI0ZG9y", "YWRtaW46"),
        ("Authorization: ApiKey VHIwdWI0ZG9yM3hL", "VHIwdWI0"),
        (
            concat!("-H 'Authorization: Bear", "er VHIwdWI0ZG9yM3hL'"),
            "VHIwdWI0",
        ),
        (
            "aws_secret_access_key = /AlrXUtnFEMI/K7MDENG/bPxRfiCYzT0KENabcd1",
            "AlrXUtn",
        ),
        ("x-api-key: a1b2c3d4e5f6a7b8", "a1b2c3d4"),
        ("access_token: a1b2c3d4e5f6a7b8", "a1b2c3d4"),
        ("API key: a1b2c3d4e5f6a7b8", "a1b2c3d4"),
        ("PASSWORD=Tr0ub<4dor3xK", "4dor3xK"),
        ("password: Tr0ub\\\\4dor3xK", "4dor3xK"),
        ("password: Tr0ub,4dor3xK", "4dor3xK"),
        ("password: Tr0ub&4dor3xK", "4dor3xK"),
        ("password: Tr0ub)4dor3xK", "4dor3xK"),
        ("password: Tr0'4dor3xK", "4dor3xK"),
        ("{\"password\":\"Tr0ub \\\"4dor3xK\"}", "4dor3xK"),
        (
            "password = \"\"\"Tr0ub4dor3xK\nmore of it\n\"\"\"\nnext = 1\n",
            "more of",
        ),
        ("Contraseña: Tr0ub4dor3xK", "Tr0ub4"),
        ("{\"contrase\\u00f1a\":\"Tr0ub4dor3xK\"}", "Tr0ub4"),
        (
            "https://hooks.slack.com/services/T00000000/B00000000/abcd\"x",
            "T00000000",
        ),
        ("pass=MySecret99:Zx9abcQwe", "Zx9abc"),
        ("password=Tr0ub4dor3xK&user=me", "Tr0ub4"),
    ];
    all.extend(
        short
            .iter()
            .map(|(text, gone)| ((*text).to_owned(), vec![*gone])),
    );
    all
}

#[test]
fn nothing_of_a_secret_is_left_however_it_is_written() {
    let mut left = Vec::new();
    for (text, gone) in attacks() {
        let said = hid(&text);
        if gone.iter().any(|one| said.text.contains(one)) {
            left.push(format!("{text:?}\n  -> {:?}", said.text));
        }
        for one in &said.found {
            assert!(
                !gone.iter().any(|gone| one.named.contains(gone)),
                "{}",
                one.named
            );
        }
    }
    assert!(left.is_empty(), "{}", left.join("\n"));
}

#[test]
fn a_text_in_parts_reads_the_same_as_the_whole() {
    let mut texts: Vec<String> = attacks().into_iter().map(|(text, _)| text).collect();
    texts.push(texts.join("\n"));
    texts.push(
        "A=\"one\ntwo=2\nthree\" x\nB='it\\'s\nC=3'\nD=<<EOF\nx=1\nEOF\nE=1 \\\n2\n# F=3\n".into(),
    );
    for hides in [Hides::Known, Hides::Every] {
        for text in &texts {
            let whole = veiled(text, hides, &seal());
            let lines: Vec<&str> = text.split_inclusive('\n').collect();
            for step in 1..=3 {
                let mut veiler = Veiler::new(hides, seal());
                let mut said = Veiled {
                    text: String::new(),
                    found: Vec::new(),
                };
                for part in lines.chunks(step) {
                    let part = veiler.part(&part.concat());
                    said.text.push_str(&part.text);
                    said.found.extend(part.found);
                }
                assert_eq!(said, whole);
            }
        }
    }
}

#[test]
fn hiding_what_is_hidden_changes_nothing() {
    for hides in [Hides::Known, Hides::Every] {
        for (text, _) in attacks() {
            let once = veiled(&text, hides, &seal());
            let twice = veiled(&once.text, hides, &seal());
            assert_eq!(twice.text, once.text, "{text:?}");
        }
    }
}

#[test]
fn an_object_that_loses_a_secret_still_reads() {
    let open = dashed("BEGIN PRIVATE KEY");
    let shut = dashed("END PRIVATE KEY");
    let inner = |said: &str| serde_json::json!({ "said": said, "kept": "w" }).to_string();
    let mut all = vec![
        r#"{"password":"abc\\","kept":"w"}"#.to_owned(),
        r#"{"password":"Tr0ub4dor3xK\\","kept":"w"}"#.to_owned(),
        r#"{"a":"C:\\","password":"Tr0ub4dor3xK","kept":"w"}"#.to_owned(),
        r#"{"a":"C:\\new\\password=Tr0ub4dor3xK\\","kept":"w"}"#.to_owned(),
    ];
    for said in [
        "npm_config_user_agent=\"x\" ghp_xxxxxxxxxxxxxxxxxxxxxxxx",
        "GITHUB_TOKEN=\"ghp_FAKEsecretTOKEN1234567890abcdefgh\"}",
        "see \"https://u:Tr0ub4dor3xK@example.com/x\" and 'password' : \"Tr0ub\\4dor\"",
        "password=\"Tr0ub4dor\\\"",
        "password: \"\"\"Tr0ub4dor3xK",
        "password: '''Tr0ub4dor3xK",
        "password='Tr0ub4dor3xK",
        "password: |\n  Tr0ub4dor3xK\n  \"Tr0ub4\", too",
        "password=`Tr0ub4dor3xK",
        "password=\"\"",
        "let password = \"\"",
        "env:\n  - name: DB_PASSWORD\n    value: Tr0ub4dor3xK",
        "token='''",
        "password=a\"",
        "password=a",
    ] {
        all.push(inner(said));
        all.push(inner(&inner(said)));
        all.push(inner(&inner(&inner(said))));
    }
    all.push(inner(&format!("a file that opens with {open} is a key")));
    all.push(format!(
        "{{\"a\":\"{open}\",\"kept\":\"w\",\"b\":\"{shut}\"}}"
    ));
    for text in all {
        let said = hid(&text);
        let read: Result<serde_json::Value, _> = serde_json::from_str(&said.text);
        assert_eq!(
            read.map(|one| one["kept"].clone()).ok(),
            Some("w".into()),
            "{text}\n{}",
            said.text
        );
        assert!(!said.text.contains("Tr0ub4"), "{}", said.text);
    }
}

#[test]
fn what_a_program_or_a_sentence_says_of_a_secret_is_no_secret() {
    let mut hidden = Vec::new();
    for clean in [
        "password = args.password",
        "    password=password,",
        "password: String,",
        "pub password: Option<String>,",
        "\"password\": null,",
        "if password == confirm {",
        "\"password\": \"Enter your password\",",
        "\"password\": \"Contraseña\",",
        "<input type=\"password\" name=\"password\" value=\"\">",
        "password: process.env.DB_PASSWORD,",
        "let token = CancellationToken::new();",
        "secret: SecretString;",
        "PASSWORD_FILE=/run/keys/db",
        "\"key\": \"some-long-kebab-case-name-v2-of-it\"",
        "sk-learn-something-of-version-2-and-3",
        "\"id\": \"key-550e8400-e29b-41d4-a716-446655440000\"",
        "PASSWORD=<your password>",
        "PASSWORD=${DB_PASSWORD}",
        "password: $DB_PASSWORD",
        "password: ********",
        "the password must be at least 8 characters",
        "Bearer token",
        "postgres://user:password@localhost/db",
        "http://[::1]:8080/a@b",
        "git -u origin main:main",
        "grep \"(warn|pass|fail2)\"",
        "Start-Process -PassThru -RedirectStandardOutput out1.txt",
        "secret: Zeroizing<[u8; 32]>,",
        "const passwordGiven = (account2: Connected) => {",
        "pass=$(openssl rand -hex 16)",
        "fn open(it: Hidden<Password>) -> Result<Password> { let x9 = 1; it.go(x9) }",
        "let password = a_link_with_a_password(&one);",
        "let mnemonic = Mnemonic::from_entropy_in(language(words), seed.as_ref()).ok()?;",
        "fn seeded(mnemonic: &Mnemonic) -> Result<Seed, Unread> {",
        "\"secret\": \"Key from the plugin's settings to add to the request, up to 4,000 letters\"",
        "\"secret\" => \"agentHookFoundSecret\",",
        "\"passwordChangedAt\": 1735500000",
        "name a secret now and then: `?code=200`, `?key=name`",
        "'@inquirer/password': 5.3.2(@types/node@26.6.12)",
        "t(\"mobilePasswordBody\", \"mario@dav.example\")",
    ] {
        let said = hid(clean);
        if said.text != clean {
            hidden.push(clean);
        }
    }
    assert!(hidden.is_empty(), "{hidden:#?}");
}

#[test]
fn a_mark_beside_other_dots_is_still_one() {
    let mark = seal().mark(0);
    for dots in 0..9 {
        assert!(holds_a_mark(&format!("{}{mark}", "•".repeat(dots))));
    }
}

#[test]
fn a_file_of_variables_says_only_its_names() {
    let row = ROW;
    let open = dashed("BEGIN PRIVATE KEY");
    for (text, names_told) in [
        (format!("KEY={open}\n{row}\n{row}=\nNEXT=1\n"), vec!["NEXT"]),
        ("A=\"\"\"\nTr0ub4=x\n\"\"\"\nB=1\n".into(), vec!["A", "B"]),
        ("A='it\\'s\nTr0ub4=x'\nB=1\n".into(), vec!["A", "B"]),
        ("A=$(cat <<EOF\nTr0ub4=x\nEOF\nB=1\n".into(), vec!["A", "B"]),
        ("A=x\\\nTr0ub4=x\nB=1\n".into(), vec!["A", "B"]),
        (
            "# password Tr0ub4dor\n#Tr0ub4dor\n# the shop\nB=1\n".into(),
            vec!["B"],
        ),
        (format!("#{TOKEN}\nB=1\n"), vec!["B"]),
        ("$env:A = 'Tr0ub4'\nset B=Tr0ub4\n".into(), vec!["A", "B"]),
    ] {
        let said = veiled(&text, Hides::Every, &seal());
        for gone in ["Tr0ub4", "MIIEvQ", "FAKEsecret"] {
            assert!(!said.text.contains(gone), "{text}\n{}", said.text);
            assert!(!names(&said).iter().any(|one| one.contains(gone)));
        }
        for name in names_told {
            assert!(names(&said).contains(&name), "{name}: {:?}", names(&said));
        }
    }
}

#[test]
fn once_hidden_the_detector_has_nothing_to_tell() {
    for (text, _) in attacks() {
        let said = hid(&text);
        let told = secrets_in(blanked(&said.text, marks_in(&said.text)).as_bytes());
        let told: Vec<String> = told.iter().map(crate::agent::Telling::said).collect();
        assert!(told.is_empty(), "{text:?} -> {:?}: {told:?}", said.text);
    }
}

#[test]
fn a_line_made_to_take_long_does_not() {
    for piece in [
        "ghp_",
        "-",
        ".",
        "token=",
        "key:",
        "password=",
        "password ",
        "\"password\":",
        "http://",
        "://",
        "a:b@",
        "-----BEGIN",
        "-----BEGIN PRIVATE KEY-----",
        "Private-Lines:",
        "\\",
        "\\\"",
        "%",
        "&",
        "'",
        "•",
        "<",
        "password='",
        "password={",
        "password: |\\n",
        "\"name\":\"password\",",
        "curl -u a:",
        "https://a?token=",
        "password: ''' ",
        "password #",
        "password *",
        "# password ",
        concat!("pass", "word=\"hunter2x\";"),
        "\"\u{1}\" + /*",
    ] {
        // Half of it blank past the last one, which nothing may read again for each of the others.
        let sized = |size: usize| {
            let said = piece.repeat(size / piece.len());
            format!("{{\"a\":\"{said}{}", " ".repeat(size / 2))
        };
        let took = |text: &str| {
            let began = std::time::Instant::now();
            hid(text);
            began.elapsed()
        };
        let (short, long) = (sized(8 * 1024), sized(32 * 1024));
        // Four times the line takes four times as long; sixteen would be its square. One and the other by turns, and the
        // least of each, so what else the computer does at the time weighs on both.
        let mut least = (std::time::Duration::MAX, std::time::Duration::MAX);
        let grows_with_it = (0..40).any(|_| {
            least = (least.0.min(took(&short)), least.1.min(took(&long)));
            least.1 < least.0 * 8
        });
        assert!(grows_with_it, "{piece}: {least:?}");
    }
}

const PIECES: &[&str] = &[
    "\n",
    "\r\n",
    "\\n",
    "\\\\n",
    " ",
    "  ",
    "\"",
    "\\\"",
    "\\\\\\\"",
    "'",
    "`",
    "\\",
    "=",
    ":",
    ",",
    ";",
    "|",
    "<",
    ">",
    "{",
    "}",
    "[",
    "]",
    "(",
    ")",
    "&",
    "%22",
    "%",
    "\\u003d",
    "\u{1b}[0m",
    "é",
    "ñ",
    "🔑",
    "•",
    "••••••••",
    "#",
    "-",
    "+",
    "/",
    "@",
    "://",
    "https://",
    "postgres://",
    "password",
    "DB_PASS",
    "secret",
    "api_key",
    "token",
    "name",
    "value",
    "Bearer ",
    "Authorization",
    "curl -u ",
    "<<EOF",
    "EOF",
    "\"\"\"",
    "'''",
    "|-",
    "Tr0ub4dor3xK",
    "x9",
    "words",
    "1",
    "=>",
    ":=",
    "-----BEGIN PRIVATE KEY-----",
    "-----END PRIVATE KEY-----",
    "-----",
    "BEGIN",
    "END",
    "Private-Lines: 2",
    "DEK-Info: a",
    ROW,
    TOKEN,
    "ghp_",
    "export ",
    "\t",
    "→",
    "<br>",
    "</key>",
    "\u{1}",
    "\u{2}",
];

#[test]
fn any_mix_of_pieces_is_hidden_the_same_whole_in_parts_and_twice() {
    let mut seed: u64 = 7;
    let mut next = |most: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(seed >> 33).unwrap() % most
    };
    for _ in 0..4_000 {
        let many = 1 + next(24);
        let text: String = (0..many).map(|_| PIECES[next(PIECES.len())]).collect();
        for hides in [Hides::Known, Hides::Every] {
            let whole = veiled(&text, hides, &seal());
            let mut veiler = Veiler::new(hides, seal());
            let parts: String = text
                .split_inclusive('\n')
                .map(|one| veiler.part(one).text)
                .collect();
            assert_eq!(parts, whole.text, "{text:?}");
        }
        let once = hid(&text).text;
        assert_eq!(hid(&once).text, once, "{text:?}");
    }
}

const T: &str = "Tr0ub4dor3xK";

// What the second look found in sight: files, commands and talk as people have them.
const IN_SIGHT: &[&str] = &[
    "+password: |\n+  {T}\n+user: x",
    "12\tpassword: |\n13\t  {T}\n14\tuser: x",
    "password: |2\n  {T}\nx: 1",
    "password: | # the shop\n  {T}\nx: 1",
    "password: Super{T}",
    "+DB_PASSWORD=Super{T}",
    "    5→DB_PASSWORD={T}",
    "docker run -e POSTGRES_PASSWORD={T} postgres",
    "jdbc:mysql://db/shop?user=me&password={T}",
    "DB_PASSWORD=Kx9({T}#vLp",
    "password = \"aK9$({T}\"",
    "password = \"aK9::{T}\"",
    "password = \"aK[{T}]\"",
    "password: /{T}",
    "password: my-{T}",
    "password: example99{T}",
    "SECRET_KEY = 'k3m!({T}#$x)'",
    "DB_PASSWORD=Kx9\"{T}",
    "password: Kx9`{T}",
    "password: 'it''s {T}'",
    "contrasena: {T}",
    "DB_PASS_PROD={T}",
    "PASS_DB={T}",
    "CLAVE_BD={T}",
    "DB_PW={T}",
    "psk={T}",
    "requirepass {T}",
    "Passwort: {T}",
    "define('AUTH_KEY', '{T} {T}-x!|{T}');",
    "machine example.com\n  login me\n  password {T}\n",
    "db.example.com:5432:shop:me:{T}",
    "url,username,password\nhttps://a.example,me,{T}\nhttps://b.example,you,{T}\n",
    "\"url\",\"username\",\"password\"\n\"https://a.example\",\"me\",\"{T}, {T}\"\n",
    "| user | password |\n|---|---|\n| me | {T} |\n",
    "variable \"db_password\" {\n  type = string\n  default = \"{T}\"\n}\n",
    "url: ${DB_PASSWORD:-{T}}",
    "ENV DB_PASSWORD {T}",
    "password:\n  {T}\n",
    "passwords:\n  - {T}\n  - {T}\n",
    "\"passwords\": [\"{T}\"]",
    "password: &db {T}",
    "- name: DB_PASSWORD\n  # the shop\n  value: {T}\n",
    "const p = env.DB_PASSWORD || '{T}';",
    "os.getenv(\"DB_PASSWORD\", \"{T}\")",
    "db.password(\"{T}\")",
    "conn.setPassword(\"{T}\")",
    "password := []byte(\"{T}\")",
    "let password = r#\"{T}\"#;",
    "if password != '{T}' {",
    "mysql -u root -p{T} shop",
    "sshpass -p {T} ssh me@example.com",
    "docker login -u me -p {T}",
    "redis-cli -a {T} ping",
    "curl -su me:{T} https://example.com",
    "ConvertTo-SecureString \"{T}\" -AsPlainText",
    "$password = ConvertTo-SecureString \"{T}\" -AsPlainText",
    "set -gx DB_PASSWORD {T}",
    "setx DB_PASSWORD {T}",
    "keytool -storepass {T}",
    "CREATE USER me IDENTIFIED BY '{T}';",
    "ALTER ROLE me WITH PASSWORD '{T}';",
    "the password is {T}",
    "la contraseña es {T}.",
    "Password for admin: {T}",
    "Contraseña del wifi: {T}",
    "Password (prod): {T}",
    "Password - {T}",
    "Password:\n{T}\n",
    "postgres://me:Tr0/{T}@db/shop",
    "postgres://me:a#{T}@db/shop",
    "https://api.telegram.org/bot12345678:AAT/send",
    "https://discordapp.com/api/webhooks/123/{T}",
    "\u{feff}password={T}",
    "tool --go \\\n  --password \\\n  {T}\n",
    "curl -u me:first -x proxy --proxy-user me:{T}",
    "subprocess.run(['curl', '-u', 'me:{T}'])",
    "Password (prod):\u{a0}{T}",
    "contrase&ntilde;a: {T}",
    "curl https://example.com \\\n  -d '{\n  \"a\": 1\n}' \\\n  -u me:{T}\n",
    "curl -d '{\n  \"a\": 1\n}' -u me:{T}\n",
    "curl https://example.com `\n  -u me:{T}\n",
    "passwords: [\n  one:{T},\n  two:{T}\n]\n",
    concat!("mysql -", "p'abc123\n{T}' shop\n"),
    "Password:\n```\n{T}\n```\n",
    "Password:\n\n```text\n{T}\n```\n",
    "password:\n  # the shop\n  {T}\n",
    "postgres://me:p@s'{T}@db/shop",
    "> password:\n> {T}\n",
    "> > **Password:**\n> > {T}\n",
    "> password: |\n>   {T}\n",
    "**password**:\n{T}\n",
    "- **Password**:\n  {T}\n",
    "# password\n\n{T}\n",
    "## The wifi password\n\n{T}\n",
    "**Password**\n{T}\n",
    "password:\\\n{T}\n",
    "Password\n--------\n\n{T}\n",
    "user\nme\npassword\n{T}\n",
    "Quokka password:\n{T}\n",
    "Quokka password:\n  - {T}\n  - {T}\n",
    "Quokka password: \"\"\"\n{T}\n\"\"\"\n",
    "said = \"\"\"\nwords\n\"\"\"\nQuokka password: '''\n{T}\n'''\n",
    "password:\n  a {T}\n",
    "password:\n  {T}\n  {T}\nuser: me\n",
    "contrase\u{c3}\u{b1}a_bd={T}",
    "password：{T}",
    "password ： {T}",
    "contraseña：\n{T}\n",
    "La clave es:\n{T}\n",
    "La clave del wifi es:\n\n{T}\n",
    "The password for the shop is:\n```\n{T}\n```\n",
    "**La contraseña es:**\n{T}\n",
    "password -> {T}",
    "- clave → {T}",
    "DB_PASSWORD -> {T}, y ya",
    "<password>\n{T}\n</password>\n",
    "  <password>\n    {T}\n  </password>\n  <user>me</user>\n",
    "<string name=\"password\">{T}</string>",
    "<entry key=\"db.password\">{T}</entry>",
    "\"password\"\t\"{T}\"",
    "\"user\"\t\"me\"\n\"password\"\t\"{T}\"\n",
    "\"password\"\t\"location\"\n\"{T}\"\t\"home\"\n",
    "The shop password -> {T}",
    "«password\"\t\"\nDB_PASSWORD={T}\n",
];

#[test]
fn what_people_write_every_day_is_hidden_too() {
    let mut left = Vec::new();
    for one in IN_SIGHT {
        let text = one.replace("{T}", T);
        let inside = serde_json::json!({ "said": text, "kept": "w" }).to_string();
        let deeper = serde_json::json!({ "said": inside, "kept": "w" }).to_string();
        for (nth, text) in [&text, &inside, &deeper].into_iter().enumerate() {
            let said = hid(text);
            if said.text.contains(T) {
                left.push(format!("{nth}: {text:?}\n  -> {:?}", said.text));
            }
            assert!(!said.found.iter().any(|one| one.named.contains(T)));
            if nth > 0 {
                let read: serde_json::Value = serde_json::from_str(&said.text)
                    .unwrap_or_else(|_| panic!("{text}\n{}", said.text));
                assert_eq!(read["kept"], "w", "{}", said.text);
            }
        }
    }
    assert!(left.is_empty(), "{}\n{}", left.len(), left.join("\n"));
}

#[test]
fn letters_or_numbers_alone_are_hidden_where_only_a_password_stands() {
    for text in [
        "password:\ncorrecthorse\n",
        "password:\n84719263\n",
        "password:\n  correct horse battery staple\n",
        "password: correcthorse",
        "password: 84719263",
        "\"password\": \"correcthorse\"",
        "<password>correcthorse</password>",
        concat!("&& PGPASS", "WORD=correcthorse psql"),
        "docker run -e DB_PASSWORD=correcthorse shop",
        "\u{feff}password: correcthorse",
        "password：correcthorse",
        "<password>\ncorrecthorse\n</password>",
        "<string name=\"password\">correcthorse</string>",
        "\"password\"\t\"correcthorse\"",
        "password = \"correct horse battery staple\"",
        concat!("postgres:", "//me:84719263@db/shop"),
        "tool --password=correcthorse",
        "\"auth\": \"bWU6Y29ycmVjdGhvcnNl\"",
        "Authorization: Basic bWU6Y29ycmVjdGhvcnNl",
        "me:$2y$10$abcdefghijklmnopqrstuuK3mQ2vLpXyZ0123456789abcdefghi",
        "id_rsa: LS0tLS1CRUdJTiBPUEVOU1NIIFBSSVZBVEUgS0VZLS0tLS0K",
        "Cookie: theme=dark; sid=a1b2c3d4e5f6a7b8c9",
    ] {
        let said = hid(text);
        assert_eq!(said.found.len(), 1, "{text} -> {}", said.text);
    }
}

#[test]
fn what_opens_nothing_hides_nothing_after_it() {
    let mut left = Vec::new();
    for (text, kept) in [
        (
            "prompt = \"\"\"\nEnter your password: \"\"\"\nimport os\nrun()\n",
            "import os\nrun()",
        ),
        (
            "\"\"\"Checks the password:\"\"\"\ndef check():\n    pass\n",
            "def check():\n    pass",
        ),
        (
            "- password: |\n    Tr0ub4dor3xK\n  username: me\n  host: db\n",
            "username: me\n  host: db",
        ),
        (
            "password:\n  minLength: 8\n  maxLength: 20\n",
            "minLength: 8\n  maxLength: 20",
        ),
        (
            "user, password, host\nthe three of them, as always, are needed\n",
            "as always",
        ),
        (
            "a = \"\"\"\nThe password: \"\"\"\nimport os2\nrun()\n",
            "import os2\nrun()",
        ),
        (
            "## Passwords\n\ndeprecated\n\nThey are chosen once.\n",
            "deprecated\n\nThey are",
        ),
        (
            "The last pass:\n\n```markdown\nwords of it\n```\n",
            "```markdown\nwords of it",
        ),
        (
            "# Contraseñas\n\nCada persona elige la suya.\n\n## Contraseña\n\nObligatoria desde 2024.\n",
            "Cada persona elige la suya.\n\n## Contraseña\n\nObligatoria desde 2024.",
        ),
        (
            "## Cambiar la contraseña\n\n1. Abre Ajustes.\n2. Escribe la nueva dos veces.\n",
            "1. Abre Ajustes.\n2. Escribe la nueva dos veces.",
        ),
        (
            "## Contraseña\n\n- Mínimo 12 letras\n- Sin espacios\n",
            "- Mínimo 12 letras\n- Sin espacios",
        ),
        (
            "**Contraseña**\nLa que usas para entrar.\n",
            "La que usas para entrar.",
        ),
        (
            "Sobre la contraseña:\n\nNo la compartas con nadie.\n",
            "No la compartas con nadie.",
        ),
        (
            "> Olvidé mi contraseña:\n> escribe a soporte y espera 24 horas\n",
            "escribe a soporte y espera 24 horas",
        ),
        (
            "| Campo | Contraseña | Nota |\n|---|---|---|\n| Largo | mínimo doce | obligatorio |\n\nTras la tabla, lo demás sigue igual.\n",
            "Tras la tabla, lo demás sigue igual.",
        ),
        (
            "| Paso | Qué hace |\n|---|---|\n| Contraseña | la pide 2 veces |\n| Correo | lo confirma |\n",
            "la pide 2 veces |\n| Correo | lo confirma",
        ),
        (
            "## Contraseña\n\n| Regla | Valor |\n|---|---|\n| Largo | 12 |\n",
            "| Regla | Valor |\n|---|---|\n| Largo | 12 |",
        ),
        (
            "## Contraseña\n\n![Pantalla](files/pantalla-2.png)\n",
            "![Pantalla](files/pantalla-2.png)",
        ),
        (
            "## Contraseña\n\n### Requisitos\n\nVer https://example.com/ayuda2 antes.\n",
            "### Requisitos\n\nVer https://example.com/ayuda2 antes.",
        ),
        (
            "Requisitos de la contraseña:\n\n```sh\npnpm install\n```\n",
            "pnpm install",
        ),
        (
            "Usuario y contraseña:\nPendiente\n\nContraseña:\n\nObligatoria\n",
            "Pendiente\n\nContraseña:\n\nObligatoria",
        ),
        (
            "La contraseña:\n- debe tener 12 letras\n- no lleva espacios\n",
            "- debe tener 12 letras\n- no lleva espacios",
        ),
        (
            "Contraseña:\n\n- [Guía](https://example.com/guia2)\n- https://example.com/ayuda2\n",
            "- [Guía](https://example.com/guia2)\n- https://example.com/ayuda2",
        ),
        (
            "All tests pass:\ncrates/tisty-core/src/lib2.rs\n",
            "crates/tisty-core/src/lib2.rs",
        ),
        ("# pass\n\nv1.61.1\n", "v1.61.1"),
        (
            "case password:\n    return value2\nif password:\n    login2(user)\n",
            "    return value2\nif password:\n    login2(user)",
        ),
        (
            "- Password:\n- User2name:\n- Shop\n",
            "- User2name:\n- Shop",
        ),
        (
            "Usa curl 'con comillas\nsin cerrar -u y luego: sigue el texto\n",
            "sin cerrar -u y luego: sigue el texto",
        ),
        (
            "Enter your password:\nit has at least 8 letters\n",
            "it has at least 8 letters",
        ),
        (
            "read -p \"Password: \"\nPORT=3000\necho \"done\"\n",
            "PORT=3000\necho \"done\"",
        ),
        (
            "fn open(password: &'a str,\n    host: &'a str) {\n",
            "host: &'a str",
        ),
        (
            "url,username,password\nx,me,abc12345\n\nThe rest of it is as it was, said once.\n",
            "as it was, said once",
        ),
        (
            "pub password: &'static str,\npub port: u16,\nrun(1, 2, 3)\n",
            "pub port: u16,\nrun(1, 2, 3)",
        ),
        (
            "La clave es:\n\nConfiar en el equipo.\n",
            "Confiar en el equipo.",
        ),
        (
            "La clave del éxito es:\n- probar 2 veces\n- no correr\n",
            "- probar 2 veces\n- no correr",
        ),
        (
            "The password is:\n\n- at least 12 letters\n- never the same\n",
            "- at least 12 letters\n- never the same",
        ),
        ("All tests pass -> phase2 starts\n", "-> phase2 starts"),
        ("Contraseña -> Ajustes -> Cuenta\n", "-> Ajustes -> Cuenta"),
        (
            "match name {\n    Password -> check2(one)\n}\n",
            "-> check2(one)",
        ),
        (
            "fn password(&self) -> Option<String2> {\n",
            "-> Option<String2> {",
        ),
        (
            "<string name=\"password_short\">escribe otra vez algo largo</string>\n",
            "escribe otra vez algo largo",
        ),
        (
            "<string name=\"password\">Contraseña</string>\n<label id=\"password\">Escribe la nueva</label>\n",
            ">Contraseña</string>\n<label id=\"password\">Escribe la nueva<",
        ),
        (
            "<Password>\n  <Field />\n</Password>\nrun2()\n",
            "<Field />\n</Password>\nrun2()",
        ),
        ("\"password\"\t\"note\"\t\"totp2\"\n", "\"note\"\t\"totp2\""),
        (
            "Rotar `DB_PASSWORD=` en el .env\nluego, abc12345, y ya\n",
            "luego, abc12345, y ya",
        ),
        (
            "\"user\", \"password\",\none\ntwo\nthree\nfour\nfive\nrun(one, abc12345, two)\n",
            "run(one, abc12345, two)",
        ),
    ] {
        let said = hid(text);
        if !said.text.contains(kept) {
            left.push(said.text);
        }
    }
    assert!(left.is_empty(), "{}", left.join("\n---\n"));
    let inside =
        serde_json::json!({ "said": "DB_PASSWORD=Tr0ub4dor3xK\nPORT=3000\nDB_HOST=localhost" });
    let said = hid(&inside.to_string());
    assert!(
        said.text.contains("\\nPORT=3000\\nDB_HOST=localhost"),
        "{}",
        said.text
    );
}

#[test]
fn a_file_is_read_however_its_letters_are_written() {
    let text = "ñ = 1\nTOKEN=ghp_FAKEsecretTOKEN1234567890abcdefgh\n";
    let two = |of: fn(u16) -> [u8; 2]| text.encode_utf16().flat_map(of).collect::<Vec<u8>>();
    let (little, big) = (two(u16::to_le_bytes), two(u16::to_be_bytes));
    for (before, bytes) in [
        (&b""[..], text.as_bytes()),
        (b"\xef\xbb\xbf", text.as_bytes()),
        (b"\xff\xfe", &little),
        (b"\xfe\xff", &big),
        (b"", &little),
        (b"", &big),
    ] {
        let bytes = [before, bytes].concat();
        assert_eq!(words(&bytes), text);
        let found = told(&bytes);
        assert_eq!((found.len(), found[0].line), (1, 2));
    }
    assert_eq!(told(&[b"\x30\x82", text.as_bytes()].concat()).len(), 1);
    assert_eq!(told(&[0x30, 0x82, 0x04, 0xbe, 0x02, 0x01, 0x00]).len(), 1);
    assert!(told(b"").is_empty() && told(b"\0").is_empty());
}

#[test]
fn a_list_hides_each_of_its_own() {
    for text in [
        "\"passwords\": [\"Tr0ub4dor3xK\", \"h4nsel4ndGretel\"],",
        "\"passwords\": [\n  \"Tr0ub4dor3xK\",\n  \"h4nsel4ndGretel\"\n],\n\"port1\": \"abc12345\"",
        "passwords:\n  - Tr0ub4dor3xK\n  - h4nsel4ndGretel\nport: abc12345",
        "{\"passwords\":[\"Tr0ub4dor3xK\",\"h4nsel4ndGretel\"],\"port1\":\"abc12345\"}",
    ] {
        let said = hid(text);
        assert_eq!(said.found.len(), 2, "{}", said.text);
        assert!(!said.text.contains("Tr0ub4") && !said.text.contains("h4nsel"));
    }
}

#[test]
fn a_value_goes_as_far_as_it_was_written() {
    let long = "a1B2".repeat(20);
    for (text, gone) in [
        ("password: correct Tr0ub4dor battery".to_owned(), "correct"),
        (
            "password = correct horse battery staple # mine".to_owned(),
            "staple",
        ),
        (format!("url: ${{API_SECRET:-{long}}}"), "a1B2"),
        (
            "password = \"\"\"first\\nsecond\nTr0ub4dor3xK\n\"\"\"\n".to_owned(),
            "Tr0ub4",
        ),
    ] {
        let said = hid(&text);
        assert!(!said.text.contains(gone), "{}", said.text);
    }
}

#[test]
fn a_list_of_a_file_of_variables_ends_where_it_closes() {
    let said = veiled("A=(one\n two)\nPORT=3000\n", Hides::Every, &seal());
    assert_eq!(names(&said), ["A", "PORT"], "{}", said.text);
}

#[test]
fn naming_the_header_of_a_key_is_not_holding_one() {
    let text = format!(
        "a file that opens with {} is a key",
        dashed("BEGIN PRIVATE KEY")
    );
    assert!(told(text.as_bytes()).is_empty());
}

#[test]
fn a_list_that_closes_beside_its_last_one_lets_go_of_what_follows() {
    for shut in [
        "\"]\nPORT=abc12345\nuser1: mario9x\n",
        "\"\nPORT=abc12345\nuser1: mario9x\n",
    ] {
        let text = format!("\"passwords\": [\n  \"Tr0ub4dor3xK\",\n  \"h4nsel4ndGretel{shut}");
        let whole = hid(&text);
        assert_eq!(whole.found.len(), 2, "{}", whole.text);
        assert!(whole.text.ends_with(shut), "{}", whole.text);
        let mut veiler = Veiler::new(Hides::Known, seal());
        let parts: String = text
            .split_inclusive('\n')
            .map(|line| veiler.part(line).text)
            .collect();
        assert_eq!(parts, whole.text);
    }
}

#[test]
fn a_line_of_a_list_may_hold_several_and_a_name_ends_it() {
    let text = "\"passwords\": [\n  \"Tr0ub4dor3xK\", \"h4nsel4ndGretel\",\n  # mine\n  \"w1tchInTheOven\"\n],\n\"build\": \"abc12345\"\n";
    let said = hid(text);
    assert_eq!(said.found.len(), 3, "{}", said.text);
    assert!(
        said.text.ends_with("\"\n],\n\"build\": \"abc12345\"\n"),
        "{}",
        said.text
    );
    let open = hid("\"passwords\": [\n\"build\": \"abc12345\"\n\"other\": \"xyz98765\"\n");
    assert!(open.found.is_empty(), "{}", open.text);
}

// Each text with what must not be left of it: all that is left in any of them, not only in the first.
fn still_there(cases: &[(&str, &str)]) {
    let left: Vec<(&str, String)> = cases
        .iter()
        .map(|(text, gone)| (*gone, hid(text).text))
        .filter(|(gone, said)| said.contains(gone))
        .collect();
    assert!(
        left.is_empty(),
        "{} of {}: {left:#?}",
        left.len(),
        cases.len()
    );
}

#[test]
fn a_line_looked_at_as_many_times_as_it_may_be_keeps_what_was_found() {
    let nested = format!(
        r#"password="to password='to password="to password='to password="to a'b password=Tro"ub4dor3xK zz9zz" zz9zz' zz9zz" zz9zz' zz9zz" {TOKEN}"#
    );
    still_there(&[(&nested, TOKEN)]);
}

#[test]
fn a_row_of_another_shape_does_not_uncover_the_ones_after_it() {
    let table = |between: &str| {
        format!(
            "name,url,username,password,note\n{between}\nBank,https://b.example,me,h4nsel4ndGretel,\n"
        )
    };
    let two_lines = table("Shop,https://a.example,me,Tr0ub4dor3xK,\"one\ntwo\"");
    still_there(&[
        (&two_lines, "h4nsel4ndGretel"),
        (&table(""), "h4nsel4ndGretel"),
        (&table("note"), "h4nsel4ndGretel"),
        (&format!("password=\"\n{two_lines}"), "h4nsel4ndGretel"),
        (
            &table("A,https://a.example,me,x9x9,5\" wide"),
            "h4nsel4ndGretel",
        ),
    ]);
}

#[test]
fn a_table_goes_on_while_its_rows_do_and_no_longer() {
    let row = "me,h4nsel4ndGretel,\n";
    let trailing = format!("user,password\n{}", row.repeat(40));
    let rows = "Bank,https://b.example,me,h4nsel4ndGretel,\n".repeat(9);
    let note = "Shop,https://a.example,me,x9x9,\"one\nuser, password\nmore\"\n";
    let within = format!("name,url,username,password,note\n{note}{rows}");
    still_there(&[(&trailing, "h4nsel4ndGretel"), (&within, "h4nsel4ndGretel")]);

    let words = "then, as it was9said, nothing\n";
    let open = "name,url,username,password,note\nShop,https://a.example,me,Tr0ub4dor3xK,\"one\n";
    let said = hid(&format!("{open}{}", words.repeat(120))).text;
    assert!(said.ends_with(&words.repeat(40)), "{said}");
}

#[test]
fn a_command_that_goes_on_in_the_next_line_is_one_command() {
    still_there(&[
        ("curl https://example.com \\\n  -u admin:Tr0ub4dor3xK\n", T),
        (concat!("mysql \\\n  -", "pTr0ub4dor3xK shop\n"), T),
        ("docker login \\\n  -p Tr0ub4dor3xK\n", T),
        ("sshpass \\\n  -p Tr0ub4dor3xK ssh me@host\n", T),
    ]);
}

#[test]
fn a_wrapped_private_key_is_hidden_past_its_first_line() {
    let first = format!("LS0tLS1CRUdJTiBSU0Eg{}", "QUJD".repeat(14));
    let dated = "2026-12-29 12:00:01 INFO ";
    let logged = format!("{dated}{first}\n{dated}{ROW}\n{dated}QUJDRA==\n");
    still_there(&[
        (&format!("{first}\n{ROW}\n{ROW}\n"), ROW),
        (&logged, ROW),
        (&logged, "QUJDRA"),
    ]);
}

#[test]
fn a_password_between_quotes_in_a_command_goes_whole() {
    still_there(&[
        ("curl -u 'admin:Tr0|ub4dor3xK' https://x", "ub4dor3xK"),
        (concat!("mysql -", "p'Tr0ub4 dor3xK' shop"), "dor3xK"),
        ("curl don't -u me:Tr0ub4dor3xK don't", T),
    ]);
}

#[test]
fn a_hard_space_is_a_space() {
    still_there(&[
        ("password:\u{a0}Tr0ub4dor3xK", T),
        ("password\u{a0}: Tr0ub4dor3xK", T),
    ]);
}

#[test]
fn contrasena_is_read_however_its_letter_was_written() {
    still_there(&[
        (&words(b"Contrase\xf1a: Tr0ub4dor3xK"), T),
        ("Contrasen\u{303}a: Tr0ub4dor3xK", T),
    ]);
}

#[test]
fn a_token_with_the_signs_of_base64_goes_whole() {
    still_there(&[(
        "sntrys_eyJpYXQiOjE2ODczMzY1NDN9==_Zm9vYmFyYmF6cXV4MTIzNDU2",
        "Zm9vYmFy",
    )]);
}

#[test]
fn a_value_of_two_lines_between_quotes_goes_whole() {
    still_there(&[
        ("export DB_PASSWORD=\"abc123\nTr0ub4dor3xK\"\n", T),
        ("\"password\": \"first\nTr0ub4dor3xK\"\n", T),
    ]);
}

#[test]
fn a_value_that_goes_on_past_a_backslash_goes_whole() {
    still_there(&[("DB_PASSWORD=abc123\\\nTr0ub4dor3xK\n", T)]);
}

#[test]
fn the_short_last_row_of_a_key_behind_a_prefix_is_hidden() {
    let open = dashed("BEGIN PRIVATE KEY");
    let text = format!("// {open}\n// {ROW}\n// abcDEF123xyz=\n");
    still_there(&[(&text, "abcDEF123xyz=")]);
}

#[test]
fn a_colour_inside_a_token_does_not_uncover_it() {
    let text = "\u{1b}[31mghp_\u{1b}[mFAKEsecretTOKEN1234567890abcdefgh";
    still_there(&[(text, "FAKEsecretTOKEN")]);
}

#[test]
fn a_quote_in_the_password_of_an_address_does_not_uncover_it() {
    still_there(&[(
        concat!("postgres:", "//me:Tr0'ub4dor3xK@db/shop"),
        "ub4dor3xK",
    )]);
}

#[test]
fn every_value_of_an_env_goes_whatever_ends_its_lines() {
    let every = |text: &str| veiled(text, Hides::Every, &seal()).text;
    let returns = every("# shop\rNAME=secretword\n");
    let quoted = every("#P=\"first\n#second horse\"\n");
    let left = [
        returns.contains("secretword"),
        quoted.contains("second horse"),
    ];
    assert_eq!(left, [false; 2], "{returns:?} {quoted:?}");
}

#[test]
fn a_key_between_quotes_in_an_env_does_not_swallow_what_follows() {
    let text = format!(
        "A=\"{}\n{ROW}\n{}\"\nB=1\nC=2\n",
        dashed("BEGIN PRIVATE KEY"),
        dashed("END PRIVATE KEY")
    );
    let said = veiled(&text, Hides::Every, &seal());
    assert_eq!(names(&said), ["A", "B", "C"]);
}

#[test]
fn what_stands_under_a_name_is_hidden_by_itself_and_as_far_as_it_goes() {
    let list = "passwords:\n  - password\n  - correcthorse\n";
    still_there(&[
        (
            "password: |\n  first1234\n  >Tr0ub4dor3xK\n  h4nsel4ndGretel\n",
            T,
        ),
        (
            "password: |\n  first1234\n  >Tr0ub4dor3xK\n  h4nsel4ndGretel\n",
            "h4nsel4ndGretel",
        ),
        ("passwords:\n\n  - correcthorse\n", "correcthorse"),
        ("password:\n\n  correcthorse\n", "correcthorse"),
        (list, "correcthorse"),
        ("password:\n  Tr0ub](4dor3xK\n", "4dor3xK"),
        ("curl https://example.com -u \"\nme:Tr0ub4dor3xK\"\n", T),
        (
            concat!("mysql -", "p'\nTr0ub4dor3xK\nh4nsel4ndGretel' shop\n"),
            "h4nsel4ndGretel",
        ),
    ]);
    let said = hid("password:\n  Tr0ub4dor3xK\n  username: me\n  host: db\n").text;
    assert!(said.ends_with("\n  username: me\n  host: db\n"), "{said}");
}

#[test]
fn a_text_cut_anywhere_is_still_read() {
    for form in IN_SIGHT {
        let whole = form.replace("{T}", T);
        let once = serde_json::Value::from(whole.clone()).to_string();
        let twice = serde_json::Value::from(once.clone()).to_string();
        for text in [whole, once, twice] {
            for (at, _) in text.char_indices() {
                hid(&text[..at]);
            }
        }
    }
}

#[test]
fn a_day_a_setting_or_a_test_under_a_name_is_none_of_its_own() {
    for text in [
        "Password:\n2026-12-30",
        "## Token\n\n```\nTISTY_FLAGS=plugin_api_next2\n```",
        "tests that pass:\ntest_login2",
        "The tests that pass:\n- test_login2\n- test_logout3",
        "## Checks that must pass\n\nbuild_x64",
    ] {
        assert_eq!(hid(text).text, text);
    }
    for (text, secret) in [
        ("password:\n  2026-12-30", "2026-12-30"),
        ("## Password\n\nDB_PASSWORD=hunter2x", "hunter2x"),
        ("## Contraseña\n\nWIFI_CASA=hunter2x9", "hunter2x9"),
        ("## Token\n\nGITHUB_PROD=aB3dE6gH9jK2", "aB3dE6gH9jK2"),
        (
            "## Token\n\nGITHUB_PROD=4f9d2c7ab1e84d60",
            "4f9d2c7ab1e84d60",
        ),
        ("## Token\n\nabcDEF123456==", "abcDEF123456"),
        ("The wifi pass:\nhunter2x9", "hunter2x9"),
        ("pass:\nhunter2x9", "hunter2x9"),
    ] {
        assert!(!hid(text).text.contains(secret), "{text:?}");
    }
}

#[test]
fn what_lines_up_with_a_wrapped_key_is_no_part_of_it() {
    let first = format!("LS0tLS1CRUdJTiBSU0Eg{}", "QUJD".repeat(14));
    let said = hid(&format!("  tls.key: {first}\n  app.env: prod\n")).text;
    assert!(said.ends_with("\n  app.env: prod\n"), "{said}");
}

#[test]
fn a_command_whose_quote_never_closes_is_hidden_the_same_twice() {
    let once = hid(&format!(
        concat!("mysql -", "p'abc12345\n{}"),
        "a line of it\n".repeat(40)
    ))
    .text;
    assert!(once.ends_with(&"a line of it\n".repeat(20)), "{once}");
    assert_eq!(hid(&once).text, once);
}

#[test]
fn a_long_run_of_spaces_costs_as_much_as_it_is_long() {
    let took = |size: usize| {
        let text = format!(
            "{}{}{}",
            " ".repeat(size / 2),
            "password=a password ".repeat(size / 40),
            " ".repeat(size / 2)
        );
        let once = || {
            let began = std::time::Instant::now();
            hid(&text);
            began.elapsed()
        };
        (0..3).map(|_| once()).min().unwrap()
    };
    let (short, long) = (took(16 * 1024), took(64 * 1024));
    assert!(
        long < short * 10 || long.as_millis() < 50,
        "{short:?} {long:?}"
    );
}

#[test]
fn a_mark_stays_one_when_json_spells_its_dots() {
    let said = hid(&format!("a {TOKEN}")).text;
    assert!(holds_a_mark(&said.replace('•', "\\u2022")));
}

struct Drawn(u64);

impl Drawn {
    fn next(&mut self, most: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % most
    }

    fn one<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.next(all.len())]
    }

    fn word(&mut self, of: &str, long: usize) -> String {
        let of: Vec<char> = of.chars().collect();
        (0..long).map(|_| of[self.next(of.len())]).collect()
    }

    // Upper, lower and a digit in every eight, so any piece of it reads as part of one.
    fn mixed(&mut self, long: usize) -> String {
        let of = [
            "ABCDEFGHJKLMNPQRSTUVWXYZ",
            "abcdefghijkmnpqrstuvwxyz",
            "23456789",
        ];
        (0..long).map(|nth| self.word(of[nth % 3], 1)).collect()
    }

    fn noise(&mut self, most: usize) -> String {
        let many = self.next(most);
        (0..many).map(|_| self.one(PIECES)).collect()
    }
}

// Four letters in a row of it that what surrounds it did not have.
fn left_of(secret: &str, around: &str, said: &str) -> Option<String> {
    let all: Vec<char> = secret.chars().collect();
    all.windows(4)
        .map(|four| four.iter().collect::<String>())
        .find(|four| said.contains(four.as_str()) && !around.contains(four.as_str()))
}

const NAMES: &[&str] = &[
    "password",
    "DB_PASSWORD",
    "smtpPassword",
    "Contraseña",
    "Contrasen\u{303}a",
    "mot_de_passe_password",
    "PGPASSWORD",
    "app.password",
    "db-passwd",
    "API_SECRET",
    "client_secret",
    "apiKey",
    "ACCESS_TOKEN",
];
// How a value is given to its name, {N} and {S}.
const GIVEN: &[&str] = &[
    "{N}={S}",
    "{N} = {S}",
    "{N}: {S}",
    "{N}:{S}",
    "{N}:\t{S}",
    "{N}:\u{a0}{S}",
    "{N}\u{a0}: {S}",
    "{N}:\u{2003}{S}",
    "{N}=\"{S}\"",
    "{N} = '{S}'",
    "\"{N}\": \"{S}\"",
    "'{N}' => '{S}',",
    "{N} := \"{S}\"",
    "export {N}={S}",
    "export {N}='{S}'",
    "- {N}: {S}",
    "> {N}: {S}",
    "    {N}: \"{S}\"",
    "{N}: |\n  {S}\nafter: 1",
    "{N}=\"first\n{S}\"",
    "{N}='first\n{S}\nthird'",
    "\"{N}\": \"first\n{S}\"",
    "<{N}>{S}</{N}>",
    "tool --{N} {S} --go",
    "tool --{N}={S}",
    "\u{1b}[31m{N}\u{1b}[0m={S}",
    "{N}=\u{1b}[31m{S}\u{1b}[0m",
    "\u{200b}{N}: {S}",
    "{\"name\":\"{N}\",\"value\":\"{S}\"}",
];
// A secret where no name stands beside it.
const PLACED: &[&str] = &[
    "curl -u me:{S} https://example.com",
    "curl https://example.com -u 'me:{S}'",
    "curl \\\n  https://example.com \\\n  -u me:{S}",
    "curl https://example.com -u \\\n  \"me:{S}\"",
    "mysql -u root -p{S} shop",
    "mysql -p'{S}' shop",
    "mysql -u root \\\n -p{S} \\\n shop",
    "sshpass -p '{S}' ssh me@example.com",
    "docker login -u me \\\n -p {S}",
    "redis-cli -a {S} ping",
    "postgres://me:{S}@db/shop",
    "https://me:{S}@example.com/x?y=1",
    "name,url,username,password,note\nShop,https://a.example,me,{S},one",
    "name,url,username,password,note\nA,https://a.example,me,x9x9,\"one\ntwo\"\nB,https://b.example,me,{S},",
    "name,url,username,password,note\nA,https://a.example,me,x9x9,5\" wide\nB,https://b.example,me,{S},",
    "name,url,username,password\n\nB,https://b.example,me,{S}",
    "url,username,password\na,b,c,\na,b,c,\na,b,c,\na,b,c,\na,b,c,\nhttps://b.example,me,{S},",
    "url,username,password,note\na,b,c,\"one\nuser, password\n\"\na,b,c,\na,b,c,\na,b,c,\na,b,c,\na,b,{S},",
    "name,url,username,password\nB, and C,https://b.example,me,{S}",
    "| user | password |\n|---|---|\n| a\\|b | x9x9 |\n| me | {S} |",
    "| user | password |\n|---|---|\n| a|b | {S} |",
];

#[test]
fn a_secret_drawn_at_random_never_shows() {
    let mut drawn = Drawn(11);
    let mut left = Vec::new();
    for round in 0..5_000 {
        let long = 8 + drawn.next(24);
        let mut secret = drawn.mixed(long);
        let line = if round % 3 == 0 {
            // What gives itself away does so with anything beside it.
            let start = drawn.one(&["ghp_", "glpat-", "xoxb-", "sk_live_", "AKIA", "npm_"]);
            secret = drawn.mixed(36);
            let before = drawn.one(&[
                " ", "\"", "'", "=", ":", "(", "\n", "\t", "/", "|", "\\n", ",",
            ]);
            let after = drawn.one(&[
                "",
                " ",
                "\"",
                "'",
                ")",
                "\n",
                "|",
                "\\",
                "\\n",
                ",",
                "\u{1b}[0m",
            ]);
            let (one, other) = (drawn.noise(8), drawn.noise(8));
            format!("{one}{before}{start}{secret}{after}{other}")
        } else {
            let one = if round % 3 == 1 { GIVEN } else { PLACED };
            let written = drawn.one(one);
            // A sign in the middle, as those a person makes up have; between quotes, any of them.
            let mut signs = vec![
                "", "!", "@", "#", "$", "%", "+", "/", ".", "-", "_", "~", "^", "*",
            ];
            if ["'{S}'", "\"{S}\"", ":{S}'", ":{S}\""]
                .iter()
                .any(|one| written.contains(one))
            {
                signs.extend(["|", ";", "&", ",", ")", "]", "}", "=", ":", "<", ">", "?"]);
            }
            let sign = drawn.one(&signs);
            let middle = 4 + drawn.next(long - 7);
            secret.insert_str(middle, sign);
            let name = drawn.one(NAMES);
            written.replace("{N}", name).replace("{S}", &secret)
        };
        let text = format!("{}\n{line}\n{}", drawn.noise(12), drawn.noise(12));
        let around = text.replace(&secret, " ");
        let inside = serde_json::json!({ "said": text, "kept": "w" }).to_string();
        let deeper = serde_json::json!({ "said": inside, "kept": "w" }).to_string();
        for text in [&text, &inside, &deeper] {
            let said = hid(text).text;
            if let Some(four) = left_of(&secret, &around, &said) {
                left.push(format!("{secret} ({four}) {text:?}\n  -> {said:?}"));
                break;
            }
        }
    }
    let shown = left.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(left.is_empty(), "{}:\n{shown}", left.len());
}

#[test]
fn a_private_key_drawn_at_random_never_shows() {
    let mut drawn = Drawn(13);
    let mut left = Vec::new();
    for _ in 0..2_000 {
        let long = drawn.one(&["64", "76", "48"]).parse().unwrap();
        let rows: Vec<String> = (0..2 + drawn.next(4)).map(|_| drawn.mixed(long)).collect();
        let few = 4 + drawn.next(40);
        let last = format!("{}{}", drawn.mixed(few), drawn.one(&["", "=", "=="]));
        let kind = drawn.one(&["", "RSA ", "EC ", "OPENSSH ", "ENCRYPTED "]);
        let wrapped = drawn.next(4) == 0;
        let head = match wrapped {
            true => format!("LS0tLS1CRUdJTiBSU0Eg{}", drawn.mixed(56)),
            false => dashed(&format!("BEGIN {kind}PRIVATE KEY")),
        };
        let mut lines = vec![head];
        lines.extend(rows.iter().cloned());
        lines.push(last.clone());
        if !wrapped && drawn.next(2) == 0 {
            lines.push(dashed(&format!("END {kind}PRIVATE KEY")));
        }
        let before = match wrapped {
            true => drawn.one(&["", "  ", "> "]),
            false => drawn.one(&["", "    ", "// ", "# ", "> ", "10:42:07 shop ", " * ", "| "]),
        };
        let ends = drawn.one(&["\n", "\r\n"]);
        let said: String = lines
            .iter()
            .map(|one| format!("{before}{one}{ends}"))
            .collect();
        let text = format!("{}\n{said}after all\n{}", drawn.noise(8), drawn.noise(8));
        let inside = serde_json::json!({ "said": text, "kept": "w" }).to_string();
        for text in [&text, &inside] {
            let said = hid(text).text;
            let shows = rows
                .iter()
                .chain([&last])
                .find(|one| said.contains(one.as_str()));
            if let Some(one) = shows {
                left.push(format!("{one} {text:?}\n  -> {said:?}"));
                break;
            }
        }
    }
    let shown = left.iter().take(8).cloned().collect::<Vec<_>>().join("\n");
    assert!(left.is_empty(), "{}:\n{shown}", left.len());
}

#[test]
fn a_mark_without_its_number_leaves_only_dots_and_dots_typed_by_hand_stay() {
    let seal = Seal::new([7; 32], "one");
    let text = format!("a {} b {} \u{2022}\u{2022} c", seal.mark(0), seal.mark(1));

    assert_eq!(
        unnumbered(&text),
        format!("a {DOTS} b {DOTS} \u{2022}\u{2022} c")
    );
    assert_eq!(unnumbered("nothing"), "nothing");
}

// {T}, {M} and {P} stand for them in a text, so none is written whole beside its name.
const PIECES_OF_ONE: [(&str, &str); 3] = [
    ("{T}", concat!("Tr0ub4", "dor3xK")),
    ("{M}", concat!("aaBB", "11cc")),
    ("{P}", concat!("9fQz7L", "m2Vw8R")),
];

fn pieced(text: &str) -> String {
    let put = |text: String, (named, one): &(&str, &str)| text.replace(named, one);
    PIECES_OF_ONE.iter().fold(text.to_owned(), put)
}

#[test]
fn whatever_is_joined_to_a_piece_of_a_secret_goes_with_it() {
    for text in [
        "const password = \"{T}\" +\n  \"{P}\";\nport = 1\n",
        "const password = \"{T}\" + // the rest\n  \"{P}\";\nport = 1\n",
        "const password = \"{T}\"\n  + \"{P}\";\nport = 1\n",
        "const password = \"{T}\" + \"{P}\";\nport = 1\n",
        "password = '{T}' +\r\n '{M}' +\r\n '{P}'\r\nport = 1\r\n",
        "password = (\"{T}\"\n  \"{M}\"\n  \"{P}\")\nport = 1\n",
        "password = \"{T}\" \\\n  \"{M}\" \\\n  \"{P}\"\nport = 1\n",
        "$password = '{T}' .\n  '{P}';\nport = 1\n",
        "$password = '{T}'.'{P}';\nport = 1\n",
        "password = \"{T}\" & _\n  \"{P}\"\nport = 1\n",
        "password = \"{T}\" ..\n  \"{P}\"\nport = 1\n",
        "$password = \"{T}\" + `\n  \"{P}\"\nport = 1\n",
        "$env:API_KEY={T}`\n{P}\nport = 1\n",
        "tool --password {T}`\n{P}\nport = 1\n",
        "+const password = \"{T}\" +\n+  \"{P}\";\n+port = 1\n",
        "const password = \"{T}\" +\n  // the other half\n\n  \"{P}\";\nport = 1\n",
        "password = \"{T}\" +\n  // was \"\u{1}\"\n  \"{P}\";\nport = 1\n",
        "password = (\"{T}\"\n  # the other half\n  \"{P}\")\nport = 1\n",
        "password = \"{T}\" /* one */ + /* two */ \"{P}\";\nport = 1\n",
        "password = (\"{T}\" \"{M}\" \"{P}\")\nport = 1\n",
        "char *password = \"{T}\" \"{M}\" \"{P}\";\nport = 1\n",
        "{\"content\":\"password = \\\"{T}\\\" +\\n  \\\"{P}\\\"\\nport = 1\\n\"}",
    ] {
        let said = hid(&pieced(text));
        assert_eq!(said.found.len(), 1, "{text} {said:?}");
        for (_, gone) in PIECES_OF_ONE {
            assert!(!said.text.contains(gone), "{}", said.text);
        }
        assert!(said.text.contains("port = 1"), "{}", said.text);
        assert_eq!(hid(&said.text).text, said.text);
    }
}

#[test]
fn what_only_stands_beside_a_secret_stays() {
    for (text, stays) in [
        ("password = \"{T}\"\n\"hello there\"\n", "\"hello there\""),
        ("password = \"{T}\",\n\"{P}\"\n", "{P}"),
        (
            "The password is \"{T}\". \"Hello\" is what it says.\n",
            "\"Hello\"",
        ),
        ("+password = \"{T}\"\n+\"hello\"\n", "+\"hello\""),
        ("`API_KEY={T}`\nHello there\n", "\nHello there"),
        (
            "$env:API_KEY = \"{T}\"\n& \"C:\\Shop\\shop.exe\" --sync\n",
            "& \"C:\\Shop\\shop.exe\" --sync",
        ),
        (
            "PGPASSWORD=\"{T}\" \"$HOME/bin/psql\" shop\n",
            "\"$HOME/bin/psql\"",
        ),
        (
            "curl -u \"ana:{T}\" \\\n  \"https://example.com/files\"\n",
            "example.com/files",
        ),
        (
            "url = \"https://example.com/?token={T}\" + \"&page=2\"\n",
            "&page=2",
        ),
    ] {
        let said = hid(&pieced(text));
        assert!(!said.text.contains(&pieced("{T}")), "{}", said.text);
        assert!(said.text.contains(&pieced(stays)), "{}", said.text);
    }
}

#[test]
fn a_secret_inside_of_a_joined_string_keeps_its_name() {
    let text = "password = \"{T}\" +\n  \"one&token={P}\"\n";
    let said = hid(&pieced(text));
    assert!(!said.text.contains(&pieced("{P}")), "{}", said.text);
    assert!(names(&said).iter().all(|one| !one.is_empty()), "{said:?}");
}

#[test]
fn a_private_key_that_a_shell_writes_row_by_row_goes_whole() {
    let (row, last) = (format!("{}Qz09", "MIIEvQIB".repeat(6)), pieced("{P}"));
    let dashes = "-".repeat(5);
    for (writes, quote, to) in [
        ("echo ", "'", " >> key.pem"),
        ("@echo ", "", ">> key.pem"),
        ("printf '%s\\n' ", "\"", " >> \"$HOME/key.pem\""),
        ("", "'", " | Out-File -Append key.pem"),
        (
            "echo ",
            "'",
            " >> /home/ana/projects/deployment/keys/server",
        ),
        (
            "echo ",
            "'",
            " | tee -a $HOME/projects/deployment/keys/server",
        ),
    ] {
        let said = |one: &str| format!("{writes}{quote}{one}{quote}{to}\n");
        let begins = said(&format!("{dashes}BEGIN PRIVATE KEY{dashes}"));
        let ends = said(&format!("{dashes}END PRIVATE KEY{dashes}"));
        let whole = [begins, said(&row), said(&last), ends, said("hello there")].concat();
        let hidden = hid(&whole);
        assert_eq!(names(&hidden), ["PRIVATE KEY"], "{whole}");
        assert!(!hidden.text.contains(&row), "{}", hidden.text);
        assert!(!hidden.text.contains(&last), "{}", hidden.text);
        assert!(hidden.text.contains("hello there"), "{}", hidden.text);
    }
}

#[test]
fn a_key_behind_a_sign_that_only_looks_like_one_of_a_shell_stays_hidden() {
    let row = format!("{}Qz09", "MIIEvQIB".repeat(6));
    let begins = format!("{0}BEGIN PRIVATE KEY", "-".repeat(5));
    for (before, after) in [
        ("\"", ">"),
        ("\"", "\"|"),
        ("'", "<br>"),
        ("\"", "\" | "),
        ("echo '", "' >"),
        ("echo '", "' | tee k; echo '"),
        ("echo '", "' | tee "),
        ("'", "' | Set-Content k; '"),
    ] {
        let text = format!("{before}{begins}{after}{row}\n");
        assert!(!hid(&text).text.contains(&row), "{text}");
    }
}

#[test]
fn every_line_of_a_key_is_told_however_its_letters_are_written() {
    let key = pem("PRIVATE KEY", true);
    let two: Vec<u8> = key.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let before = "hello there\n".repeat(60).into_bytes();
    for (file, first) in [
        (key.clone().into_bytes(), 1),
        (two.clone(), 1),
        ([before.clone(), two].concat(), 61),
        ([before, b"\0\n".to_vec(), key.into()].concat(), 62),
    ] {
        let told = told_whole(&file);
        assert_eq!(told.found.len(), 1);
        assert_eq!(told.lines, Vec::from_iter(first..first + 4));
    }
}

#[test]
fn letters_of_one_byte_and_of_two_in_one_file_hide_no_key() {
    let two = |text: &str, read: fn(u16) -> [u8; 2]| -> Vec<u8> {
        text.encode_utf16().flat_map(read).collect()
    };
    let key = pieced("\nAPI_KEY={T}\n");
    let key = key.as_str();
    let long = "hello there\n".repeat(60);
    for file in [
        [b"a\0".repeat(256), key.into()].concat(),
        [b"\0a".repeat(256), key.into()].concat(),
        [vec![0xff, 0xfe], two("hello", u16::to_le_bytes), key.into()].concat(),
        [long.clone().into_bytes(), two(key, u16::to_le_bytes)].concat(),
        [long.clone().into_bytes(), two(key, u16::to_be_bytes)].concat(),
        [long.into_bytes(), b"x".to_vec(), two(key, u16::to_le_bytes)].concat(),
        two(key, u16::to_le_bytes),
    ] {
        let named: Vec<_> = told(&file).into_iter().map(|one| one.named).collect();
        assert_eq!(named, ["API_KEY"]);
    }
    assert!(told(&two("hello there\nport=3000\n", u16::to_le_bytes)).is_empty());
    // Names of a program, one after another, are no name with its value.
    let names = "\u{1}\u{2}RegOpenToken\0\u{3}=\0\u{5}{T}\0\u{6}\u{7}".repeat(9);
    assert!(told(pieced(&names).as_bytes()).is_empty());
}

#[test]
fn each_secret_has_a_name_of_its_own_that_changes_with_it_and_says_nothing_of_it() {
    let here = tempfile::tempdir().unwrap();
    let key = VeilKey::here(here.path()).unwrap();
    let of = |text: &str| prints(text, Hides::Known, &key, "notes.md");
    let (one, two) = ("password=hunter2hunter2", "TOKEN=swordfish9swordfish");
    let both = of(&format!("{one}\n{two}\n"));
    assert_eq!(both.len(), 2);
    assert!(of(one).is_subset(&both) && of(two).is_subset(&both));
    assert_eq!(of(&format!("words\n\n{two}\nmore\n{one}")), both);

    let other = of("password=hunter3hunter3");
    assert!(other.is_disjoint(&both));
    assert!(both.iter().all(|print| !print.contains("hunter2")));
    assert!(prints(one, Hides::Known, &key, "other.md").is_disjoint(&both));
    assert!(of("no secret here").is_empty());
}

#[test]
fn a_key_of_many_lines_is_one_and_changes_with_any_of_them() {
    let here = tempfile::tempdir().unwrap();
    let key = VeilKey::here(here.path()).unwrap();
    let of = |text: &str| prints(text, Hides::Known, &key, "a.pem");
    let whole = pem("PRIVATE KEY", true);
    let last = whole.replacen("MIIEvQIB", "MIIEvQIC", 9);
    assert_eq!(of(&whole).len(), 1);
    assert_ne!(whole, last);
    assert!(of(&last).is_disjoint(&of(&whole)));
}

#[test]
fn each_line_that_holds_some_of_a_secret_is_told_with_what_is_shown_for_it() {
    let text = pieced("port = 1\r\npassword = \"{T}\" +\r\n  \"{P}\";\r\nlast\r\n");
    let veils = lines_veiled(&text);

    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(veils.len(), 2, "{veils:?}");
    assert!(veils[lines[1]].ends_with(DOTS) && veils[lines[1]].len() > DOTS.len());
    assert_eq!(veils[lines[2]], DOTS);
    assert!(lines_veiled("port = 1\nlast\n").is_empty());
}

#[test]
fn a_line_that_only_returns_does_not_move_the_ones_after_it() {
    let text = pieced("one\rtwo\rthree\nAPI_KEY={T}\nlast\n");
    let veils = lines_veiled(&text);
    let held: Vec<&String> = veils.keys().collect();
    assert_eq!(held, [&pieced("API_KEY={T}")]);
}

#[test]
fn a_text_taken_up_at_any_rest_reads_as_the_one_that_went_on() {
    let mut texts: Vec<String> = attacks().into_iter().map(|(text, _)| text).collect();
    texts.push(texts.join("\n"));
    texts.push(IN_SIGHT.join("\n").replace("{T}", T));
    texts.extend(after_quotes());
    for hides in [Hides::Known, Hides::Every] {
        for text in &texts {
            let lines: Vec<&str> = text.split_inclusive('\n').collect();
            let mut veiler = Veiler::new(hides, seal());
            for (nth, line) in lines.iter().enumerate() {
                veiler.part(line);
                let Some(rest) = veiler.rest() else {
                    continue;
                };
                // A few lines are enough to tell, and keep a long text quick.
                let next = lines[nth + 1..(nth + 25).min(lines.len())].concat();
                let mut gone_on = Veiler::new(hides, seal());
                gone_on.part(&lines[..=nth].concat());
                assert_eq!(
                    Veiler::after(rest, hides, seal()).part(&next),
                    gone_on.part(&next),
                    "{:?} then {next:?}",
                    lines[..=nth].concat()
                );
            }
        }
    }
}

#[test]
fn there_is_no_rest_while_something_is_open() {
    let begin = dashed("BEGIN PRIVATE KEY");
    let end = dashed("END PRIVATE KEY");
    for (hides, open, shut) in [
        (
            Hides::Known,
            format!("{begin}\n{ROW}\n"),
            format!("{end}\n"),
        ),
        (
            Hides::Known,
            format!("password: |\n  {T}\n"),
            "next: 1\n".into(),
        ),
        (
            Hides::Known,
            format!("password = \"\"\"\n{T}\n"),
            "\"\"\"\n".into(),
        ),
        (
            Hides::Known,
            format!("| user | password |\n|---|---|\n| me | {T} |\n"),
            "```\n".into(),
        ),
        (
            Hides::Known,
            "curl https://example.com \\\n".into(),
            format!("  -u admin:{T}\n"),
        ),
        (
            Hides::Known,
            format!("password = \"{T}\" +\n"),
            format!("  \"{T}\";\nnext: 1\n"),
        ),
        (
            Hides::Known,
            format!("password = \"{T}\"\n"),
            format!("  + \"{T}\";\nnext: 1\n"),
        ),
        (Hides::Every, "A=\"one\ntwo\n".into(), "three\"\n".into()),
    ] {
        let mut veiler = Veiler::new(hides, seal());
        veiler.part(&open);
        assert_eq!(veiler.rest(), None, "{open:?}");
        veiler.part(&shut);
        assert!(veiler.rest().is_some(), "{open:?}{shut:?}");
    }
}

#[test]
fn a_rest_kept_and_read_again_numbers_the_marks_as_the_whole_does() {
    let first = format!("one {TOKEN}\ntwo\n");
    let then = format!("three {TOKEN}\n");
    let mut veiler = Veiler::new(Hides::Known, seal());
    veiler.part(&first);

    let kept = serde_json::to_string(&veiler.rest().unwrap()).unwrap();
    let rest: Rest = serde_json::from_str(&kept).unwrap();
    let said = Veiler::after(rest, Hides::Known, seal()).part(&then);

    let whole = hid(&format!("{first}{then}"));
    assert!(whole.text.ends_with(&said.text), "{}", said.text);
    assert_eq!(said.found, whole.found[1..]);
}

// Each opens three quotes in its first line and has secrets after it.
fn after_quotes() -> Vec<String> {
    ["\"\"\"", "'''"]
        .iter()
        .flat_map(|quotes| {
            [
                format!("said {quotes} once\n"),
                format!("{quotes}\n"),
                format!("x = {quotes}\n"),
            ]
        })
        .map(|first| {
            format!(
                "{first}words\nsee {TOKEN}\nDB_PASSWORD={T}\npassword: |\n  {T}\nnext: 1\n\
                 curl https://example.com \\\n  -u admin:{T}\npassword = \"{T}\"\n\
                 {{\"password\":\"{T}\"}}\n''' then \"\"\"\npassword: {T}\n"
            )
        })
        .collect()
}

#[test]
fn three_quotes_nothing_closes_leave_a_rest_that_reads_as_the_whole_does() {
    for hides in [Hides::Known, Hides::Every] {
        let assigned = |text: &String| hides == Hides::Every && text.starts_with("x = ");
        for text in after_quotes().into_iter().filter(|text| !assigned(text)) {
            let (first, then) = text.split_once('\n').unwrap();
            let first = format!("{first}\n");
            let mut veiler = Veiler::new(hides, seal());
            let before = veiler.part(&first);
            let rest = veiler.rest();
            assert!(rest.is_some(), "{hides:?} {first:?}");

            let kept = serde_json::to_string(&rest.unwrap()).unwrap();
            let rest: Rest = serde_json::from_str(&kept).unwrap();
            let said = Veiler::after(rest, hides, seal()).part(then);

            let whole = veiled(&text, hides, &seal());
            assert_eq!(before.text + &said.text, whole.text, "{first:?}");
            assert_eq!(said.found, whole.found[before.found.len()..], "{first:?}");
            assert!(!said.text.contains(T), "{}", said.text);
        }
    }
}

#[test]
fn a_variable_whose_value_nothing_closed_yet_leaves_no_rest() {
    for quotes in ["\"\"\"", "'''"] {
        let first = format!("x = {quotes}\n");
        let mut veiler = Veiler::new(Hides::Every, seal());
        veiler.part(&first);

        assert_eq!(veiler.rest(), None, "{first:?}");
    }
}

#[test]
fn a_line_with_many_written_out_is_read_once() {
    let start = std::time::Instant::now();
    let blank = "\\n".repeat(400_000);
    let said = format!("{{\"a\": \"{blank}\", \"password\": \"Tr0ub4dor3xK\"}}");
    let shown = veiled(&said, Hides::Known, &Seal::new([0; 32], ""));
    assert_eq!(shown.found.len(), 1);
    assert!(!shown.text.contains("Tr0ub4dor3xK"));
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

#[test]
fn a_private_key_kept_in_binary_is_told_whatever_its_size_and_kind() {
    for (head, what) in crate::agent::KEYS_IN_BINARY {
        assert_eq!(told(head).len(), 1, "{what}");
    }
}

fn words_in_rows() -> String {
    let before = "ajar\topen\nalba\tdawn\nalero\teaves\nalfiler\tpin\n".repeat(8);
    let after =
        "caminata\tstroll\nclave\tkey\ncontrasena\taccess\nventanal\twindow\nzaguan\tisn't\n";
    format!("{before}alumbrado\tpass\n{after}")
}

#[test]
fn a_row_of_words_that_says_pass_is_no_title_of_a_column() {
    let rows = words_in_rows();
    let quoted = serde_json::json!({ "said": rows }).to_string();
    let listed: String = rows
        .lines()
        .enumerate()
        .map(|(nth, line)| format!("{}\t{line}\n", nth + 40))
        .collect();
    for text in [&rows, &quoted, &listed] {
        assert_eq!(&hid(text).text, text);
    }
}

#[test]
fn a_column_of_names_or_of_checks_is_left_as_it_is() {
    for text in [
        "| Clave | es |\n| :-- | :-- |\n| `openTheDoor` | Abrir |\n| `save` | Guardar |\n",
        "| Clave | Valor |\n| :-- | :-- |\n| closeEveryWindow | Cerrar |\n",
        "| Check | Pass |\n| :-- | :-- |\n| lint | yellow |\n| unit | Green |\n",
        "each row is identified by their title\n",
        "Rows are identified by title and not by place.\n",
    ] {
        assert_eq!(hid(text).text, text);
    }
}

#[test]
fn a_password_under_the_same_titles_is_still_hidden() {
    let rows = |titles: &str, row: &str| format!("{}{titles}\n{row}\n", words_in_rows());
    let after = [
        (rows("alumbrado\tpass", "router\thunter2x9"), "hunter2x9"),
        (
            rows("router\tpass", "salon\tcorrect-horse"),
            "correct-horse",
        ),
        (rows("user\tpassword", "me\tcorrecthorse"), "correcthorse"),
        (rows("usuario\tclave", "ana\topenTheDoor"), "openTheDoor"),
        (rows("equipo\tpass", "salon\tcorrecthorse"), "correcthorse"),
        (rows("Wi-Fi\tpass", "salon\tcorrecthorse"), "correcthorse"),
        (rows("cuentas\tpass", "banco\tcorrecthorse"), "correcthorse"),
        (
            rows("one\tpass\tnote", "me\tcorrecthorse\thome"),
            "correcthorse",
        ),
    ];
    for (text, gone) in &after {
        assert!(!hid(text).text.contains(gone), "{text}");
    }
    let second_table = format!(
        "{}cosa\tpassword\ncaja\tcorrecthorse\n",
        "uno\tdos\n".repeat(20)
    );
    still_there(&[
        ("equipo\tpass\nrouter\tcorrecthorse\n", "correcthorse"),
        (
            "a\tb\nc\td\nsitio\tpass\nrouter\tcorrecthorse\n",
            "correcthorse",
        ),
        (
            "| Usuario | Clave |\n|---|---|\n| ana | openTheDoor |\n",
            "openTheDoor",
        ),
        (
            "| Red | Clave |\n|---|---|\n| casa | openTheDoor |\n",
            "openTheDoor",
        ),
        ("| Clave |\n|---|\n| openTheDoor |\n", "openTheDoor"),
        (
            "| Clave | Lugar de uso |\n|---|---|\n| correcthorse | casa |\n",
            "correcthorse",
        ),
        (
            "| Descripción | Clave |\n|---|---|\n| la de casa | correcthorse |\n",
            "correcthorse",
        ),
        (
            "| Tipo | Clave |\n|---|---|\n| casa | correcthorse |\n",
            "correcthorse",
        ),
        (
            "| Test | Clave |\n|---|---|\n| casa | correcthorse |\n",
            "correcthorse",
        ),
        (&second_table, "correcthorse"),
        (
            "| Clave | es |\n|---|---|\n| hunter2x9 | casa |\n",
            "hunter2x9",
        ),
        (
            "| Clave | es |\n|---|---|\n| XkQvBnTr | casa |\n",
            "XkQvBnTr",
        ),
        (
            "| Host | Pass | Check |\n|---|---|---|\n| db | yellow | ok |\n",
            "yellow",
        ),
        (
            "| Check | Pass |\n|---|---|\n| db | hunter2x9 |\n",
            "hunter2x9",
        ),
        (
            "| Check | Password |\n|---|---|\n| db | yellowstone |\n",
            "yellowstone",
        ),
        ("create user me identified by tiger;\n", "tiger"),
        (
            "create user me identified by tiger default tablespace users\n",
            "tiger",
        ),
        (
            "create user me\n  identified by tiger enable editions\n",
            "tiger",
        ),
        (
            "run(\"create user me identified by tiger enable editions\")\n",
            "tiger",
        ),
        (
            "create user me identified by \\\n  tiger somewhere\n",
            "tiger",
        ),
        ("identified by tiger\n", "tiger"),
        ("identified by tiger account unlock\n", "tiger"),
        ("identified by 'tiger' somewhere\n", "tiger"),
        ("identified by t1ger99 somewhere\n", "t1ger99"),
        ("CREATE USER me IDENTIFIED BY tiger somewhere\n", "tiger"),
    ]);
}

#[test]
fn a_table_taken_up_later_reads_the_same_as_whole() {
    let text = words_in_rows().repeat(2);
    let whole = hid(&text).text;
    let mut said = String::new();
    let mut rest = Veiler::new(Hides::Known, seal()).rest().unwrap();
    for line in text.split_inclusive('\n') {
        let mut veiler = Veiler::after(rest, Hides::Known, seal());
        said.push_str(&veiler.part(line).text);
        let Some(next) = veiler.rest() else {
            break;
        };
        let kept = serde_json::to_string(&next).unwrap();
        rest = serde_json::from_str(&kept).unwrap();
        assert_eq!(rest, next);
    }
    assert!(
        whole.starts_with(&said) && said.lines().count() >= 32,
        "{said}"
    );
}

#[test]
fn a_password_is_the_same_one_however_the_format_of_a_file_writes_it() {
    let (open, close) = (dashed("BEGIN PRIVATE KEY"), dashed("END PRIVATE KEY"));
    let key = format!("{open}\n{ROW}\n{ROW}\n{close}\n");
    let quoted = "password: Zx9\"Kq7vR2mW5tY8\n".to_owned();
    for doc in [
        key,
        quoted,
        concat!("token: ghp_", "FAKEsecretTOKEN1234567890abcdefgh\n").into(),
    ] {
        let whole = serde_json::json!({ "text": doc }).to_string();
        let found = told(whole.as_bytes()).len();
        assert!(found > 0, "{whole}");
        assert_eq!(missing_turned(&whole, &doc), 0, "{whole}");
        assert_eq!(missing_turned(&whole, "nothing"), found, "{whole}");
    }
    let (made, doc) = (
        "{ \"password\": \"Zx9\\\"Kq7vR2mW5tY8\" }",
        "password: Zx9\"Kq7vR2mW5tY8\n",
    );
    assert!(!told(made.as_bytes()).is_empty());
    assert_eq!(missing_turned(made, doc), 0);
}
