use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chacha20poly1305::XChaCha20Poly1305;
use chacha20poly1305::aead::{AeadInOut, KeyInit};
use curve25519_dalek::montgomery::MontgomeryPoint;
pub use ed25519_dalek::SigningKey;
use ed25519_dalek::{Signature, Signer, Verifier, VerifyingKey};
use ml_kem::kem::{Decapsulate, KeyExport};
use ml_kem::{DecapsulationKey, MlKem768, SharedKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

use crate::cloud::CloudKey;
use crate::identity::{Certificate, Revocation, ShareKey, Signed, Verdict};

pub const SAID: u32 = 1;
const ASKED: &[u8] = b"tisty.ask.v1\0";
const HANDED: &[u8] = b"tisty.handed.v1\0";
const SALT: [u8; 15] = *b"tisty.handed.v1";
const KEM_ASKED: &[u8] = b"tisty.ask.kem.v1\0";
const HYBRID: &[u8] = b"tisty.handed.x25519-mlkem768.v1\0";
const HYBRID_SALT: [u8; 22] = *b"tisty.handed.hybrid.v1";
const KEM_KEY: usize = 1184;
const KEM_SENT: usize = 1088;
const KEY: usize = 32;
const TURN: usize = 4;
// X25519 ignores this bit, so an older build answers the same, and signed it tells a giver that a key was taken out.
const MARK: u8 = 0x80;
const CODE: &[u8] = b"tisty.ask.code.v1\0";
const COMMIT: &[u8] = b"tisty.ask.commit.v1\0";
// As slow as a locked parcel, so a provider cannot mint, while an ask stands, another key that reads the same digits.
const WORK: u8 = 16;

// The reveal stays here until a machine has taken the ask, so whoever put that machine up could not pick it knowing the code.
pub struct OneUse {
    secret: Zeroizing<[u8; 32]>,
    reveal: Zeroizing<[u8; 32]>,
    seed: Zeroizing<[u8; 64]>,
}

impl OneUse {
    #[cfg(feature = "mint")]
    pub fn minted() -> Option<Self> {
        let mut seed = Zeroizing::new([0u8; 64]);
        for half in seed.as_chunks_mut::<32>().0 {
            *half = *crate::minted()?;
        }
        Some(Self {
            secret: crate::minted()?,
            reveal: crate::minted()?,
            seed,
        })
    }

    pub fn public(&self) -> [u8; 32] {
        MontgomeryPoint::mul_base_clamped(*self.secret).to_bytes()
    }

    fn marked(&self) -> [u8; 32] {
        let mut public = self.public();
        public[31] |= MARK;
        public
    }

    fn kem(&self) -> DecapsulationKey<MlKem768> {
        DecapsulationKey::from_seed((*self.seed).into())
    }

    fn hybrid_with(&self, ask: &[u8; 32], from: &[u8]) -> Option<XChaCha20Poly1305> {
        let (sent, public) = from.split_first_chunk::<KEM_SENT>()?;
        let point = shared(&self.secret, <[u8; 32]>::try_from(public).ok()?)?;
        let kem = self.kem();
        let secret = kept(&mut kem.decapsulate(sent.into()));
        let key = kem.encapsulation_key().to_bytes().into();
        Some(hybrid_cipher(&secret, &point, ask, &key, from))
    }

    pub fn revealed(&self) -> String {
        coded(self.reveal.as_ref())
    }

    fn commit(&self) -> String {
        coded(&committed(self.reveal.as_ref()))
    }
}

// What the library shares is a plain array, so it is wiped here once kept.
fn kept(shared: &mut SharedKey) -> Zeroizing<[u8; 32]> {
    let mut kept = Zeroizing::new([0u8; 32]);
    kept.copy_from_slice(shared);
    shared.as_mut_slice().zeroize();
    kept
}

fn committed(reveal: &[u8]) -> [u8; 32] {
    let mut over = Sha256::new();
    over.update(COMMIT);
    over.update(reveal);
    over.finalize().into()
}

/// A one-use ML-KEM-768 key, signed by the machine that asks for this ask alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kem {
    pub key: String,
    pub sig: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub v: u32,
    pub device: String,
    pub name: String,
    pub key: String,
    pub one_use: String,
    pub commit: String,
    pub cloud: String,
    pub at: i64,
    pub sig: String,
    /// Proof the asker read a code shown on a computer already in; kept out of what is signed, so an older build reads the same ask.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invited: Option<String>,
    /// Beside what is signed too, and told of by the mark in `one_use`, which is signed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kem: Option<Kem>,
}

