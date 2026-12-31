use super::*;

const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];
const WEBM: &[u8] = &[0x1a, 0x45, 0xdf, 0xa3, 1, 2, 3];
const MP4: &[u8] = b"\0\0\0\x1cftypM4A \0\0";

fn asked(kind: Kind) -> Asked {
    Asked {
        who: "Voice notes".into(),
        kind,
        seconds: 60,
    }
}

/// Says where by what it was and how much of it there is.
fn keeps() -> Keeps {
    Arc::new(|what| Ok(format!("{}.{}", what.bytes.len(), what.form.ending())))
}

fn going(kind: Kind) -> (Recorder, String, Receiver<Ended>) {
    let recorder = Recorder::default();
    let (label, waits) = recorder.starts(asked(kind), keeps()).unwrap();
    (recorder, label, waits)
}

#[test]
fn only_the_window_that_records_has_the_device_it_was_opened_for() {
    let (recorder, label, _waits) = going(Kind::Sound);
    let lets = |label: &str, what: PermissionKind| recorder.lets(label, &what);
    assert_eq!(
        lets(&label, PermissionKind::Microphone),
        PermissionResponse::Allow
    );
    assert_eq!(
        lets(&label, PermissionKind::Camera),
        PermissionResponse::Deny
    );
    for other in ["main", "quick", "view-1", "recorder-9"] {
        assert_eq!(
            lets(other, PermissionKind::Microphone),
            PermissionResponse::Deny
        );
        assert_eq!(
            lets(other, PermissionKind::Camera),
            PermissionResponse::Deny
        );
    }
    recorder.ends(&label, Ended::Declined);
    assert_eq!(
        lets(&label, PermissionKind::Microphone),
        PermissionResponse::Deny
    );
}

#[test]
fn what_is_no_device_is_left_to_the_engine() {
    let (recorder, label, _waits) = going(Kind::Photo);
    let clipboard = recorder.lets(&label, &PermissionKind::ClipboardRead);
    assert_eq!(clipboard, PermissionResponse::Default);
}

#[test]
fn one_at_a_time_and_the_next_has_a_window_of_its_own() {
    let (recorder, label, _waits) = going(Kind::Sound);
    assert!(recorder.starts(asked(Kind::Photo), keeps()).is_none());
    assert!(recorder.ends(&label, Ended::Declined));
    let (next, _waits) = recorder.starts(asked(Kind::Photo), keeps()).unwrap();
    assert_ne!(next, label);
    assert!(recorder.asked(&label).is_none());
    assert!(!recorder.ends(&label, Ended::Failed));
    assert_eq!(recorder.asked(&next), Some(asked(Kind::Photo)));
}

#[test]
fn what_is_accepted_is_kept_whole_and_closing_after_takes_nothing_back() {
    for (kind, bytes, form) in [
        (Kind::Sound, WEBM, Form::Webm),
        (Kind::Sound, MP4, Form::Mp4),
        (Kind::Photo, JPEG, Form::Jpeg),
    ] {
        let (recorder, label, waits) = going(kind);
        accepted(&recorder, &label, bytes).unwrap();
        recorder.ends(&label, Ended::Declined);
        let at = format!("{}.{}", bytes.len(), form.ending());
        assert_eq!(waits.try_recv(), Ok(Ended::Kept(at)));
        assert!(waits.try_recv().is_err());
    }
}

#[test]
fn what_is_not_what_was_asked_is_refused_and_the_person_can_try_again() {
    for (kind, bytes) in [
        (Kind::Photo, WEBM),
        (Kind::Sound, JPEG),
        (Kind::Sound, b"MZ\x90\0\x03".as_slice()),
        (Kind::Sound, b"".as_slice()),
        (Kind::Photo, b"<svg/>".as_slice()),
    ] {
        let (recorder, label, waits) = going(kind);
        assert!(accepted(&recorder, &label, bytes).is_err());
        assert!(waits.try_recv().is_err());
        assert!(recorder.asked(&label).is_some());
    }
}

#[test]
fn one_too_large_or_from_another_window_is_refused() {
    let (recorder, label, _waits) = going(Kind::Photo);
    let mut large = JPEG.to_vec();
    large.resize(LARGEST + 1, 0);
    assert_eq!(
        accepted(&recorder, &label, &large).unwrap_err().code,
        "attachmentTooBig"
    );
    assert_eq!(
        accepted(&recorder, "main", JPEG).unwrap_err().code,
        "notAllowed"
    );
}

