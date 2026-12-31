use super::*;

#[cfg(tisty_flag = "plugin_api_next")]
fn given_again(cache: &Path) {
    super::given_again(cache, &|_, now| now);
}

#[test]
fn what_tisty_does_not_serve_yet_stops_the_plugin_that_asks_for_it_even_as_optional() {
    for required in [true, false] {
        let folder = loose(&[perm("store.own", true), perm("share.folio", required)]);
        let package = Package::from_contents(read_folder(folder.path()).unwrap().unwrap()).unwrap();

        let why = admit(&package, Provenance::Listed).unwrap_err();

        assert!(why.to_string().contains("share.folio"), "{why}");
        assert_eq!(said(&refused(&why))["code"], "notYet", "{required}");
        assert_eq!(said(&refused(&why))["about"], "share.folio", "{required}");
    }
}

#[test]
fn a_record_from_before_lets_go_of_what_is_not_served_and_keeps_the_rest() {
    let cache = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(records_at(cache.path())).unwrap();
    let (_folder, judged) = judged_listed(&[perm("store.own", true)]);
    let mut record = chosen(&judged, "all", false, true, cache.path()).unwrap();
    record.granted.push(grant("share.folio", Reach::Everything));
    record
        .declared
        .push(grant("share.folio", Reach::Everything));
    recorded(cache.path(), record.clone()).unwrap();

    let_go_unserved(cache.path());

    let kept = record_of(cache.path(), &record.id).unwrap();
    assert_eq!(granted_ids(&kept), ["store.own"]);
    assert_eq!(kept.declared, record.declared);
}

#[test]
fn only_a_plugin_that_does_not_open_says_where_its_author_keeps_it() {
    let cache = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(records_at(cache.path())).unwrap();
    let (_folder, judged) = judged_loose(&[perm("store.own", true)]);
    let open = chosen(&judged, "all", false, true, cache.path()).unwrap();
    written(cache.path(), &open, &judged).unwrap();
    let old = Installed {
        api: "0.9.0".to_owned(),
        ..open.clone()
    };
    let told = |record: &Installed, backed: bool| {
        let row = row_of(
            cache.path(),
            record,
            true,
            &tisty_plugin::safe::Launches::default(),
            &tisty_plugin::health::Marks::default(),
            backed,
            &Locales::new(),
        );
        (row.why, row.repository)
    };
    let kept = tisty_plugin::manifest::repository(judged.package.manifest());

    assert!(kept.is_some());
    assert_eq!(told(&old, true), (Some("apiOther"), kept));
    assert_eq!(told(&open, true), (None, None));
    assert_eq!(told(&open, false), (Some("unbacked"), None));
}

