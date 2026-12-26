use super::*;
use crate::seed::Seed;

const CLOUD: &str = "01JSTORE";

#[path = "handing_frozen_test.rs"]
mod frozen;

fn machine(n: u8) -> SigningKey {
    SigningKey::from_bytes(&[n; 32])
}

fn cloud_key() -> CloudKey {
    CloudKey::of(&Seed::from_bytes(&[9; 32]))
}

fn asked(one_use: &OneUse) -> Ask {
    Ask::signed(
        "dev_b",
        "MacBook",
        &machine(2),
        one_use,
        CLOUD,
        1_761_400_000,
    )
}

const BY_1_60_ASK: &str = r#"{"v":1,"device":"dev_b","name":"MacBook","key":"gTl3Dqh9F19Wo1Rmw0x-zMuNipG07jeiXfYPW4_Js5Q","one_use":"WFV4TLPIx5bYSsk-j0pT2rC7MegJYAQs-ofwOkKTswg","commit":"gN93SD1DNoLT4yVfPxdOEMwq-P8kicWXvq0wPS4V9Is","cloud":"01JSTORE","at":1761400000,"sig":"DZgvzzHpuvI2tHHICrzxRRzjTODhwJP68-5OHfrQeKlacQCrQbutvq_GEar-H2a55kWeMw1BwjhouNRnSKKBBw"}"#;

const BY_1_60_ANSWER: &str = r#"{"v":1,"by":"dev_a","key":"iojj3XQJ8ZX9UtstPLpdcspnCb8dlBIb83SIAbQPb1w","from":"GovcqKtS1N0vl9dZo4JcfiLNLXy0cvceDJshHqXLB1k","sealed":"AR7ZcHqbrd2ORZ5X-am_2wZyW1K9-ylhPxgtloUnnDHE6xSoeicYXDnwIJNrSfkU","sig":"QgpxssmunrqqJhPvTozJXpOsugE0pvbORrp2Z1tN6PlGTNK4JJD9yhOBvmfhMBCrQioU7BqqJKdZilr7ysASDA"}"#;

// NIST ACVP ML-KEM-768 keyGen, tcId 26.
const ACVP_D: &str = "E34A701C4C87582F42264EE422D3C684D97611F2523EFE0C998AF05056D693DC";
const ACVP_Z: &str = "A85768F3486BD32A01BF9A8F21EA938E648EAE4E5448C34C3EB88820B159EEDD";
const ACVP_EK_SHA256: &str = "7799c9d8eef172aa78c073514f2f039c240de8c5cb61bca82ba0bc46041ce279";

fn fixed(secret: u8, reveal: u8, seed: u8) -> OneUse {
    OneUse {
        secret: Zeroizing::new([secret; 32]),
        reveal: Zeroizing::new([reveal; 32]),
        seed: Zeroizing::new([seed; 64]),
    }
}

fn kem_key(one_use: &OneUse) -> String {
    coded(&one_use.kem().encapsulation_key().to_bytes())
}

fn resigned(mut ask: Ask, kem: Option<String>) -> Ask {
    let signer = machine(2);
    ask.sig = coded(&signer.sign(&ask.said()).to_bytes());
    ask.kem = kem.map(|key| Kem {
        sig: coded(&signer.sign(&ask.kem_said(&key)).to_bytes()),
        key,
    });
    ask
}

fn signed_again(mut handed: Handed, ask: &Ask) -> Handed {
    handed.sig = coded(&machine(1).sign(&handed.said(&ask.digest())).to_bytes());
    handed
}

fn with_kem(ask: &Ask, change: impl FnOnce(&mut Kem)) -> Ask {
    let mut changed = ask.clone();
    change(changed.kem.as_mut().unwrap());
    changed
}

fn unmarked(ask: &Ask) -> String {
    let mut key = decoded::<32>(&ask.one_use).unwrap();
    key[31] &= !MARK;
    coded(&key)
}

fn flipped(said: &str, at: usize, by: u8) -> String {
    let mut bytes = URL_SAFE_NO_PAD.decode(said).unwrap();
    bytes[at] ^= by;
    coded(&bytes)
}

fn unhexed(said: &str) -> Vec<u8> {
    (0..said.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&said[at..at + 2], 16).unwrap())
        .collect()
}

