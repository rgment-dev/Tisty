use std::path::Path;

use tisty_share_proto::cloud::nonced;

use super::{AT_MOST, Along};
use crate::{Error, Result};

/// What a locked parcel says it is, before anybody is asked for a number.
const LOCKED: &[u8; 8] = b"TISTYX1
";
/// scrypt is deliberately slow: a short number is worth little if a key is cheap to try.
const WORK: u8 = 16;
/// What we will grind for somebody else's file, either way: 2^14 is a fifth of a second, and
/// 2^18 already asks for a quarter of a gigabyte.
const WORK_AT_LEAST: u8 = 14;
const WORK_AT_MOST: u8 = 18;
const BLOCK: usize = 64 * 1024;
const TAG: usize = 16;

pub fn locked(at: &Path) -> bool {
    let mut head = [0u8; 8];
    std::fs::File::open(at)
        .and_then(|mut file| std::io::Read::read_exact(&mut file, &mut head))
        .is_ok_and(|()| head.starts_with(&LOCKED[..6]))
}

/// The key is worth more than the number it came from — a short number is only slow to guess,
/// while the key it grinds out is not — so it is wiped rather than left in freed memory.
fn keyed(number: &str, salt: &[u8], work: u8) -> Result<zeroize::Zeroizing<[u8; 32]>> {
    let mut key = zeroize::Zeroizing::new([0u8; 32]);
    let how = scrypt::Params::new(work, 8, 1).map_err(|_| Error::WrongNumber)?;
    // Composed first, so a number typed on a Mac and the same one typed on Windows are the same
    // number rather than two spellings that grind out different keys.
    let said = crate::text::composed(number);
    scrypt::scrypt(said.as_bytes(), salt, &how, key.as_mut()).map_err(|_| Error::WrongNumber)?;
    Ok(key)
}

pub(super) fn shut(from: &Path, into: &Path, number: &str, along: &Along) -> Result<()> {
    use chacha20poly1305::aead::{Aead, KeyInit};
    use std::io::{Read, Write};

    let whole = std::fs::metadata(from).map(|one| one.len()).unwrap_or(0);
    let mut done = 0u64;

    let mut salt = [0u8; 16];
    let mut head = [0u8; 19];
    getrandom::fill(&mut salt)
        .and_then(|()| getrandom::fill(&mut head))
        .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;

    let key = keyed(number, &salt, WORK)?;
    let sealer = chacha20poly1305::XChaCha20Poly1305::new_from_slice(key.as_ref())
        .map_err(|_| Error::WrongNumber)?;

    let mut plain = std::io::BufReader::new(std::fs::File::open(from)?);
    let mut out = std::io::BufWriter::new(std::fs::File::create(into)?);
    out.write_all(LOCKED)?;
    out.write_all(&[WORK])?;
    out.write_all(&salt)?;
    out.write_all(&head)?;

    let mut block = vec![0u8; BLOCK];
    let mut at = 0u32;
    let mut held: Option<Vec<u8>> = None;
    loop {
        let mut filled = 0;
        while filled < BLOCK {
            match plain.read(&mut block[filled..])? {
                0 => break,
                got => filled += got,
            }
        }
        let last = filled < BLOCK;
        if let Some(before) = held.take() {
            let sealed = sealer
                .encrypt(&nonced(&head, at, false).into(), before.as_slice())
                .map_err(|_| Error::WrongNumber)?;
            out.write_all(&sealed)?;
            at = at.checked_add(1).ok_or(Error::TooBig)?;
        }
        if last {
            let sealed = sealer
                .encrypt(&nonced(&head, at, true).into(), &block[..filled])
                .map_err(|_| Error::WrongNumber)?;
            out.write_all(&sealed)?;
            break;
        }
        held = Some(block[..filled].to_vec());
        done = done.saturating_add(filled as u64);
        along.sealing(done, whole);
    }
    out.flush()?;
    Ok(())
}

pub(super) fn opened(from: &Path, into: &Path, number: Option<&str>, along: &Along) -> Result<()> {
    use chacha20poly1305::aead::{Aead, KeyInit};
    use std::io::{Read, Write};

    let sealed = std::fs::metadata(from).map(|one| one.len()).unwrap_or(0);
    let mut read = 0u64;

    let Some(number) = number.filter(|one| !one.is_empty()) else {
        return Err(Error::ParcelLocked);
    };
    let mut held = std::io::BufReader::new(std::fs::File::open(from)?);
    let mut mark = [0u8; 8];
    let mut work = [0u8; 1];
    let mut salt = [0u8; 16];
    let mut head = [0u8; 19];
    let short = |_| Error::NotAParcel(from.display().to_string());
    held.read_exact(&mut mark).map_err(short)?;
    held.read_exact(&mut work).map_err(short)?;
    held.read_exact(&mut salt).map_err(short)?;
    held.read_exact(&mut head).map_err(short)?;
    if &mark != LOCKED {
        // Locked by a Tisty that seals them some other way: say so, rather than let it read as
        // a wrong number or a broken file.
        return match mark.starts_with(&LOCKED[..6]) {
            true => Err(Error::ParcelNewer(0)),
            false => Err(Error::NotAParcel(from.display().to_string())),
        };
    }

    // The file says how hard its key was to make, and a file is not to be trusted: a number a
    // stranger wrote there would have us grind a gigabyte of memory on their say-so.
    if work[0] < WORK_AT_LEAST || work[0] > WORK_AT_MOST {
        return Err(Error::NotAParcel(from.display().to_string()));
    }
    let key = keyed(number, &salt, work[0])?;
    let sealer = chacha20poly1305::XChaCha20Poly1305::new_from_slice(key.as_ref())
        .map_err(|_| Error::WrongNumber)?;

    let mut out = std::io::BufWriter::new(std::fs::File::create(into)?);
    let mut block = vec![0u8; BLOCK + TAG];
    let mut at = 0u32;
    let mut bytes = 0u64;
    loop {
        let mut filled = 0;
        while filled < block.len() {
            match held.read(&mut block[filled..])? {
                0 => break,
                got => filled += got,
            }
        }
        let last = filled < block.len();
        let plain = sealer
            .decrypt(&nonced(&head, at, last).into(), &block[..filled])
            // The first block answers for the key: forging its seal would take the key itself,
            // so anything that fails later is a parcel that came apart, not a number typed wrong.
            .map_err(|_| match at {
                0 => Error::WrongNumber,
                _ => Error::ParcelTorn,
            })?;
        bytes = bytes.saturating_add(plain.len() as u64);
        if bytes > AT_MOST {
            return Err(Error::TooBig);
        }
        out.write_all(&plain)?;
        if last {
            break;
        }
        at = at.checked_add(1).ok_or(Error::TooBig)?;
        read = read.saturating_add(filled as u64);
        along.sealing(read, sealed);
    }
    out.flush()?;
    Ok(())
}
