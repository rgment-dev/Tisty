use serde_json::{Value, json};

use super::*;
use crate::given;
use crate::permission::rule_of;
use crate::trust::Provenance;

const AT: &str = "https://www.example.com/oauth2/authorize";
const FROM: &str = "https://api.example-files.com/oauth2/token";

fn service(at: &str, from: &str, hosts: &[&str]) -> Value {
    json!({ "signInAt": at, "keyFrom": from, "hosts": hosts })
}

fn one(hosts: &[&str]) -> Value {
    service(AT, FROM, hosts)
}

fn said(all: Value) -> Result<Reach, Refusal> {
    let all: Vec<SaidService> = serde_json::from_value(all).unwrap();
    reach(rule_of(SIGN_IN).unwrap(), &all)
}

fn grant(all: Value) -> Grant {
    Grant {
        id: SIGN_IN.to_owned(),
        required: false,
        reach: said(all).unwrap(),
        within: None,
    }
}

fn record(declared: Vec<Grant>, granted: Vec<Grant>) -> Installed {
    Installed {
        id: "files-board".to_owned(),
        name: "Files".to_owned(),
        version: "1.0.0".to_owned(),
        api: "1.1.0".to_owned(),
        print: "abc".to_owned(),
        provenance: Provenance::Reviewed,
        sealed_by: None,
        declared,
        granted,
        guides: Default::default(),
        linked: Vec::new(),
        stated: Default::default(),
    }
}

#[test]
fn what_the_manifest_names_is_read_back_as_it_was() {
    let grant = grant(json!([one(&["b.example.com", "a.example.com"])]));
    let all = given(&record(vec![grant.clone()], vec![grant]));
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].sign_in_at.as_str(), AT);
    assert_eq!(all[0].key_from.as_str(), FROM);
    assert_eq!(all[0].hosts, ["a.example.com", "b.example.com"]);
}

#[test]
fn what_was_not_given_is_only_declared() {
    let record = record(vec![grant(json!([one(&["a.example.com"])]))], Vec::new());
    assert!(given(&record).is_empty());
    assert_eq!(declared(&record).len(), 1);
}

#[test]
fn only_a_bare_https_address_with_a_name_is_one_of_a_service() {
    assert!(address(AT).is_some());
    for wrong in [
        "http://www.example.com/a",
        "https://www.example.com:8443/a",
        "https://me@www.example.com/a",
        "https://me:word@www.example.com/a",
        "https://www.example.com/a?to=1",
        "https://www.example.com/a#there",
        "https://203.0.113.5/a",
        "https://[2001:db8::1]/a",
        "https://localhost/a",
        "https://signin.localhost/a",
        "https://intranet/a",
        "https://www.example.com./a",
        "www.example.com/a",
        "",
    ] {
        assert!(address(wrong).is_none(), "{wrong}");
    }
}

#[test]
fn a_service_named_badly_is_refused_whole() {
    let six: Vec<String> = (0..6).map(|n| format!("h{n}.example.com")).collect();
    let six: Vec<&str> = six.iter().map(String::as_str).collect();
    let many: Vec<Value> = (0..6)
        .map(|n| {
            service(
                &format!("https://s{n}.example.com/a"),
                FROM,
                &["a.example.com"],
            )
        })
        .collect();
    for wrong in [
        json!([]),
        json!(many),
        json!([one(&[])]),
        json!([one(&six)]),
        json!([one(&["a.example.com", "a.example.com"])]),
        json!([one(&["*.example.com"])]),
        json!([one(&["A.example.com"])]),
        json!([one(&["a.example.com:8443"])]),
        json!([one(&["a.example.com b.example.com"])]),
        json!([one(&["203.0.113.5"])]),
        json!([service(
            "http://www.example.com/a",
            FROM,
            &["a.example.com"]
        )]),
        json!([service(
            AT,
            "https://api.example.com/a?b=c",
            &["a.example.com"]
        )]),
        json!([one(&["a.example.com"]), one(&["b.example.com"])]),
    ] {
        assert!(said(wrong.clone()).is_err(), "{wrong}");
    }
}