fn sealed_with(cipher: &XChaCha20Poly1305) -> Vec<u8> {
    let mut sealed = vec![7u8; 32];
    cipher
        .encrypt_in_place(&NONCE.into(), b"ask", &mut sealed)
        .unwrap();
    sealed
}

fn fields(value: &impl Serialize) -> Vec<String> {
    let json = serde_json::to_value(value).unwrap();
    json.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn the_key_handed_to_an_ask_opens_only_with_that_ask_s_one_use_key() {
    let one_use = OneUse::minted().unwrap();
    let ask = asked(&one_use);
    assert!(ask.holds());

    let handed = handed(&ask, &cloud_key(), "dev_a", &machine(1)).unwrap();

    let got = handed.opened(&ask, &one_use).unwrap();
    assert_eq!(got.named_for(CLOUD), cloud_key().named_for(CLOUD));
    assert_eq!(handed.giver(), Some(machine(1).verifying_key()));
    assert!(handed.opened(&ask, &OneUse::minted().unwrap()).is_none());
}

#[test]
fn an_ask_changed_on_the_way_no_longer_holds() {
    let ask = asked(&OneUse::minted().unwrap());
    let other = OneUse::minted().unwrap();
    for changed in [
        Ask {
            one_use: coded(&other.public()),
            ..ask.clone()
        },
        Ask {
            device: "dev_c".into(),
            ..ask.clone()
        },
        Ask {
            cloud: "01JOTHER".into(),
            ..ask.clone()
        },
        Ask {
            at: ask.at + 1,
            ..ask.clone()
        },
        Ask {
            v: SAID + 1,
            ..ask.clone()
        },
    ] {
        assert!(!changed.holds(), "{changed:?}");
    }
}

#[test]
fn an_answer_changed_on_the_way_or_meant_for_another_ask_never_opens() {
    let one_use = OneUse::minted().unwrap();
    let ask = asked(&one_use);
    let handed = handed(&ask, &cloud_key(), "dev_a", &machine(1)).unwrap();
    let swapped_from = Handed {
        from: coded(&OneUse::minted().unwrap().public()),
        ..handed.clone()
    };
    let resigned = Handed {
        key: coded(machine(3).verifying_key().as_bytes()),
        ..handed.clone()
    };
    let later = Ask::signed(
        "dev_b",
        "MacBook",
        &machine(2),
        &one_use,
        CLOUD,
        ask.at + 60,
    );

    assert!(swapped_from.opened(&ask, &one_use).is_none());
    assert!(resigned.opened(&ask, &one_use).is_none());
    assert!(handed.opened(&later, &one_use).is_none());
}

#[test]
fn a_one_use_key_of_low_order_is_refused_rather_than_answered() {
    let ask = asked(&OneUse::minted().unwrap());
    let kem = ask.kem.clone().unwrap().key;
    let mut marked = [0u8; 32];
    marked[31] = MARK;
    let classic = resigned(
        Ask {
            one_use: coded(&[0u8; 32]),
            ..ask.clone()
        },
        None,
    );
    let hybrid = resigned(
        Ask {
            one_use: coded(&marked),
            ..ask.clone()
        },
        Some(kem.clone()),
    );
    let sound = resigned(ask, Some(kem));

    assert!(handed(&sound, &cloud_key(), "dev_a", &machine(1)).is_some());
    for low in [classic, hybrid] {
        assert!(low.holds());
        assert!(handed(&low, &cloud_key(), "dev_a", &machine(1)).is_none());
    }
}

#[test]
fn both_machines_read_one_code_and_another_ask_giver_or_reveal_reads_another() {
    let one_use = OneUse::minted().unwrap();
    let ask = asked(&one_use);
    let carried: Ask = serde_json::from_str(&serde_json::to_string(&ask).unwrap()).unwrap();
    let giver = machine(1).verifying_key();
    let reveal = one_use.revealed();

    let code = ask.code(&giver, &reveal).unwrap();

    assert_eq!(
        carried.code(&giver, &reveal).as_deref(),
        Some(code.as_str())
    );
    assert_eq!(code.len(), 23);
    assert!(code.split(' ').all(|five| five.len() == 5));
    assert_ne!(
        ask.code(&machine(3).verifying_key(), &reveal),
        Some(code.clone())
    );
    let other = OneUse::minted().unwrap();
    assert_ne!(asked(&other).code(&giver, &other.revealed()), Some(code));
}

#[test]
fn a_reveal_the_ask_did_not_commit_to_reads_no_code_at_all() {
    let one_use = OneUse::minted().unwrap();
    let ask = asked(&one_use);
    let giver = machine(1).verifying_key();

    assert_eq!(
        ask.code(&giver, &OneUse::minted().unwrap().revealed()),
        None
    );
    assert_eq!(ask.code(&giver, "not a reveal"), None);
    let recommitted = Ask {
        commit: OneUse::minted().unwrap().commit(),
        ..ask.clone()
    };
    assert!(!recommitted.holds());
}

#[test]
fn a_giver_carries_the_key_it_names() {
    let giver = Giver::of("dev_a", "Mac", &machine(1).verifying_key());
    let carried: Giver = serde_json::from_str(&serde_json::to_string(&giver).unwrap()).unwrap();

    assert_eq!(carried.key(), Some(machine(1).verifying_key()));
}

#[test]
fn an_answer_vouched_by_a_certified_share_key_names_its_person_and_only_for_its_ask() {
    let seed = Seed::from_bytes(&[8; 32]);
    let share = crate::identity::ShareKey::from_bytes(&[6; 32]);
    let when = jiff::Timestamp::from_second(1_761_400_000).unwrap();
    let certificate = seed.root().certify(&share.public(), when);
    let one_use = OneUse::minted().unwrap();
    let ask = asked(&one_use);
    let mut answer = handed(&ask, &cloud_key(), "dev_a", &machine(1)).unwrap();

    assert!(answer.vouch(&ask, &share, &certificate));

    assert!(matches!(
        answer.vouched_for(&ask, &[]),
        Verdict::Holds { person, .. } if person == seed.root().person()
    ));
    let other = asked(&OneUse::minted().unwrap());
    assert!(!matches!(
        answer.vouched_for(&other, &[]),
        Verdict::Holds { .. }
    ));
    let tampered = Handed {
        sealed: answer.from.clone(),
        ..answer.clone()
    };
    assert!(!matches!(
        tampered.vouched_for(&ask, &[]),
        Verdict::Holds { .. }
    ));
    let revoked = seed.root().revoke(&share.public(), when);
    assert!(matches!(
        answer.vouched_for(&ask, &[revoked]),
        Verdict::Revoked { .. }
    ));
    assert!(!answer.vouch(
        &ask,
        &crate::identity::ShareKey::from_bytes(&[2; 32]),
        &certificate
    ));
}

#[test]
fn a_hybrid_answer_carries_a_ciphertext_and_opens_only_with_both_secrets_of_its_ask() {
    let one_use = fixed(11, 12, 13);
    let ask = asked(&one_use);
    let handed = handed(&ask, &cloud_key(), "dev_a", &machine(1)).unwrap();

    let got = handed.opened(&ask, &one_use).unwrap();

    assert_eq!(got.named_for(CLOUD), cloud_key().named_for(CLOUD));
    let from = URL_SAFE_NO_PAD.decode(&handed.from).unwrap();
    assert_eq!(from.len(), KEM_SENT + 32);
    assert_eq!(from.len(), 1120);
    assert!(handed.opened(&ask, &fixed(21, 12, 23)).is_none());
    assert!(handed.opened(&ask, &fixed(11, 12, 23)).is_none());
    assert!(handed.opened(&ask, &fixed(21, 12, 13)).is_none());
}

#[test]
fn a_kem_taken_out_swapped_or_cut_is_never_answered() {
    let one_use = fixed(11, 12, 13);
    let ask = asked(&one_use);
    let later = Ask::signed(
        "dev_b",
        "MacBook",
        &machine(2),
        &one_use,
        CLOUD,
        ask.at + 60,
    );
    let kem = ask.kem.clone().unwrap();
    let changes = [
        (
            "kem taken out",
            Ask {
                kem: None,
                ..ask.clone()
            },
        ),
        (
            "another valid key",
            with_kem(&ask, |kem| kem.key = kem_key(&fixed(11, 12, 14))),
        ),
        (
            "signature altered",
            with_kem(&ask, |kem| kem.sig = flipped(&kem.sig, 0, 1)),
        ),
        (
            "key cut",
            with_kem(&ask, |kem| {
                kem.key = coded(&URL_SAFE_NO_PAD.decode(&kem.key).unwrap()[..1183]);
            }),
        ),
        (
            "signature cut",
            with_kem(&ask, |kem| kem.sig.truncate(kem.sig.len() - 4)),
        ),
        (
            "kem of another ask",
            Ask {
                kem: later.kem.clone(),
                ..ask.clone()
            },
        ),
        (
            "mark cleared with the kem kept",
            Ask {
                one_use: unmarked(&ask),
                ..ask.clone()
            },
        ),
    ];

    assert!(ask.holds() && later.holds());
    assert_ne!(later.kem.as_ref(), Some(&kem));
    for (what, changed) in changes {
        assert!(!changed.holds(), "{what}");
        assert!(
            handed(&changed, &cloud_key(), "dev_a", &machine(1)).is_none(),
            "{what}"
        );
    }
}

#[test]
fn an_ask_with_both_the_mark_and_the_kem_taken_out_is_not_answered() {
    let ask = asked(&fixed(11, 12, 13));
    let stripped = Ask {
        one_use: unmarked(&ask),
        kem: None,
        ..ask.clone()
    };

    assert!(!stripped.holds());
    assert!(handed(&stripped, &cloud_key(), "dev_a", &machine(1)).is_none());
}

#[test]
fn a_kem_key_out_of_range_is_refused_even_when_the_asker_signed_it() {
    let ask = asked(&fixed(11, 12, 13));
    let out_of_range = resigned(ask, Some(coded(&[0xFF; KEM_KEY])));

    assert!(out_of_range.holds());
    assert!(handed(&out_of_range, &cloud_key(), "dev_a", &machine(1)).is_none());
}

#[test]
fn a_hybrid_answer_changed_on_the_way_never_opens_even_signed_again() {
    let one_use = fixed(11, 12, 13);
    let ask = asked(&one_use);
    let share = crate::identity::ShareKey::from_bytes(&[6; 32]);
    let when = jiff::Timestamp::from_second(1_761_400_000).unwrap();
    let certificate = Seed::from_bytes(&[8; 32])
        .root()
        .certify(&share.public(), when);
    let mut answer = handed(&ask, &cloud_key(), "dev_a", &machine(1)).unwrap();
    assert!(answer.vouch(&ask, &share, &certificate));
    assert!(
        signed_again(answer.clone(), &ask)
            .opened(&ask, &one_use)
            .is_some()
    );
    let from = URL_SAFE_NO_PAD.decode(&answer.from).unwrap();
    let cuts = [
        &from[..0],
        &from[..31],
        &from[..32],
        &from[KEM_SENT..],
        &from[..KEM_SENT],
        &from[..from.len() - 1],
        &from[1..],
    ];
    let mut froms: Vec<String> = cuts.iter().map(|cut| coded(cut)).collect();
    froms.push(coded(&[from.as_slice(), &[0]].concat()));
    for (at, by) in [(0, 1), (KEM_SENT - 1, 1), (KEM_SENT, 1), (1119, 0x80)] {
        froms.push(flipped(&answer.from, at, by));
    }

    for changed in froms {
        let changed = Handed {
            from: changed,
            ..answer.clone()
        };
        assert!(changed.opened(&ask, &one_use).is_none());
        assert!(!matches!(
            changed.vouched_for(&ask, &[]),
            Verdict::Holds { .. }
        ));
        assert!(signed_again(changed, &ask).opened(&ask, &one_use).is_none());
    }
    let sealed = Handed {
        sealed: flipped(&answer.sealed, 0, 1),
        ..answer.clone()
    };
    assert!(sealed.opened(&ask, &one_use).is_none());
    assert!(signed_again(sealed, &ask).opened(&ask, &one_use).is_none());
}

#[test]
fn the_hybrid_cipher_is_hkdf_over_both_secrets_and_every_public_part() {
    let (kem, point, ask) = ([1; 32], [2; 32], [3; 32]);
    let key = [4; KEM_KEY];
    let from = [5; KEM_SENT + 32];
    let mut derived = [0u8; 32];
    let info: [&[u8]; 4] = [b"tisty.handed.x25519-mlkem768.v1\0", &ask, &key, &from];
    hkdf::Hkdf::<Sha256>::new(Some(b"tisty.handed.hybrid.v1"), &[kem, point].concat())
        .expand(&info.concat(), &mut derived)
        .unwrap();

    let sealed = sealed_with(&hybrid_cipher(&kem, &point, &ask, &key, &from));

    assert_eq!(
        sealed,
        sealed_with(&XChaCha20Poly1305::new((&derived).into()))
    );
    assert_eq!(
        coded(&sealed),
        "eAsiJs3d8gZ5V5VC0Vnhv6DVVwTvIXyCn1Z-56036GsBECaYsOXP8RaOMdl6ks9r"
    );
    let mut other_key = key;
    other_key[KEM_KEY - 1] ^= 1;
    let mut other_from = from;
    other_from[KEM_SENT + 31] ^= 1;
    for (what, changed) in [
        (
            "kem secret",
            hybrid_cipher(&[9; 32], &point, &ask, &key, &from),
        ),
        (
            "shared point",
            hybrid_cipher(&kem, &[9; 32], &ask, &key, &from),
        ),
        ("ask", hybrid_cipher(&kem, &point, &[9; 32], &key, &from)),
        ("key", hybrid_cipher(&kem, &point, &ask, &other_key, &from)),
        ("from", hybrid_cipher(&kem, &point, &ask, &key, &other_from)),
        (
            "secrets swapped",
            hybrid_cipher(&point, &kem, &ask, &key, &from),
        ),
    ] {
        assert_ne!(sealed_with(&changed), sealed, "{what}");
    }
}

#[test]
fn an_ask_carries_the_mark_exactly_when_it_carries_a_kem() {
    for _ in 0..64 {
        let one_use = OneUse::minted().unwrap();
        let ask = asked(&one_use);
        assert!(ask.marked() && ask.kem.is_some() && ask.holds());
        assert_eq!(one_use.public()[31] & MARK, 0);
        assert_eq!(unmarked(&ask), coded(&one_use.public()));
    }
    let ask = asked(&fixed(11, 12, 13));
    let kem = ask.kem.clone().unwrap().key;
    let plain = Ask {
        one_use: unmarked(&ask),
        ..ask.clone()
    };

    assert!(resigned(plain.clone(), None).holds());
    assert!(!resigned(plain, Some(kem)).holds());
    assert!(!resigned(ask, None).holds());
}

#[test]
fn an_ask_from_1_60_is_still_read_and_answered_as_before() {
    let old: Ask = serde_json::from_str(BY_1_60_ASK).unwrap();
    assert!(old.holds());
    assert!(old.kem.is_none() && !old.marked());
    assert_eq!(serde_json::to_string(&old).unwrap(), BY_1_60_ASK);

    let answer = handed(&old, &cloud_key(), "dev_a", &machine(1)).unwrap();

    let frozen: serde_json::Value = serde_json::from_str(BY_1_60_ANSWER).unwrap();
    assert_eq!(fields(&answer), fields(&frozen));
    assert_eq!(URL_SAFE_NO_PAD.decode(&answer.from).unwrap().len(), 32);
    let got = answer.opened(&old, &fixed(14, 15, 16)).unwrap();
    assert_eq!(got.named_for(CLOUD), cloud_key().named_for(CLOUD));
}

#[test]
fn an_answer_from_1_60_to_an_ask_of_today_opens() {
    let one_use = fixed(11, 12, 13);
    let ask = asked(&one_use);
    let answer: Handed = serde_json::from_str(BY_1_60_ANSWER).unwrap();

    assert!(answer.signed_for(&ask));
    let got = answer.opened(&ask, &one_use).unwrap();
    assert_eq!(got.named_for(CLOUD), cloud_key().named_for(CLOUD));
}

#[test]
fn a_hybrid_ask_reads_the_same_digits_on_both_sides_and_another_asker_s_kem_reads_others() {
    let one_use = fixed(11, 12, 13);
    let ask = asked(&one_use);
    let carried: Ask = serde_json::from_str(&serde_json::to_string(&ask).unwrap()).unwrap();
    let theirs = machine(3);
    let mut taken = Ask {
        key: coded(theirs.verifying_key().as_bytes()),
        ..ask.clone()
    };
    taken.sig = coded(&theirs.sign(&taken.said()).to_bytes());
    let key = kem_key(&fixed(11, 12, 14));
    taken.kem = Some(Kem {
        sig: coded(&theirs.sign(&taken.kem_said(&key)).to_bytes()),
        key,
    });
    let giver = machine(1).verifying_key();
    let reveal = one_use.revealed();

    let code = ask.code(&giver, &reveal).unwrap();

    assert_eq!(carried, ask);
    assert!(carried.holds() && taken.holds());
    assert_eq!(carried.code(&giver, &reveal), Some(code.clone()));
    assert_ne!(taken.code(&giver, &reveal).unwrap(), code);
}

#[test]
fn the_kem_key_of_a_seed_is_the_one_nist_publishes_for_it() {
    let mut one_use = fixed(11, 12, 0);
    one_use.seed[..32].copy_from_slice(&unhexed(ACVP_D));
    one_use.seed[32..].copy_from_slice(&unhexed(ACVP_Z));

    let key = one_use.kem().encapsulation_key().to_bytes();

    assert_eq!(
        Sha256::digest(key.as_slice()).as_slice(),
        unhexed(ACVP_EK_SHA256).as_slice()
    );
}

fn turned_key(turned: u32) -> CloudKey {
    CloudKey::of_turn(&Seed::from_bytes(&[9; 32]), turned)
}

// An answer as a build could forge it: X25519 alone, signed, with whatever it chose to seal.
fn answered_classically(ask: &Ask, said: &[u8]) -> Handed {
    let mine = fixed(31, 32, 33);
    let public = mine.public();
    let point = shared(&mine.secret, decoded::<32>(&ask.one_use).unwrap()).unwrap();
    let digest = ask.digest();
    let mut sealed = said.to_vec();
    cipher(&point, &digest, &public)
        .encrypt_in_place(&NONCE.into(), &digest, &mut sealed)
        .unwrap();
    signed_again(
        Handed {
            v: SAID,
            by: "dev_a".into(),
            key: coded(machine(1).verifying_key().as_bytes()),
            from: coded(&public),
            sealed: coded(&sealed),
            sig: String::new(),
            vouched: None,
        },
        ask,
    )
}

#[test]
fn a_turned_key_is_never_sealed_for_an_ask_without_ml_kem() {
    let ask = asked(&fixed(11, 12, 13));
    let classic = resigned(
        Ask {
            one_use: unmarked(&ask),
            ..ask.clone()
        },
        None,
    );
    assert!(classic.holds());
    assert!(handed(&classic, &turned_key(0), "dev_a", &machine(1)).is_some());

    assert!(handed(&classic, &turned_key(1), "dev_a", &machine(1)).is_none());
    assert!(handed(&ask, &turned_key(1), "dev_a", &machine(1)).is_some());
}

#[test]
fn an_answer_with_x25519_alone_never_opens_as_a_turned_key() {
    let one_use = fixed(11, 12, 13);
    let ask = asked(&one_use);
    let key = turned_key(1);
    let first = key.to_bytes().to_vec();
    let turned = [first.as_slice(), &1u32.to_be_bytes()].concat();
    assert_eq!(turned.len(), 36);

    assert!(
        answered_classically(&ask, &first)
            .opened(&ask, &one_use)
            .is_some()
    );
    assert!(
        answered_classically(&ask, &turned)
            .opened(&ask, &one_use)
            .is_none()
    );
}

#[test]
fn a_turned_key_handed_over_the_hybrid_keeps_its_bytes_and_its_turn() {
    let one_use = fixed(11, 12, 13);
    let ask = asked(&one_use);
    for turned in [1, 2] {
        let key = turned_key(turned);

        let got = handed(&ask, &key, "dev_a", &machine(1))
            .unwrap()
            .opened(&ask, &one_use)
            .unwrap();

        assert_eq!(got.turned(), turned);
        assert_eq!(*got.to_bytes(), *key.to_bytes());
    }
}

#[test]
fn a_build_from_before_turns_refuses_an_answer_that_carries_one() {
    let one_use = fixed(11, 12, 13);
    let ask = asked(&one_use);
    let answer = |turned| handed(&ask, &turned_key(turned), "dev_a", &machine(1)).unwrap();

    assert!(answer(0).opened_before_turns(&ask, &one_use).is_some());
    assert!(answer(1).opened_before_turns(&ask, &one_use).is_none());
    assert!(answer(1).opened(&ask, &one_use).is_some());
}
