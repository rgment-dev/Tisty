// Copied as they stand in v1.60.0 and origin/main, where this file is the same.
use chacha20poly1305::XChaCha20Poly1305;
use chacha20poly1305::aead::{AeadInOut, KeyInit};
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

const MARK: &[u8; 4] = b"\xffTCM";
const VERSION: u8 = 1;
pub const HEAD: usize = 19;
pub const KEY_ID: usize = 16;
const MARK_SAID: &[u8] = b"this is the person's cloud";

#[derive(Clone)]
pub struct CloudKey(Zeroizing<[u8; 32]>);

impl CloudKey {
    pub fn from_bytes(key: &[u8; 32]) -> Self {
        Self(Zeroizing::new(*key))
    }

    pub fn from_text(said: &str) -> Option<Self> {
        use base64::Engine;
        let bytes = Zeroizing::new(
            base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(said)
                .ok()?,
        );
        let key = Zeroizing::new(<[u8; 32]>::try_from(bytes.as_slice()).ok()?);
        Some(Self::from_bytes(&key))
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new((&*self.0).into())
    }

    /// Tied to the cloud too, so the marks of two clouds never show they share a person.
    fn id(&self, cloud: &str) -> [u8; KEY_ID] {
        use sha2::{Digest, Sha256};
        let mut over = Sha256::new();
        over.update(cloud.nfc().collect::<String>().as_bytes());
        over.update(b"tisty.cloud.id.v1\0");
        over.update(self.0.as_ref());
        let digest: [u8; 32] = over.finalize().into();
        let mut id = [0u8; KEY_ID];
        id.copy_from_slice(&digest[..KEY_ID]);
        id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Holds,
    OtherPhrase,
    /// The mark itself is damaged, which says nothing about the phrase.
    Damaged,
    Newer,
}

/// The block's place and whether it is the last live in the nonce, so no block can be dropped, cut or moved.
pub fn nonced(head: &[u8; HEAD], at: u32, last: bool) -> [u8; 24] {
    let mut nonce = [0u8; 24];
    nonce[..HEAD].copy_from_slice(head);
    nonce[HEAD..HEAD + 4].copy_from_slice(&at.to_be_bytes());
    nonce[23] = u8::from(last);
    nonce
}

/// Windows, macOS and providers spell one name several ways; the seal must see only one.
fn bound(kind: &str, cloud: &str, name: &str) -> Vec<u8> {
    let cloud: String = cloud.nfc().collect();
    let name: String = name
        .nfc()
        .map(|one| if one == '\\' { '/' } else { one })
        .collect();
    let name = name
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect::<Vec<_>>()
        .join("/");
    let mut said = b"tisty.cloud.v1\0".to_vec();
    // Each part says its length, so no two pairs of names ever read as the same bytes.
    for part in [kind, cloud.as_str(), name.as_str()] {
        said.extend_from_slice(&(part.len() as u64).to_be_bytes());
        said.extend_from_slice(part.as_bytes());
    }
    said
}

/// The seal is tried before the key's id, so a damaged id never makes the right phrase look wrong.
pub fn mark_says(key: &CloudKey, cloud: &str, mark: &[u8]) -> Mark {
    let Some(rest) = mark.strip_prefix(MARK) else {
        return Mark::Damaged;
    };
    let Some((&version, rest)) = rest.split_first() else {
        return Mark::Damaged;
    };
    match version {
        VERSION => {}
        newer if newer > VERSION => return Mark::Newer,
        _ => return Mark::Damaged,
    }
    let Some((id, rest)) = rest.split_first_chunk::<KEY_ID>() else {
        return Mark::Damaged;
    };
    let Some((head, sealed)) = rest.split_first_chunk::<HEAD>() else {
        return Mark::Damaged;
    };
    let mut said = Zeroizing::new(sealed.to_vec());
    let held = key.cipher().decrypt_in_place(
        &nonced(head, 0, true).into(),
        &bound("mark", cloud, ""),
        &mut *said,
    );
    match held {
        Ok(()) if said.as_slice() == MARK_SAID => Mark::Holds,
        _ if *id != key.id(cloud) => Mark::OtherPhrase,
        _ => Mark::Damaged,
    }
}