/// The machine that takes an ask from a machine no log names, put up before it answers so both can show one code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Giver {
    pub v: u32,
    pub by: String,
    pub name: String,
    pub key: String,
}

impl Giver {
    pub fn of(by: &str, name: &str, key: &VerifyingKey) -> Self {
        Self {
            v: SAID,
            by: by.to_string(),
            name: name.to_string(),
            key: coded(key.as_bytes()),
        }
    }

    pub fn key(&self) -> Option<VerifyingKey> {
        key_of(&self.key)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handed {
    pub v: u32,
    pub by: String,
    pub key: String,
    pub from: String,
    pub sealed: String,
    pub sig: String,
    /// The same answer signed with a share key the person's root certified, for an asker whose log never met this giver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vouched: Option<Signed>,
}

const VOUCHED: &str = "tisty.handed.vouched";

pub(crate) fn coded(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub(crate) fn decoded<const N: usize>(said: &str) -> Option<[u8; N]> {
    <[u8; N]>::try_from(URL_SAFE_NO_PAD.decode(said).ok()?.as_slice()).ok()
}

fn signature(said: &str) -> Option<Signature> {
    decoded::<64>(said).map(|bytes| Signature::from_bytes(&bytes))
}

fn key_of(said: &str) -> Option<VerifyingKey> {
    VerifyingKey::from_bytes(&decoded::<32>(said)?).ok()
}

/// Each part goes with its length, so no two asks ever read as the same bytes.
pub(crate) fn framed(label: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    let mut said = label.to_vec();
    for part in parts {
        said.extend_from_slice(&(part.len() as u64).to_be_bytes());
        said.extend_from_slice(part);
    }
    said
}

impl Ask {
    pub fn signed(
        device: &str,
        name: &str,
        signer: &SigningKey,
        one_use: &OneUse,
        cloud: &str,
        at: i64,
    ) -> Self {
        let mut ask = Self {
            v: SAID,
            device: device.to_string(),
            name: name.to_string(),
            key: coded(signer.verifying_key().as_bytes()),
            one_use: coded(&one_use.marked()),
            commit: one_use.commit(),
            cloud: cloud.to_string(),
            at,
            sig: String::new(),
            invited: None,
            kem: None,
        };
        ask.sig = coded(&signer.sign(&ask.said()).to_bytes());
        let key = coded(&one_use.kem().encapsulation_key().to_bytes());
        let sig = coded(&signer.sign(&ask.kem_said(&key)).to_bytes());
        ask.kem = Some(Kem { key, sig });
        ask
    }

    fn said(&self) -> Vec<u8> {
        framed(
            ASKED,
            &[
                &self.v.to_be_bytes(),
                self.device.as_bytes(),
                self.name.as_bytes(),
                self.key.as_bytes(),
                self.one_use.as_bytes(),
                self.commit.as_bytes(),
                self.cloud.as_bytes(),
                &self.at.to_be_bytes(),
            ],
        )
    }

    fn kem_said(&self, key: &str) -> Vec<u8> {
        framed(KEM_ASKED, &[&self.digest(), key.as_bytes()])
    }

    fn marked(&self) -> bool {
        decoded::<32>(&self.one_use).is_some_and(|key| key[31] & MARK != 0)
    }

    /// The mark and a signed ML-KEM key come together or not at all, so a provider cannot take the key out unseen.
    fn whole(&self) -> bool {
        let Some(kem) = &self.kem else {
            return !self.marked();
        };
        match (self.key(), signature(&kem.sig)) {
            (Some(key), Some(sig)) => {
                self.marked() && key.verify(&self.kem_said(&kem.key), &sig).is_ok()
            }
            _ => false,
        }
    }

    pub fn key(&self) -> Option<VerifyingKey> {
        key_of(&self.key)
    }

    /// Signed by the key it carries; whether that key is the machine's own is for the log to say.
    pub fn holds(&self) -> bool {
        match (self.key(), signature(&self.sig)) {
            (Some(key), Some(sig)) => {
                self.v == SAID && key.verify(&self.said(), &sig).is_ok() && self.whole()
            }
            _ => false,
        }
    }

    pub(crate) fn digest(&self) -> [u8; 32] {
        let mut over = Sha256::new();
        over.update(self.said());
        over.update(self.sig.as_bytes());
        over.finalize().into()
    }

    /// About 66 bits of the ask, the key of whoever took it and the reveal the ask committed to, so one comparison proves both ways.
    pub fn code(&self, giver: &VerifyingKey, reveal: &str) -> Option<String> {
        let reveal = decoded::<32>(reveal)?;
        if coded(&committed(&reveal)) != self.commit {
            return None;
        }
        let how = scrypt::Params::new(WORK, 8, 1).ok()?;
        let mut ground = Zeroizing::new([0u8; 16]);
        let salt = framed(CODE, &[self.cloud.as_bytes()]);
        let said = framed(CODE, &[&self.digest(), giver.as_bytes(), &reveal]);
        scrypt::scrypt(&said, &salt, &how, &mut ground[7..]).ok()?;
        let digits = format!(
            "{:020}",
            u128::from_be_bytes(*ground) % 100_000_000_000_000_000_000
        );
        Some(
            digits
                .as_bytes()
                .chunks(5)
                .filter_map(|five| std::str::from_utf8(five).ok())
                .collect::<Vec<_>>()
                .join(" "),
        )
    }
}

/// A shared point of all zeros means the other side gave a key of low order, and nothing secret came of it.
fn shared(secret: &[u8; 32], public: [u8; 32]) -> Option<Zeroizing<[u8; 32]>> {
    let point = Zeroizing::new(MontgomeryPoint(public).mul_clamped(*secret).to_bytes());
    (*point != [0u8; 32]).then_some(point)
}

fn cipher(shared: &[u8; 32], ask: &[u8; 32], from: &[u8; 32]) -> XChaCha20Poly1305 {
    let extracted = crate::seed::mac(&SALT, &[shared]);
    let key = crate::seed::mac(&extracted, &[HANDED, ask, from, &[1]]);
    XChaCha20Poly1305::new((&*key).into())
}

/// Both secrets, both keys, the ciphertext and the ask go in, so breaking only one of the two exchanges opens nothing.
fn hybrid_cipher(
    kem: &[u8; 32],
    shared: &[u8; 32],
    ask: &[u8; 32],
    key: &[u8; KEM_KEY],
    from: &[u8],
) -> XChaCha20Poly1305 {
    let extracted = crate::seed::mac(&HYBRID_SALT, &[kem, shared]);
    let key = crate::seed::mac(&extracted, &[HYBRID, ask, key, from, &[1]]);
    XChaCha20Poly1305::new((&*key).into())
}

/// A turned key goes with its turn behind it, which a build that knows none refuses for its length.
#[cfg(feature = "mint")]
fn key_said(key: &CloudKey) -> Zeroizing<Vec<u8>> {
    let mut said = Zeroizing::new(Vec::with_capacity(KEY + TURN + crate::cloud::TAG));
    said.extend_from_slice(key.to_bytes().as_ref());
    if key.turned() > 0 {
        said.extend_from_slice(&key.turned().to_be_bytes());
    }
    said
}

fn said_key(said: &[u8]) -> Option<CloudKey> {
    let (key, turned) = said.split_first_chunk::<KEY>()?;
    let turned = match turned {
        [] => 0,
        turned => {
            Some(u32::from_be_bytes(<[u8; TURN]>::try_from(turned).ok()?)).filter(|one| *one > 0)?
        }
    };
    Some(CloudKey::at_turn(key, turned))
}

/// Each answer is sealed under a key made for it alone, so the nonce never has to change.
const NONCE: [u8; 24] = [0; 24];

impl Handed {
    fn said(&self, ask: &[u8; 32]) -> Vec<u8> {
        framed(
            HANDED,
            &[
                &self.v.to_be_bytes(),
                ask,
                self.by.as_bytes(),
                self.key.as_bytes(),
                self.from.as_bytes(),
                self.sealed.as_bytes(),
            ],
        )
    }

    pub fn vouch(&mut self, ask: &Ask, share: &ShareKey, certificate: &Certificate) -> bool {
        let said = self.said(&ask.digest());
        self.vouched = share.sign(certificate, VOUCHED, &said);
        self.vouched.is_some()
    }

    pub fn vouched_for(&self, ask: &Ask, revoked: &[Revocation]) -> Verdict {
        match &self.vouched {
            Some(signed) => {
                crate::identity::check(signed, VOUCHED, &self.said(&ask.digest()), revoked)
            }
            None => Verdict::Refused,
        }
    }

    pub fn signed_for(&self, ask: &Ask) -> bool {
        match (self.giver(), signature(&self.sig)) {
            (Some(giver), Some(sig)) => {
                self.v == SAID && giver.verify(&self.said(&ask.digest()), &sig).is_ok()
            }
            _ => false,
        }
    }

    pub fn giver(&self) -> Option<VerifyingKey> {
        key_of(&self.key)
    }

    pub fn opened(&self, ask: &Ask, one_use: &OneUse) -> Option<CloudKey> {
        let digest = ask.digest();
        let (giver, sig) = (self.giver()?, signature(&self.sig)?);
        if self.v != SAID || giver.verify(&self.said(&digest), &sig).is_err() {
            return None;
        }
        let from = URL_SAFE_NO_PAD.decode(&self.from).ok()?;
        // A build from before ML-KEM answers with its X25519 key alone.
        let (hybrid, cipher) = match <[u8; 32]>::try_from(from.as_slice()) {
            Ok(from) => (
                false,
                cipher(&*shared(&one_use.secret, from)?, &digest, &from),
            ),
            Err(_) => (true, one_use.hybrid_with(&digest, &from)?),
        };
        let mut key = Zeroizing::new(URL_SAFE_NO_PAD.decode(&self.sealed).ok()?);
        cipher
            .decrypt_in_place(&NONCE.into(), &digest, &mut *key)
            .ok()?;
        said_key(&key).filter(|key| hybrid || key.turned() == 0)
    }
}

// The library's own way to encapsulate panics when the system gives no randomness.
#[cfg(feature = "mint")]
fn encapsulated(key: &[u8; KEM_KEY]) -> Option<([u8; KEM_SENT], Zeroizing<[u8; 32]>)> {
    let key = ml_kem::EncapsulationKey::<MlKem768>::new(key.into()).ok()?;
    let fresh = crate::minted()?;
    let (sent, mut shared) = key.encapsulate_deterministic((&*fresh).into());
    Some((sent.into(), kept(&mut shared)))
}

#[cfg(feature = "mint")]
pub fn handed(ask: &Ask, key: &CloudKey, by: &str, signer: &SigningKey) -> Option<Handed> {
    if !ask.holds() || (key.turned() > 0 && ask.kem.is_none()) {
        return None;
    }
    let asked = decoded::<32>(&ask.one_use)?;
    let mine = OneUse::minted()?;
    let public = mine.public();
    let point = shared(&mine.secret, asked)?;
    let digest = ask.digest();
    let (from, cipher) = match &ask.kem {
        Some(kem) => {
            let asked = decoded::<KEM_KEY>(&kem.key)?;
            let (sent, secret) = encapsulated(&asked)?;
            let from = [sent.as_slice(), &public].concat();
            let cipher = hybrid_cipher(&secret, &point, &digest, &asked, &from);
            (from, cipher)
        }
        None => (public.to_vec(), cipher(&point, &digest, &public)),
    };
    let mut sealed = key_said(key);
    cipher
        .encrypt_in_place(&NONCE.into(), &digest, &mut *sealed)
        .ok()?;
    let mut handed = Handed {
        v: SAID,
        by: by.to_string(),
        key: coded(signer.verifying_key().as_bytes()),
        from: coded(&from),
        sealed: coded(&sealed),
        sig: String::new(),
        vouched: None,
    };
    handed.sig = coded(&signer.sign(&handed.said(&digest)).to_bytes());
    Some(handed)
}

#[cfg(test)]
#[path = "handing_test.rs"]
mod tests;
