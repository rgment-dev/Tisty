use std::collections::HashMap;
use std::io::Read;
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::Duration;

use crate::{Hitch, Renew, Renewed, Secrets};

/// One request as a test server heard it: its first line, its whole head and its body.
#[derive(Debug, Default)]
pub struct Asked {
    pub line: String,
    pub head: String,
    pub body: Vec<u8>,
}

impl Asked {
    /// A header's value, its name matched whatever its case.
    pub fn header(&self, name: &str) -> Option<String> {
        let wanted = format!("{}:", name.to_ascii_lowercase());
        self.head
            .lines()
            .find(|one| one.to_ascii_lowercase().starts_with(&wanted))
            .and_then(|one| one.split_once(':'))
            .map(|(_, value)| value.trim().to_string())
    }
}

/// Reads a request through its body, as its `Content-Length` says; one cut short comes back as far as it got.
pub fn heard(stream: &mut TcpStream) -> Asked {
    let mut got = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let read = stream.read(&mut chunk).unwrap_or(0);
        got.extend_from_slice(&chunk[..read]);
        if let Some(end) = got.windows(4).position(|one| one == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&got[..end]).to_string();
            let wants = head
                .lines()
                .find_map(|one| {
                    one.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|n| n.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            if got.len() >= end + 4 + wants || read == 0 {
                let line = head.lines().next().unwrap_or_default().to_string();
                let body = got[end + 4..got.len().min(end + 4 + wants)].to_vec();
                return Asked { line, head, body };
            }
        }
        if read == 0 {
            return Asked {
                line: String::from_utf8_lossy(&got)
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_string(),
                head: String::from_utf8_lossy(&got).to_string(),
                body: Vec::new(),
            };
        }
    }
}

/// A keychain held in memory.
pub struct Kept(pub Mutex<HashMap<String, String>>);

impl Kept {
    pub fn holding(key: &str, value: &str) -> Self {
        Self(Mutex::new(HashMap::from([(
            key.to_string(),
            value.to_string(),
        )])))
    }

    fn held(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Secrets for Kept {
    fn read(&self, key: &str) -> Result<Option<String>, Hitch> {
        Ok(self.held().get(key).cloned())
    }
    fn write(&self, key: &str, value: &str) -> Result<(), Hitch> {
        self.held().insert(key.into(), value.into());
        Ok(())
    }
    fn forget(&self, key: &str) -> Result<(), Hitch> {
        self.held().remove(key);
        Ok(())
    }
}

/// Hands out `access-1`, `access-2`… lasting an hour, and never a new refresh token.
#[derive(Default)]
pub struct Fresh(pub Mutex<u32>);

impl Renew for Fresh {
    fn renew(&self, _: &str) -> Result<Renewed, Hitch> {
        let mut given = self.0.lock().unwrap_or_else(|e| e.into_inner());
        *given += 1;
        Ok(Renewed {
            access: format!("access-{given}"),
            lasts: Duration::from_secs(3600),
            refresh: None,
        })
    }
}

/// X25519 with ML-KEM-768, by its number in the TLS registry.
pub const HYBRID: u16 = 0x11ec;
pub const X25519: u16 = 0x001d;

/// The exchanges a client offered on greeting a server, in the order it wants them.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Greeting {
    pub groups: Vec<u16>,
    pub shares: Vec<u16>,
}

/// Lets `ask` greet a server of this computer that hangs up at once, and tells what it offered.
pub fn greeted(ask: impl FnOnce(&str)) -> Option<Greeting> {
    let door = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
    let at = door.local_addr().ok()?;
    let met = std::thread::spawn(move || (first_record(&door), door));
    ask(&format!("https://{at}/"));
    // Whoever asked may never have come, and the door would wait for it.
    drop(TcpStream::connect(at));
    let (record, _door) = met.join().ok()?;
    greeting(&record?)
}

fn first_record(door: &std::net::TcpListener) -> Option<Vec<u8>> {
    let (mut line, _) = door.accept().ok()?;
    line.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
    let mut head = [0; 5];
    line.read_exact(&mut head).ok()?;
    let mut record = vec![0; usize::from(u16::from_be_bytes([head[3], head[4]]))];
    line.read_exact(&mut record).ok()?;
    (head[0] == 0x16).then_some(record)
}

fn greeting(record: &[u8]) -> Option<Greeting> {
    let mut left = record;
    (taken(&mut left, 1)? == [1]).then_some(())?;
    taken(&mut left, 3 + 2 + 32)?;
    sized(&mut left, 1)?;
    sized(&mut left, 2)?;
    sized(&mut left, 1)?;
    let mut extensions = sized(&mut left, 2)?;
    let mut said = Greeting::default();
    while !extensions.is_empty() {
        let kind = number(taken(&mut extensions, 2)?);
        let mut body = sized(&mut extensions, 2)?;
        match kind {
            0x000a => {
                let named = sized(&mut body, 2)?;
                said.groups = named.chunks(2).map(number).collect();
            }
            0x0033 => {
                let mut shares = sized(&mut body, 2)?;
                while !shares.is_empty() {
                    said.shares.push(number(taken(&mut shares, 2)?));
                    sized(&mut shares, 2)?;
                }
            }
            _ => {}
        }
    }
    Some(said)
}

fn taken<'a>(left: &mut &'a [u8], many: usize) -> Option<&'a [u8]> {
    let (head, rest) = left.split_at_checked(many)?;
    *left = rest;
    Some(head)
}

fn sized<'a>(left: &mut &'a [u8], width: usize) -> Option<&'a [u8]> {
    let many = taken(left, width)?
        .iter()
        .fold(0, |all, one| all << 8 | usize::from(*one));
    taken(left, many)
}

fn number(two: &[u8]) -> u16 {
    two.iter().fold(0, |all, one| all << 8 | u16::from(*one))
}