#[test]
fn an_untouched_plugin_that_breaks_a_newer_rule_says_which_and_one_that_changed_is_not_vouched_for()
{
    let cache = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(records_at(cache.path())).unwrap();
    let (_folder, judged) = judged_loose(&[perm("store.own", true)]);
    let open = chosen(&judged, "all", false, true, cache.path()).unwrap();
    written(cache.path(), &open, &judged).unwrap();
    let folder = cache.path().join(PACKAGES).join(&open.id);
    let first = std::fs::read_to_string(folder.join("manifest.json")).unwrap();
    let approved_with = |more: &str| {
        let text = first.replacen('{', &format!("{{{more},"), 1);
        std::fs::write(folder.join("manifest.json"), text).unwrap();
        let laid = tisty_plugin::approved::laid(&folder).unwrap();
        let record = Installed {
            print: laid.print(),
            ..open.clone()
        };
        recorded(cache.path(), record.clone()).unwrap();
        record
    };
    let backs = backs_at(cache.path());
    let told = |record: Installed| {
        let (record, backed) = judged_now(cache.path(), record, &backs, |_| false).unwrap();
        let row = row_of(
            cache.path(),
            &record,
            true,
            &tisty_plugin::safe::Launches::default(),
            &tisty_plugin::health::Marks::default(),
            backed,
            &Locales::new(),
        );
        (row.standing, row.why, row.about, row.repository.is_some())
    };

    let about = |named: &str| Some(named.to_owned());
    for (named, why) in [("mermaid@13", "libraryLent"), ("mermaid@11", "library")] {
        let record = approved_with(&format!(r#""uses":["{named}"]"#));
        assert_eq!(told(record), ("disabled", Some(why), about(named), true));
    }
    let record = approved_with(r#""ends":"2.0.0""#);
    assert_eq!(told(record).1, Some("malformed"));

    let record = approved_with(r#""uses":["mermaid@13"]"#);
    std::fs::write(folder.join("more.js"), "1").unwrap();
    assert_eq!(told(record), ("disabled", Some("unbacked"), None, false));
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn what_a_tisty_without_the_next_minor_took_out_of_a_record_is_there_again_and_goes_with_the_plugin()
 {
    let tmp = tempfile::tempdir().unwrap();
    let paths = tisty_core::Paths::new(tmp.path().join("data"), tmp.path().join("config"));
    let cache = paths.plugins();
    let (_folder, judged) = judged_listed(&[perm("store.own", true)]);
    let mut record = chosen(&judged, "all", false, true, &cache).unwrap();
    for held in [&mut record.declared, &mut record.granted] {
        held.push(grant("tasks.close", Reach::Everything));
    }
    written(&cache, &record, &judged).unwrap();
    let older = Installed {
        granted: vec![grant("store.own", Reach::Everything)],
        ..record.clone()
    };
    let at = records_at(&cache).join(format!("{}.json", record.id));
    std::fs::write(&at, serde_json::to_vec(&older).unwrap()).unwrap();

    given_again(&cache);
    let back = record_of(&cache, &record.id).unwrap();
    assert_eq!(granted_ids(&back), ["store.own", "tasks.close"]);

    recorded(&cache, older.clone()).unwrap();
    given_again(&cache);
    let back = record_of(&cache, &record.id).unwrap();
    assert_eq!(granted_ids(&back), ["store.own"]);

    recorded(&cache, record.clone()).unwrap();
    removed(&paths, &record).unwrap();
    std::fs::write(&at, serde_json::to_vec(&older).unwrap()).unwrap();
    given_again(&cache);
    let back = record_of(&cache, &record.id).unwrap();
    assert_eq!(granted_ids(&back), ["store.own"]);
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn what_was_told_as_not_saved_is_not_given_at_the_next_start() {
    let tmp = tempfile::tempdir().unwrap();
    let cache = tmp.path();
    let (_folder, judged) = judged_listed(&[perm("store.own", true)]);
    let mut record = chosen(&judged, "all", false, true, cache).unwrap();
    record
        .declared
        .push(grant("tasks.close", Reach::Everything));
    written(cache, &record, &judged).unwrap();
    let mut more = record.clone();
    more.granted.push(grant("tasks.close", Reach::Everything));

    // Another file takes its place: one system keeps it from that by the file, and another by its folder.
    let folder = records_at(cache);
    let at = folder.join(format!("{}.json", record.id));
    let sealed = |on: bool| {
        for one in [&at, &folder] {
            let mut access = std::fs::metadata(one).unwrap().permissions();
            access.set_readonly(on);
            std::fs::set_permissions(one, access).unwrap();
        }
    };
    sealed(true);
    assert!(recorded(cache, more).is_err());
    sealed(false);

    given_again(cache);
    let back = record_of(cache, &record.id).unwrap();
    assert_eq!(granted_ids(&back), ["store.own"]);
}

#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn what_comes_back_without_its_reading_stays_in_the_folder_reading_had_or_is_asked_again() {
    use crate::plugins::door::taken_back::widening_nothing;
    let tmp = tempfile::tempdir().unwrap();
    let cache = tmp.path();
    std::fs::create_dir_all(records_at(cache)).unwrap();
    let [work, other] = [(); 2].map(|()| tisty_core::model::FolderId::generate().to_string());
    let within = |id: &str, folder: &String| Grant {
        within: Some(folder.clone()),
        ..grant(id, Reach::Everything)
    };
    let mut whole = record(ID, "1.1.0", Provenance::Reviewed);
    whole.granted = vec![
        within("docs.read", &work),
        grant("mirror.out", Reach::Everything),
        within("mirror.in", &other),
        grant("tasks.close", Reach::Everything),
    ];
    whole.declared.clone_from(&whole.granted);
    let state = tisty_core::State::default();
    // An older Tisty leaves only what it knows, and there the person may take the reading back too.
    let after_an_older_one = |left: &[Grant]| {
        recorded(cache, whole.clone()).unwrap();
        let older = Installed {
            granted: left.to_vec(),
            ..whole.clone()
        };
        let at = records_at(cache).join(format!("{ID}.json"));
        std::fs::write(at, serde_json::to_vec(&older).unwrap()).unwrap();
        let hold = |was: &Installed, now| widening_nothing(&state, was, now, &[]);
        super::given_again(cache, &hold);
        record_of(cache, ID).unwrap()
    };

    let back = after_an_older_one(&[]);
    let close = grant("tasks.close", Reach::Everything);
    assert_eq!(back.granted, [within("mirror.out", &work), close]);
    assert!(back.is_unasked(&whole.granted[2]), "asked again");
    assert!(!back.is_unasked(&whole.granted[0]), "taken back");

    let reading = after_an_older_one(&whole.granted[..1]);
    assert_eq!(reading.granted, whole.granted);
}
