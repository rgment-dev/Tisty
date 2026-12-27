#![no_main]

use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;
use tisty_sync::{
    SealedAs, Sealing, Turn, claim_in, claimed, claimed_by, closed, dropped, key_turn_in,
    needs_later, phase, sealed_in, sealing_in, stirred, stirred_in, switched, turn_in,
};

const DEVICE: &str = "01JB8Z5W3K9QH2V6X4T7N0RMCD";
const CLOUD: &str = "Tisty";

#[derive(Arbitrary, Debug)]
struct Input<'a> {
    text: &'a str,
    turn: u8,
    turned: u32,
    nonce: u64,
    sealed: bool,
    at: u64,
}

fuzz_target!(|input: Input| {
    let text = input.text;
    if claim_in(text).is_some() {
        assert!(matches!(
            sealing_in(text),
            Sealing::Copying(_) | Sealing::Closed
        ));
    }
    let _ = (sealed_in(text), stirred_in(text), needs_later(text));
    let _ = (turn_in(text), key_turn_in(text), SealedAs::read(text));

    let turn = [Turn::On, Turn::Off, Turn::Rekey][usize::from(input.turn % 3)];
    let nonce = format!("{:016x}", input.nonce);
    let claim = format!("{DEVICE}:{nonce}");
    let Some(taken) = claimed(text, &phase(turn, DEVICE, &nonce)) else {
        return;
    };
    assert_eq!(sealing_in(&taken), Sealing::Copying(turn));
    assert_eq!(claim_in(&taken).as_deref(), Some(claim.as_str()));
    assert!(claimed_by(&taken, &claim));
    assert_eq!(stirred_in(&taken), None);
    if let Some(stirring) = stirred(&taken, &claim, input.at) {
        assert_eq!(stirred_in(&stirring), Some(input.at));
    }

    let left = dropped(&taken, &claim).expect("dropped");
    assert_eq!(claim_in(&left), None);
    let shut = closed(&taken, &claim).expect("closed");
    assert_eq!(sealing_in(&shut), Sealing::Closed);
    assert_eq!(turn_in(&taken), Some(turn));
    let named = SealedAs::of(CLOUD, input.turned);
    assert_eq!(SealedAs::read(&named.word()), named);
    let sealed = input.sealed.then_some(named);
    let done = switched(&shut, &claim, sealed.as_ref()).expect("switched");
    assert_eq!(claim_in(&done), None);
    assert_eq!(sealed_in(&done), sealed);
    assert_eq!(
        key_turn_in(&done),
        sealed.as_ref().map_or(0, |one| one.turned)
    );
    assert_eq!(
        sealing_in(&done),
        sealed.map_or(Sealing::Plain, Sealing::Sealed)
    );
});
