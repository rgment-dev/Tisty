// `Handed::opened` copied as it stood at 085a891c5, renamed so it sits beside the present one.
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chacha20poly1305::aead::AeadInOut;
use ed25519_dalek::Verifier;
use zeroize::Zeroizing;

use crate::cloud::CloudKey;
use crate::handing::{Ask, Handed, NONCE, OneUse, SAID, cipher, shared, signature};

impl Handed {
    pub(super) fn opened_before_turns(&self, ask: &Ask, one_use: &OneUse) -> Option<CloudKey> {
        let digest = ask.digest();
        let (giver, sig) = (self.giver()?, signature(&self.sig)?);
        if self.v != SAID || giver.verify(&self.said(&digest), &sig).is_err() {
            return None;
        }
        let from = URL_SAFE_NO_PAD.decode(&self.from).ok()?;
        // A build from before ML-KEM answers with its X25519 key alone.
        let cipher = match <[u8; 32]>::try_from(from.as_slice()) {
            Ok(from) => cipher(&*shared(&one_use.secret, from)?, &digest, &from),
            Err(_) => one_use.hybrid_with(&digest, &from)?,
        };
        let mut key = Zeroizing::new(URL_SAFE_NO_PAD.decode(&self.sealed).ok()?);
        cipher
            .decrypt_in_place(&NONCE.into(), &digest, &mut *key)
            .ok()?;
        let bytes = <[u8; 32]>::try_from(key.as_slice()).ok()?;
        Some(CloudKey::from_bytes(&bytes))
    }
}
