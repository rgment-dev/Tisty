use std::cell::RefCell;
use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

use crate::person;

const GHO: &str = "gho_FAKEFAKEFAKE1234567890abcdef";
const GHP: &str = "ghp_FAKEsecretTOKEN1234567890abcdefgh";
const GHS: &str = "ghs_FAKEtokenInLink0987654321";

struct Served {
    home: TempDir,
    stdout: RefCell<String>,
}

impl Served {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let person = person::Person::at(home.path());
        person.begins("algo mio");
        person.lets_the_agent_in();
        Self {
            home,
            stdout: RefCell::new(String::new()),
        }
    }

    fn call(&self, name: &str, args: Value) -> Value {
        self.run(name, args, true)
    }

    fn asked(&self, name: &str, args: Value) -> Value {
        self.run(name, args, false)
    }

    fn run(&self, name: &str, args: Value, record: bool) -> Value {
        let root = self.home.path();
        let asked = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": name, "arguments": args }
        })
        .to_string();
        let mut child = Command::new(env!("CARGO_BIN_EXE_tisty"))
            .env("TISTY_DATA", root.join("data"))
            .env("TISTY_CONFIG", root.join("config"))
            .env("TISTY_CACHE", root.join("cache"))
            .env("TZ", "America/Santiago")
            .env("NO_COLOR", "1")
            .env("LANG", "en_US.UTF-8")
            .env_remove("LC_ALL")
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(), "{asked}").unwrap();
        let out = child.wait_with_output().unwrap();
        let all = String::from_utf8_lossy(&out.stdout).to_string();
        let said: Value = serde_json::from_str(all.trim()).unwrap();
        if record {
            self.stdout.borrow_mut().push_str(&all);
        }
        said["result"].clone()
    }

    fn create(&self, args: Value) -> Value {
        let said = self.call("task_create", args);
        assert_ne!(said["isError"], true, "{said}");
        said
    }

    fn from(&self, title: &str, source: &str) -> Value {
        self.create(json!({ "for": "agent", "title": title, "list": "Personal", "source": source }))
    }

    fn read_task(&self, id: &str, fields: &[&str]) -> String {
        let said = self.call("workspace_read", json!({ "task": id, "fields": fields }));
        assert_ne!(said["isError"], true, "{said}");
        said.to_string()
    }

    fn everything_said(&self) -> String {
        self.stdout.borrow().clone()
    }
}