#[test]
fn what_cannot_be_kept_stays_in_the_window_and_the_person_can_try_again() {
    let recorder = Recorder::default();
    let full = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let is_full = Arc::clone(&full);
    let keeps: Keeps = Arc::new(move |_| match is_full.load(Ordering::Relaxed) {
        true => Err(Refusal::of("cannotWrite")),
        false => Ok("attachments/recording.webm".into()),
    });
    let (label, waits) = recorder.starts(asked(Kind::Sound), keeps).unwrap();
    assert_eq!(
        accepted(&recorder, &label, WEBM).unwrap_err().code,
        "cannotWrite"
    );
    assert!(waits.try_recv().is_err());

    full.store(false, Ordering::Relaxed);
    accepted(&recorder, &label, WEBM).unwrap();
    assert!(matches!(waits.try_recv(), Ok(Ended::Kept(_))));
}

#[test]
fn leaving_tisty_stops_once_at_each_window_with_something_to_lose() {
    let (recorder, label, _waits) = going(Kind::Sound);
    assert_eq!(recorder.stays(), None);
    recorder.holds("recorder-9", true);
    assert_eq!(recorder.stays(), None);
    recorder.holds(&label, true);
    recorder.holds(&label, false);
    assert_eq!(recorder.stays(), None);
    recorder.holds(&label, true);
    assert_eq!(recorder.stays(), Some(label.clone()));
    assert_eq!(recorder.stays(), None);
    recorder.ends(&label, Ended::Declined);
    assert_eq!(recorder.stays(), None);
    let (next, _waits) = recorder.starts(asked(Kind::Sound), keeps()).unwrap();
    assert_eq!(recorder.stays(), None);
    recorder.holds(&next, true);
    assert_eq!(recorder.stays(), Some(next));
}

/// Closing the page stops its call and a permission taken back fails its pass: `device.record` waits on both.
#[cfg(tisty_flag = "plugin_api_next")]
#[test]
fn a_page_closed_or_a_permission_taken_back_cuts_the_recording_and_leaves_nothing() {
    use std::sync::atomic::AtomicUsize;

    use serde_json::json;
    use tisty_plugin::record::Installed;

    use crate::plugin_bridge::Calls;
    use crate::plugins::door::pass::testing::pass;
    use crate::plugins::kept::approved::Approved;

    let record = |granted: bool| {
        let asked = json!({ "id": "device.record", "required": false, "reach": "everything" });
        let record = json!({
            "id": "voice-notes", "name": "Voice notes", "version": "1.0.0", "api": "1.1.0",
            "print": "abc", "provenance": "reviewed", "declared": [asked],
            "granted": if granted { vec![asked.clone()] } else { Vec::new() },
        });
        Installed::read(record.to_string().as_bytes()).unwrap()
    };

    for closes in [true, false] {
        let app = tauri::test::mock_app();
        app.manage(Recorder::default());
        let (calls, approved) = (Calls::default(), Approved::default());
        assert!(approved.open(record(true)));
        let pass = pass(&record(true), "device.record");
        let ticket = calls.begin("voice-notes", "1").unwrap();
        let kept = Arc::new(AtomicUsize::new(0));
        let counts = Arc::clone(&kept);
        let keeps: Keeps = Arc::new(move |_| {
            counts.fetch_add(1, Ordering::Relaxed);
            Ok("attachments/recording.webm".into())
        });
        let recorder = app.state::<Recorder>();
        let (label, waits) = recorder.starts(asked(Kind::Sound), keeps).unwrap();
        recorder.holds(&label, true);
        let recording = Recording {
            app: app.handle().clone(),
            label: label.clone(),
            waits,
        };

        let looked = AtomicUsize::new(0);
        let ended = recording.ended(|| {
            let stopped = || ticket.stopped() || !pass.stands(&approved);
            if looked.fetch_add(1, Ordering::Relaxed) == 0 {
                assert!(!stopped(), "nothing cuts it while the page is there");
                match closes {
                    true => calls.cancel("voice-notes", "1"),
                    false => approved.renew(record(false)),
                }
            }
            stopped()
        });

        assert_eq!(ended, Ended::Declined, "closes: {closes}");
        assert!(accepted(&recorder, &label, WEBM).is_err());
        assert_eq!(kept.load(Ordering::Relaxed), 0);
        assert!(recorder.asked(&label).is_none());
        assert_eq!(recorder.stays(), None);
        assert!(recorder.starts(asked(Kind::Sound), self::keeps()).is_some());
    }
}