#[test]
fn a_new_version_is_asked_about_whatever_widens_one_service() {
    let other = |hosts: &[&str]| service("https://id.other.com/a", "https://id.other.com/t", hosts);
    let had = grant(json!([
        one(&["a.example.com", "b.example.com"]),
        other(&["api.other.com"])
    ]));
    for fine in [
        json!([
            one(&["a.example.com", "b.example.com"]),
            other(&["api.other.com"])
        ]),
        json!([one(&["a.example.com"])]),
        json!([other(&["api.other.com"])]),
    ] {
        assert!(had.covers(&grant(fine.clone())), "{fine}");
    }
    for wider in [
        json!([one(&["a.example.com", "c.example.com"])]),
        // The same names, given to another service.
        json!([one(&["a.example.com", "api.other.com"])]),
        json!([service(AT, "https://id.other.com/t", &["a.example.com"])]),
        json!([service(
            "https://www.example.com/else",
            FROM,
            &["a.example.com"]
        )]),
    ] {
        assert!(!had.covers(&grant(wider.clone())), "{wider}");
    }
}

#[test]
fn what_does_not_read_as_a_service_gives_nothing() {
    let mut broken = grant(json!([one(&["a.example.com"])]));
    broken.reach = Reach::Hosts(vec!["a.example.com".to_owned()]);
    let asked = grant(json!([one(&["a.example.com"])]));
    assert!(!broken.covers(&asked));
    assert!(given(&record(vec![asked], vec![broken])).is_empty());
}

/// How 1.61.1 reads a record: every shape is closed there, and one it does not know loses the whole of it.
mod in_1_61_1 {
    use std::collections::BTreeMap;

    use serde::Deserialize;
    use serde_json::Value;

    #[derive(Deserialize)]
    #[serde(rename_all = "lowercase")]
    #[allow(dead_code)]
    pub enum Reach {
        Everything,
        List(String),
        Folder(String),
        Diary,
        Root(Value),
        Type(String),
        Hosts(Vec<String>),
        Event(String),
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    pub struct Grant {
        pub id: String,
        required: bool,
        pub reach: Reach,
        within: Option<String>,
    }

    #[derive(Default, Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    pub struct Stated {
        tisty: Option<String>,
        #[serde(default)]
        platforms: Vec<String>,
        #[serde(default)]
        whys: Vec<Why>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    pub struct Why {
        id: String,
        reach: Reach,
        why: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    pub struct Installed {
        id: String,
        name: String,
        version: String,
        api: String,
        print: String,
        provenance: String,
        sealed_by: Option<String>,
        pub declared: Vec<Grant>,
        pub granted: Vec<Grant>,
        #[serde(default)]
        guides: BTreeMap<String, String>,
        #[serde(default)]
        linked: Vec<String>,
        #[serde(default)]
        stated: Stated,
    }
}

#[test]
fn the_released_version_opens_a_record_with_accounts() {
    let grant = grant(json!([one(&["a.example.com"])]));
    let mut kept = record(vec![grant.clone()], vec![grant.clone()]);
    kept.stated.whys = vec![crate::runs::Why {
        id: SIGN_IN.to_owned(),
        reach: grant.reach,
        why: "To keep your files.".to_owned(),
    }];
    let said = serde_json::to_vec(&kept).unwrap();
    let read: in_1_61_1::Installed = serde_json::from_slice(&said).unwrap();
    assert_eq!((read.declared.len(), read.granted.len()), (1, 1));
    assert_eq!(read.granted[0].id, SIGN_IN);
    assert!(matches!(&read.granted[0].reach, in_1_61_1::Reach::Hosts(all) if all.len() == 1));
}

#[test]
fn what_that_version_took_out_is_there_on_the_way_back() {
    let cache = tempfile::tempdir().unwrap();
    let grant = grant(json!([one(&["a.example.com"])]));
    let whole = record(vec![grant.clone()], vec![grant.clone()]);
    given::beside(cache.path(), &whole, || Ok::<_, std::io::Error>(())).unwrap();
    let mut back = record(vec![grant], Vec::new());
    assert!(given::put_back(cache.path(), &mut back, &|_, now| now));
    assert_eq!(super::given(&back), super::given(&whole));
}

#[test]
fn a_record_that_names_an_account_of_home_gives_none() {
    let home = grant(json!([one(&["nas.local"])]));
    assert!(given(&record(vec![home.clone()], vec![home])).is_empty());
}