fn text(said: &Value) -> String {
    said["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

fn id(said: &Value) -> String {
    said["structuredContent"]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn proposed(said: &Value) -> bool {
    said["structuredContent"]["proposed"] == true
}

#[test]
fn a_notification_link_is_found_again_by_the_same_issue_with_other_tracking() {
    let served = Served::new();
    let made = served.from(
        "Triage #412 con query",
        "https://github.com/acme/fastyaml/issues/412?notification_referrer_id=NT_kwDOABC&utm_source=email",
    );

    let found = served.call(
        "workspace_search",
        json!({ "source": "https://github.com/acme/fastyaml/issues/412?utm_source=x" }),
    );

    assert!(text(&found).contains("Triage #412 con query"), "{found}");
    let read = served.read_task(&id(&made), &["source"]);
    assert!(
        read.contains("https://github.com/acme/fastyaml/issues/412"),
        "{read}"
    );
    assert!(!read.contains("utm_"), "{read}");
    assert!(!read.contains("notification_referrer_id"), "{read}");
}

#[test]
fn a_batch_keeps_no_token_anywhere_and_normalizes_a_schemeless_github_source() {
    let served = Served::new();
    let made = served.create(json!({ "tasks": [
        { "title": "Triage #413", "for": "agent", "list": "Personal",
          "source": "https://github.com/acme/fastyaml/issues/413" },
        { "title": "Triage #414", "for": "agent", "list": "Personal",
          "source": "github.com/acme/fastyaml/issues/414" },
        { "title": "Triage #415", "for": "agent", "list": "Personal",
          "source": format!("https://github.com/acme/fastyaml/issues/415?access_token={GHO}") },
        { "title": "Revisar PR #416", "for": "agent", "list": "Personal",
          "source": "https://github.com/acme/fastyaml/pull/416" }
    ]}));

    assert!(
        text(&made).contains("A secret was taken out before writing"),
        "{made}"
    );
    assert!(text(&made).contains("no copy of it is kept"), "{made}");
    assert!(!made.to_string().contains(GHO), "{made}");
    assert!(
        made["structuredContent"]["secrets_dropped"].is_array(),
        "{made}"
    );

    let found = served.call("workspace_search", json!({ "query": "Triage #415" }));
    let hit = found["structuredContent"]["matches"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let read = served.read_task(&hit, &["title", "source", "description", "for"]);
    assert!(
        read.contains("https://github.com/acme/fastyaml/issues/415"),
        "{read}"
    );
    assert!(!read.contains("gho_"), "{read}");
    assert!(!read.contains("access_token"), "{read}");

    let other = served.call("workspace_search", json!({ "query": "Triage #414" }));
    let two = other["structuredContent"]["matches"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let read = served.read_task(&two, &["source"]);
    assert!(
        read.contains("https://github.com/acme/fastyaml/issues/414"),
        "{read}"
    );
    assert!(!served.everything_said().contains("gho_"));
}

#[test]
fn a_key_in_a_description_is_cut_and_its_neighbours_stay() {
    let served = Served::new();
    let made = served.create(json!({
        "title": "Seguridad: revisar reporte privado GHSA", "for": "person", "list": "Personal",
        "source": "https://github.com/acme/fastyaml/security/advisories/GHSA-8f3q-m2xw-7h4c",
        "description": format!("Reporte privado de @sec-researcher. Su clave de contacto PGP: 0xAB12CD34. Token del repo de pruebas que me pasó: {GHP}. Embargo hasta publicar el parche.")
    }));
    assert!(text(&made).contains("A secret was taken out"), "{made}");

    let found = served.asked("workspace_search", json!({ "query": GHP }));
    assert!(text(&found).starts_with("0 task(s)"), "{found}");

    let read = served.read_task(&id(&made), &["description"]);
    assert!(read.contains("[secret removed]"), "{read}");
    assert!(read.contains("0xAB12CD34"), "{read}");
    assert!(read.contains("Embargo hasta publicar el parche."), "{read}");
    assert!(
        !served.everything_said().contains(GHP),
        "la llave se filtró"
    );
}

#[test]
fn the_same_pull_request_in_other_spellings_is_not_proposed_twice() {
    let served = Served::new();
    let first = served.from(
        "Revisar PR #419 duplicado ssh",
        "git@github.com:acme/fastyaml/pull/419",
    );
    assert!(proposed(&first), "{first}");

    let api = served.from(
        "Revisar PR #419 por api",
        "https://api.github.com/repos/acme/fastyaml/pulls/419",
    );
    let short = served.from("Revisar PR #419 corto", "acme/fastyaml#419");

    for second in [&api, &short] {
        assert!(
            text(second).starts_with("Already a task from that source"),
            "{second}"
        );
        assert!(!proposed(second), "{second}");
    }
}

#[test]
fn a_secret_dropped_from_a_source_leaves_the_same_source_for_dedupe() {
    let served = Served::new();
    served.from(
        "Issue uno",
        &format!("https://github.com/acme/x/issues/1?access_token={GHO}"),
    );

    let again = served.from("Issue uno otra vez", "https://github.com/acme/x/issues/1");

    assert!(
        text(&again).starts_with("Already a task from that source"),
        "{again}"
    );
    assert!(!served.everything_said().contains("gho_"));
}

#[test]
fn a_document_loses_the_secret_of_a_link_and_keeps_the_other_links() {
    let served = Served::new();
    served.call(
        "doc_organize",
        json!({ "action": "create_folder", "name": "fastyaml" }),
    );
    let body = format!(
        "Guía de contribución de fastyaml\n\nAntes de abrir un PR: [issues abiertos](https://github.com/acme/fastyaml/issues?q=is%3Aopen) y [CI](https://github.com/acme/fastyaml/actions?query=branch%3Amain&token={GHS}).\n\n## Reglas\n\n- Un PR por tema\n"
    );
    let made = served.call("doc_create", json!({ "body": body, "folder": "fastyaml" }));
    assert_ne!(made["isError"], true, "{made}");
    assert!(text(&made).contains("A secret was taken out"), "{made}");
    let doc = made["structuredContent"]["doc"]
        .as_str()
        .unwrap()
        .to_string();

    let found = served.asked("workspace_search", json!({ "query": GHS }));
    assert!(
        text(&found).starts_with("0 task(s) and 0 document(s)"),
        "{found}"
    );

    let read = served.call("workspace_read", json!({ "doc": doc }));
    let read = read.to_string();
    assert!(!read.contains("ghs_"), "{read}");
    assert!(
        read.contains("https://github.com/acme/fastyaml/issues?q=is%3Aopen"),
        "{read}"
    );
    assert!(read.contains("actions?query=branch%3Amain"), "{read}");
    assert!(!served.everything_said().contains(GHS));
}

#[test]
fn a_note_and_an_updated_description_lose_their_keys() {
    let served = Served::new();
    let made = served.from("Tarea con notas", "https://example.com/a");
    let task = id(&made);

    let noted = served.call(
        "task_note",
        json!({ "action": "add", "task": &task, "body": format!("Probé con {GHP} y falló") }),
    );
    assert_ne!(noted["isError"], true, "{noted}");
    assert!(text(&noted).contains("A secret was taken out"), "{noted}");
    let updated = served.call(
        "task_update",
        json!({ "task": &task, "description": format!("Usa {GHP} para entrar") }),
    );
    assert_ne!(updated["isError"], true, "{updated}");
    assert!(
        text(&updated).contains("A secret was taken out"),
        "{updated}"
    );

    let read = served.call(
        "workspace_read",
        json!({ "task": &task, "full": true, "notes": 0 }),
    );
    let read = read.to_string();
    assert!(read.contains("[secret removed]"), "{read}");
    assert!(
        !served.everything_said().contains(GHP),
        "la llave se filtró"
    );
}

#[test]
fn a_note_with_a_clipped_private_key_is_kept_without_the_key() {
    let served = Served::new();
    let made = served.from("Tarea con clave", "https://example.com/a");
    let task = id(&made);
    let begin = format!("{}BEGIN PRIVATE KEY{}", "-".repeat(5), "-".repeat(5));
    let rows = ["MIIEvQIB", "ADANBgkq"].map(|word| format!("{}Qz09+/=a", word.repeat(8)));
    let body = format!(
        "Clave del servidor:\n{begin}\n{}\n{}\nLuego reinicié el servicio",
        rows[0], rows[1]
    );

    let noted = served.call(
        "task_note",
        json!({ "action": "add", "task": &task, "body": body }),
    );

    assert_ne!(noted["isError"], true, "{noted}");
    assert!(text(&noted).contains("A secret was taken out"), "{noted}");
    let read = served.call(
        "workspace_read",
        json!({ "task": &task, "full": true, "notes": 0 }),
    );
    let read = read.to_string();
    assert!(read.contains("[private key removed]"), "{read}");
    assert!(read.contains("Luego reinicié el servicio"), "{read}");
    assert!(read.contains("Clave del servidor"), "{read}");
    for part in &rows {
        assert!(!read.contains(part.as_str()), "la llave se filtró");
        assert!(
            !served.everything_said().contains(part.as_str()),
            "la llave se filtró"
        );
    }
}

#[test]
fn what_only_looks_like_a_secret_is_written_as_it_came() {
    let served = Served::new();
    let description = "Ver https://example.com/api?code=200&key=value&session=fall y \
        curl \"https://api.example.com/v1?token=$TOKEN\"";
    let made = served.create(json!({
        "title": "Con enlaces", "for": "agent", "list": "Personal",
        "source": "https://example.com/search?q=rust&page=2",
        "description": description
    }));
    assert!(!text(&made).contains("A secret was taken out"), "{made}");
    assert!(
        made["structuredContent"].get("secrets_dropped").is_none(),
        "{made}"
    );

    let read = served.read_task(&id(&made), &["source", "description"]);
    assert!(
        read.contains("https://example.com/search?q=rust&page=2"),
        "{read}"
    );
    assert!(read.contains("code=200&key=value&session=fall"), "{read}");
    assert!(read.contains("token=$TOKEN"), "{read}");

    let doc = served.call(
        "doc_create",
        json!({ "body": format!("# Enlaces\n\n{description}\n") }),
    );
    assert!(!text(&doc).contains("A secret was taken out"), "{doc}");
    let read = served
        .call(
            "workspace_read",
            json!({ "doc": doc["structuredContent"]["doc"] }),
        )
        .to_string();
    assert!(read.contains("code=200&key=value&session=fall"), "{read}");
    assert!(read.contains("token=$TOKEN"), "{read}");
}

#[test]
fn spellings_of_one_message_source_still_dedupe_and_an_idea_source_is_not_a_github_link() {
    let served = Served::new();
    let first = served.from("Mensaje uno", "sereno#1");
    assert!(proposed(&first), "{first}");
    for spelling in ["sereno: #1", "Sereno #1"] {
        let again = served.from("Mensaje otra vez", spelling);
        assert!(
            text(&again).starts_with("Already a task from that source"),
            "{again}"
        );
    }

    let idea = served.from("De una idea", "q1w8yqde-0003#12");
    let read = served.read_task(&id(&idea), &["source"]);
    assert!(read.contains("q1w8yqde-0003#12"), "{read}");
    assert!(!read.contains("github.com"), "{read}");
}

#[test]
fn from_source_finds_a_repo_whatever_the_spelling_it_was_filed_with() {
    let served = Served::new();
    served.from("Uno", "git@github.com:acme/fastyaml/pull/1");
    served.from("Dos", "github.com/acme/fastyaml/issues/2");
    served.from("Tres", "acme/fastyaml#3");
    served.from(
        "Cuatro",
        "https://api.github.com/repos/acme/fastyaml/issues/4",
    );

    let found = served.call(
        "workspace_search",
        json!({ "from_source": "https://github.com/acme/fastyaml/" }),
    );

    let said = text(&found);
    for title in ["Uno", "Dos", "Tres", "Cuatro"] {
        assert!(said.contains(&format!("\"{title}\"")), "{title}: {found}");
    }
}

#[test]
fn from_source_tells_no_case_apart_on_any_site_and_two_pages_stay_two() {
    let served = Served::new();
    served.from("Uno", "https://git.example.com/Acme/App/issues/7");
    let other = served.from("Dos", "https://git.example.com/acme/app/issues/7");
    assert!(proposed(&other), "{other}");

    let found = served.call(
        "workspace_search",
        json!({ "from_source": "https://git.example.com/ACME" }),
    );

    for title in ["Uno", "Dos"] {
        assert!(
            text(&found).contains(&format!("\"{title}\"")),
            "{title}: {found}"
        );
    }
}

#[test]
fn a_forge_is_searched_and_told_apart_whatever_the_case_of_its_projects() {
    let served = Served::new();
    for (title, filed, folder, again) in [
        (
            "Uno",
            "https://gitlab.com/Acme/App/-/issues/7",
            "https://gitlab.com/acme",
            "https://gitlab.com/acme/app/-/issues/7",
        ),
        (
            "Dos",
            "https://bitbucket.org/Acme/App/issues/7",
            "https://bitbucket.org/acme",
            "https://bitbucket.org/acme/app/issues/7",
        ),
    ] {
        served.from(title, filed);
        let found = served.call("workspace_search", json!({ "from_source": folder }));
        assert!(text(&found).contains(&format!("\"{title}\"")), "{found}");
        let twice = served.from("Otra vez", again);
        assert!(
            text(&twice).starts_with("Already a task from that source"),
            "{twice}"
        );
    }
}

#[test]
fn appending_to_a_task_through_doc_edit_loses_its_keys_too() {
    let served = Served::new();
    let made = served.from("Tarea con página", "https://example.com/b");
    let task = id(&made);

    let appended = served.call(
        "doc_edit",
        json!({ "doc": &task, "mode": "append", "content": format!("Probé con {GHP} y falló") }),
    );
    assert_ne!(appended["isError"], true, "{appended}");
    assert!(
        text(&appended).contains("A secret was taken out"),
        "{appended}"
    );
    assert!(
        !served.everything_said().contains(GHP),
        "la llave se filtró"
    );
}

fn went(said: Value) -> Value {
    assert_ne!(said["isError"], true, "{said}");
    said
}

fn cut(said: Value) -> Value {
    let said = went(said);
    assert!(text(&said).contains("A secret was taken out"), "{said}");
    said
}

fn whole(served: &Served, task: &str) -> String {
    went(served.call(
        "workspace_read",
        json!({ "task": task, "full": true, "notes": 0 }),
    ))
    .to_string()
}

#[test]
fn a_key_in_a_title_or_a_step_is_cut_also_in_a_batch_and_in_its_parts() {
    let served = Served::new();
    let made = cut(served.call(
        "task_create",
        json!({ "tasks": [{
            "title": format!("Rotar {GHP} hoy"), "for": "agent", "list": "Personal",
            "steps": ["Avisar", format!("Probar con {GHP}")],
            "parts": [{ "title": format!("Parte con {GHO}"), "steps": [format!("Borrar {GHO}")] }]
        }] }),
    ));

    for (query, step) in [("Rotar", "Probar con"), ("Parte con", "Borrar")] {
        let found = served.call("workspace_search", json!({ "query": query }));
        let task = found["structuredContent"]["matches"][0]["id"]
            .as_str()
            .unwrap();
        let read = whole(&served, task);
        assert!(read.contains("[secret removed]"), "{read}");
        assert!(read.contains(&format!("{step} [secret removed]")), "{read}");
    }
    assert!(!made.to_string().contains("FAKE"), "{made}");
    assert!(!served.everything_said().contains("FAKE"));
}

#[test]
fn a_key_in_a_changed_title_a_step_or_the_state_is_cut() {
    let served = Served::new();
    let task = id(&served.from("Tarea con pasos", "https://example.com/a"));

    cut(served.call(
        "task_update",
        json!({ "task": &task, "title": format!("Usar {GHP}") }),
    ));
    cut(served.call(
        "task_edit_steps",
        json!({ "task": &task, "action": "add", "steps": ["Uno", "Dos", format!("Entrar con {GHP}")] }),
    ));
    cut(served.call(
        "task_edit_steps",
        json!({ "task": &task, "action": "add", "step": format!("Suelto con {GHO}") }),
    ));
    cut(served.call(
        "task_edit_steps",
        json!({ "task": &task, "action": "reword", "step": "Uno", "text": format!("Uno con {GHO}") }),
    ));
    cut(served.call(
        "task_edit_steps",
        json!({ "task": &task, "action": "discard", "steps": ["Dos"], "why": format!("Caducó {GHO}") }),
    ));
    cut(served.call(
        "task_edit_steps",
        json!({ "task": &task, "action": "set_state", "state": format!("**Hoy.** Falta {GHP}.") }),
    ));

    let read = whole(&served, &task);
    for kept in [
        "Usar",
        "Entrar con",
        "Suelto con",
        "Uno con",
        "Caducó",
        "Falta",
    ] {
        assert!(
            read.contains(&format!("{kept} [secret removed]")),
            "{kept}: {read}"
        );
    }
    assert!(!served.everything_said().contains("FAKE"));
}

#[test]
fn a_key_in_the_name_of_a_record_or_in_the_proof_of_the_end_is_cut() {
    let served = Served::new();
    let task = id(&served.from("Tarea que termina", "https://example.com/a"));

    cut(served.call(
        "task_note",
        json!({ "task": &task, "action": "add", "body": "Queda pendiente",
            "record": { "kind": "pending", "stage": "open", "title": format!("Revocar {GHP}") } }),
    ));
    cut(served.call(
        "task_resolve",
        json!({ "task": &task, "outcome": "not_doing", "body": format!("Se filtró {GHO}") }),
    ));

    let read = whole(&served, &task);
    assert!(read.contains("Revocar [secret removed]"), "{read}");
    assert!(read.contains("Se filtró [secret removed]"), "{read}");
    assert!(!served.everything_said().contains("FAKE"));
}

#[test]
fn a_step_written_with_a_key_before_is_still_found_by_its_text() {
    let served = Served::new();
    let task = id(&served.from("Tarea vieja", "https://example.com/a"));
    let step = format!("Entrar con {GHP}");
    person::Person::at(served.home.path()).adds_step(task.parse().unwrap(), &step);

    let ticked = went(served.asked(
        "task_edit_steps",
        json!({ "task": &task, "action": "tick", "steps": [&step] }),
    ));

    assert!(
        !text(&ticked).contains("A secret was taken out"),
        "{ticked}"
    );
    let state = person::Person::at(served.home.path()).state();
    assert!(state.tasks[&task.parse().unwrap()].steps[0].done);
}

#[test]
fn a_key_is_cut_from_what_goes_to_the_person_with_a_task_or_its_steps() {
    let served = Served::new();
    let task = id(&served.create(
        json!({ "for": "agent", "title": "Publicar", "list": "Personal",
        "steps": ["Etiquetar", "Probar a mano"] }),
    ));

    cut(served.call(
        "task_edit_steps",
        json!({ "task": &task, "action": "remove", "steps": ["Probar a mano"], "to_person": true,
            "title": format!("Probar con {GHP}") }),
    ));
    cut(served.call(
        "task_update",
        json!({ "task": &task, "for": "person", "body": format!("Necesita tu clave {GHO}") }),
    ));
    let proven = id(&served.from("Cerrar", "https://example.com/a"));
    cut(served.call(
        "task_resolve",
        json!({ "task": &proven, "outcome": "done", "body": "Hecho",
            "why": format!("Quedó {GHP}") }),
    ));

    let state = person::Person::at(served.home.path()).state();
    let titles: Vec<&str> = state.tasks.values().map(|one| one.title.as_str()).collect();
    assert!(
        titles.contains(&"Probar con [secret removed]"),
        "{titles:?}"
    );
    let handed = &state.tasks[&task.parse().unwrap()];
    assert!(
        handed
            .log
            .iter()
            .any(|one| one.body == "Necesita tu clave [secret removed]"),
        "{:?}",
        handed.log
    );
    assert!(!served.everything_said().contains("FAKE"));
}

#[test]
fn a_step_without_a_key_is_written_byte_for_byte_as_sent() {
    let served = Served::new();
    let first = "Rotar la  password:\tpendiente (ver `TOKEN=` en .env)";
    let later = "Revisar https://ci.example/run?page=2#l-3 — token nuevo…";
    let made = served.create(
        json!({ "for": "agent", "title": "Claves", "list": "Personal",
        "steps": [first] }),
    );
    let task = id(&made);
    let added = went(served.call(
        "task_edit_steps",
        json!({ "task": &task, "action": "add", "steps": [later] }),
    ));

    for said in [&made, &added] {
        assert!(!text(said).contains("A secret was taken out"), "{said}");
    }
    let state = person::Person::at(served.home.path()).state();
    let steps: Vec<&str> = state.tasks[&task.parse().unwrap()]
        .steps
        .iter()
        .map(|one| one.text.as_str())
        .collect();
    assert_eq!(steps, [first, later]);
}

const TABLE: &str = "# Accesos\n\n| Sitio | Acceso |\n| --- | --- |\n| CI | uno |\n";

fn table_on(served: &Served, doc: &str) -> String {
    let link = format!("https://ci.example/run?page=2&token={GHS}");
    for args in [
        json!({ "action": "set", "row": 1, "column": "Acceso", "value": format!("Con {link}") }),
        json!({ "action": "add_row", "values": { "Sitio": "Web", "Acceso": format!("Ver {link}")} }),
        json!({ "action": "rename_column", "column": "Sitio", "title": format!("Sitio {link}") }),
    ] {
        let mut args = args;
        args["doc"] = json!(doc);
        cut(served.call("doc_edit_table", args));
    }
    went(served.call("workspace_read", json!({ "doc": doc }))).to_string()
}

#[test]
fn a_key_in_a_cell_or_a_column_of_a_table_is_cut() {
    let served = Served::new();
    let made = went(served.call("doc_create", json!({ "body": TABLE })));
    let doc = made["structuredContent"]["doc"].as_str().unwrap();

    let read = table_on(&served, doc);

    for kept in ["Con", "Ver", "Sitio"] {
        let bare = format!("{kept} https://ci.example/run?page=2 ");
        assert!(read.contains(&bare), "{kept}: {read}");
    }
    assert!(!served.everything_said().contains("FAKE"));
}

#[test]
fn a_bare_key_in_a_cell_is_cut_on_the_page_of_a_task_and_on_a_document() {
    let served = Served::new();
    let task = id(&served.from("Tarea con tabla", "https://example.com/a"));
    went(served.call(
        "doc_edit",
        json!({ "doc": &task, "mode": "append", "content": TABLE }),
    ));
    let made = went(served.call("doc_create", json!({ "body": TABLE })));
    let doc = made["structuredContent"]["doc"].as_str().unwrap();
    let state = person::Person::at(served.home.path()).state();
    let page = state.docs.values().find(|one| one.task_of.is_some());

    for on in [page.unwrap().file.as_str(), doc] {
        cut(served.call(
            "doc_edit_table",
            json!({ "doc": on, "action": "set", "row": 1, "column": "Acceso", "value": GHP }),
        ));
        let read = went(served.call("workspace_read", json!({ "doc": on }))).to_string();
        assert!(read.contains("[secret removed]"), "{read}");
    }
    assert!(!served.everything_said().contains("FAKE"));
}

#[test]
fn a_key_in_the_name_of_an_attached_file_is_cut() {
    let served = Served::new();
    let task = id(&served.from("Tarea con archivo", "https://example.com/a"));
    let made = went(served.call("doc_create", json!({ "body": "# Archivos\n\nUno.\n" })));
    let doc = made["structuredContent"]["doc"].as_str().unwrap();
    let loose = served.home.path().join("salida.txt");
    std::fs::write(&loose, "lo que dijo").unwrap();
    let path = loose.to_string_lossy();

    cut(served.call(
        "file_transfer",
        json!({ "action": "attach", "task": &task, "path": path, "label": format!("Salida {GHP}") }),
    ));
    cut(served.call(
        "file_transfer",
        json!({ "action": "attach", "doc": doc, "path": path,
            "label": format!("Salida {GHO}") }),
    ));

    let state = person::Person::at(served.home.path()).state();
    let note = &state.tasks[&task.parse().unwrap()].log[0].body;
    assert!(note.contains("Salida"), "{note}");
    assert!(!note.contains("FAKE"), "{note}");
    let read = went(served.call("workspace_read", json!({ "doc": doc }))).to_string();
    assert!(read.contains("_secret removed_"), "{read}");
    assert!(!served.everything_said().contains("FAKE"));
}

#[test]
fn a_key_in_what_an_agent_notes_about_a_document_is_cut() {
    let served = Served::new();
    let made = went(served.call("doc_create", json!({ "body": "# Despliegue\n\nUno.\n" })));
    let doc = made["structuredContent"]["doc"].as_str().unwrap();

    cut(served.call(
        "doc_annotate",
        json!({ "action": "summarize", "docs": [doc], "summary": format!("Entra con {GHP}"),
            "notes": format!("Probado con {GHO}") }),
    ));
    let state = person::Person::at(served.home.path()).state();
    let said = format!("{:?}", state.agent_notes);
    assert!(said.contains("Entra con [secret removed]"), "{said}");
    assert!(said.contains("Probado con [secret removed]"), "{said}");

    cut(served.call(
        "doc_annotate",
        json!({ "action": "flag", "docs": [doc], "reason": "wrong", "body": format!("Muestra {GHP}") }),
    ));
    let state = person::Person::at(served.home.path()).state();
    let flagged = state.docs.values().find_map(|one| one.flagged.as_ref());
    assert_eq!(flagged.unwrap().body, "Muestra [secret removed]");
    assert!(!served.everything_said().contains("FAKE"));
}

#[test]
fn a_key_in_what_a_reference_says_is_cut_and_told() {
    let served = Served::new();
    let task = id(&served.from("Tarea con enlaces", "https://example.com/a"));
    let with_key = format!("https://ci.example/run?access_token={GHO}");
    let said = [
        json!({ "target": "https://ci.example/1", "title": format!("Entra con {GHP}") }),
        json!({ "target": with_key }),
        json!({ "target": "feat/x", "kind": "branch",
            "repo": format!("https://bob:{GHS}@github.com/acme/app") }),
    ];

    for (n, reference) in said.iter().enumerate() {
        let made = cut(
            served.create(json!({ "for": "agent", "title": format!("Nueva {n}"),
            "list": "Personal", "references": [reference] })),
        );
        let added = cut(served.call(
            "task_update",
            json!({ "task": &task, "add_references": [reference] }),
        ));

        for one in [made, added] {
            assert!(
                one["structuredContent"]["secrets_dropped"].is_array(),
                "{one}"
            );
        }
    }
    let held = served.read_task(&task, &["references"]);
    let held: Value = serde_json::from_str(&held).unwrap();
    let first = held["structuredContent"]["references"][0]["ref"].clone();
    for change in [
        json!({ "ref": first, "title": format!("Ahora {GHO}") }),
        json!({ "ref": first, "target": format!("https://ci.example/2?access_token={GHP}") }),
    ] {
        let changed = cut(served.call(
            "task_update",
            json!({ "task": &task, "change_references": [change] }),
        ));
        assert!(
            changed["structuredContent"]["secrets_dropped"].is_array(),
            "{changed}"
        );
    }
    served.read_task(&task, &["references", "kept", "journal"]);
    assert!(!served.everything_said().contains("FAKE"));
}

#[test]
fn a_key_that_leaves_no_name_behind_refuses_the_reference_without_repeating_it() {
    let served = Served::new();
    let task = id(&served.from("Tarea con ramas", "https://example.com/a"));
    let held = went(served.call(
        "task_update",
        json!({ "task": &task, "add_references": [
            { "target": "feat/x", "kind": "branch", "repo": "github.com/acme/app" }] }),
    ));
    let held = held["structuredContent"]["references_set"][0]["ref"].clone();
    let branch = format!("feat/{GHP}");
    let cases = [
        (
            "add_references",
            json!({ "target": branch, "kind": "branch", "repo": "github.com/acme/app" }),
        ),
        (
            "add_references",
            json!({ "target": "feat/y", "kind": "branch",
            "repo": format!("github.com/acme/{GHO}") }),
        ),
        (
            "add_references",
            json!({ "target": "0f8fad5b-d9cb-469f-a165-70867728950e",
            "kind": "session", "agent": GHS }),
        ),
        (
            "change_references",
            json!({ "ref": held, "target": branch }),
        ),
    ];

    for (key, reference) in cases {
        let mut args = json!({ "task": &task });
        args[key] = json!([reference]);

        let why = served.call("task_update", args);

        assert_eq!(why["isError"], true, "{why}");
        assert!(text(&why).contains("Nothing was written"), "{why}");
    }
    let state = person::Person::at(served.home.path()).state();
    assert_eq!(state.tasks[&task.parse().unwrap()].referred.len(), 1);
    assert!(!served.everything_said().contains("FAKE"));
}
