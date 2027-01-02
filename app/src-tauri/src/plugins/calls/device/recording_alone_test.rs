use tisty_core::Paths;
use tisty_plugin::bridge::Method;
use tisty_plugin::family::door;
use tisty_plugin::record::Installed;

use super::*;
use crate::held;
use crate::housed::Housed;
use crate::plugins::door::lacks;
use crate::plugins::door::pass::testing::passing;
use crate::recording::Form;

#[test]
fn a_plugin_holding_only_the_leave_to_record_is_answered_with_the_file_tisty_kept() {
    let grants = json!([{ "id": "device.record", "required": false, "reach": "everything" }]);
    let record = json!({
        "id": "voice-notes", "name": "Voice notes", "version": "1.0.0", "api": "1.1.0",
        "print": "abc", "provenance": "reviewed", "declared": grants, "granted": grants,
    });
    let who = Installed::read(record.to_string().as_bytes()).unwrap();
    let method = Method::Next(door("device.record").unwrap());
    assert!(lacks::person(&who, method).is_none());

    let session = Housed::new(|at| {
        let paths = Paths::new(at.join("data"), at.join("config"));
        std::fs::create_dir_all(paths.docs()).unwrap();
        Mutex::new(Session::at(paths).unwrap())
    });
    let taken = Taken {
        bytes: b"\0\0\0\x1cftypM4A its words".to_vec(),
        form: Form::Mp4,
    };
    let at = kept(
        &session,
        &Mutex::default(),
        &passing(&who),
        ("recording", &taken),
    )
    .unwrap();

    let told = serde_json::to_value(settled(Ended::Kept(at.clone())).unwrap()).unwrap();
    assert_eq!(told["answer"], "done");
    assert_eq!(told["things"], json!([{ "attached": at }]));
    assert!(held(&session).paths.data().join(&at).is_file());
}
