//! The other side of `afar`: this computer and the person's own network, reached only where they said so.

use std::io::{Error, ErrorKind};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use reqwest::Url;
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore};
use sha2::{Digest, Sha256};

use super::{Lookup, REDIRECTS, looked_up, public_address, redirects};

const REACHED_WITHIN: Duration = Duration::from_secs(3);
/// For all of a look, its lookup and every greeting together.
const LOOKED_WITHIN: Duration = Duration::from_secs(8);
const GLANCE: Duration = Duration::from_millis(100);
const MOST_GREETED: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    World,
    Home,
}

fn at_home(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(one) => {
            let [first, second, ..] = one.octets();
            one.is_loopback() || one.is_private() || (first == 100 && (64..128).contains(&second))
        }
        IpAddr::V6(one) => match one.to_ipv4_mapped() {
            Some(inner) => at_home(IpAddr::V4(inner)),
            None => one.is_loopback() || one.is_unique_local(),
        },
    }
}

/// On one side or on neither. One address at home is enough to be there, whatever others the name has.
fn side_of(all: &[IpAddr]) -> Option<Side> {
    if all.iter().any(|one| at_home(*one)) {
        return Some(Side::Home);
    }
    (!all.is_empty() && all.iter().all(|one| public_address(*one))).then_some(Side::World)
}

fn addresses(at: &Url, lookup: &Lookup) -> std::io::Result<Vec<IpAddr>> {
    match at.host() {
        Some(url::Host::Ipv4(one)) => Ok(vec![IpAddr::V4(one)]),
        Some(url::Host::Ipv6(one)) => Ok(vec![IpAddr::V6(one)]),
        Some(url::Host::Domain(name)) => lookup(name),
        None => Err(ErrorKind::InvalidInput.into()),
    }
}

/// Which side an address says it is on by itself, with nobody asked: none when only a lookup would tell.
pub fn says(at: &Url) -> Option<Side> {
    match at.host()? {
        url::Host::Ipv4(one) => side_of(&[IpAddr::V4(one)]),
        url::Host::Ipv6(one) => side_of(&[IpAddr::V6(one)]),
        url::Host::Domain("localhost") => Some(Side::Home),
        url::Host::Domain(_) => None,
    }
}

/// SHA-256 of the certificate a server shows, in hexadecimal.
pub fn mark_of(shown: &[u8]) -> String {
    use std::fmt::Write;
    let mut said = String::with_capacity(64);
    for byte in Sha256::digest(shown) {
        let _ = write!(said, "{byte:02x}");
    }
    said
}

/// Trusts what this computer trusts or, once the person took one by its mark, that very certificate and no other. It keeps the mark of any it turns down.
#[derive(Debug)]
struct Weighing {
    known: Arc<WebPkiServerVerifier>,
    taken: Option<String>,
    refused: Arc<Mutex<Option<String>>>,
}

impl ServerCertVerifier for Weighing {
    fn verify_server_cert(
        &self,
        shown: &CertificateDer<'_>,
        above: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        stapled: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let mark = mark_of(shown);
        let known = match &self.taken {
            Some(taken) if *taken == mark => Ok(ServerCertVerified::assertion()),
            Some(_) => Err(rustls::CertificateError::ApplicationVerificationFailure.into()),
            None => self
                .known
                .verify_server_cert(shown, above, name, stapled, now),
        };
        if known.is_err() {
            *self.refused.lock().unwrap_or_else(PoisonError::into_inner) = Some(mark);
        }
        known
    }

    fn verify_tls12_signature(
        &self,
        said: &[u8],
        shown: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.known.verify_tls12_signature(said, shown, signed)
    }

    fn verify_tls13_signature(
        &self,
        said: &[u8],
        shown: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.known.verify_tls13_signature(said, shown, signed)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.known.supported_verify_schemes()
    }
}

type Turned = Arc<Mutex<Option<String>>>;

fn weighing(taken: Option<&str>) -> Option<(ClientConfig, Turned)> {
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(super::trusted().iter().cloned());
    let provider = Arc::clone(CryptoProvider::get_default()?);
    let known = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), Arc::clone(&provider))
        .build()
        .ok()?;
    let refused = Turned::default();
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .ok()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Weighing {
            known,
            taken: taken.map(str::to_owned),
            refused: Arc::clone(&refused),
        }))
        .with_no_client_auth();
    Some((config, refused))
}

/// What was found at an address before the person says yes to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub side: Side,
    /// Where at home it leads; nothing for one out on the internet.
    pub addresses: Vec<IpAddr>,
}

/// How a server at home answered a greeting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Greeted {
    Known,
    /// The mark of its certificate, which nobody this computer knows vouches for.
    Own(String),
    Silent,
}

/// A look at one address, which ends on its own and as soon as whoever asked is gone.
pub struct Look<'a> {
    until: Instant,
    stopped: &'a dyn Fn() -> bool,
}

impl<'a> Look<'a> {
    pub fn new(stopped: &'a dyn Fn() -> bool) -> Self {
        Self {
            until: Instant::now() + LOOKED_WITHIN,
            stopped,
        }
    }

    fn over(&self) -> bool {
        (self.stopped)() || Instant::now() >= self.until
    }

    /// How long the next step may take, or none once it is over.
    fn patience(&self) -> Option<Duration> {
        let left = self.until.saturating_duration_since(Instant::now());
        (!self.over() && !left.is_zero()).then(|| left.min(REACHED_WITHIN))
    }

    pub fn leads(&self, at: &Url) -> Option<Found> {
        self.leads_by(at, Arc::new(looked_up))
    }

    fn leads_by(&self, at: &Url, lookup: Arc<Lookup>) -> Option<Found> {
        let (told, heard) = mpsc::channel();
        let asked = at.clone();
        // A lookup under way cannot be ended, and is not waited for either.
        std::thread::spawn(move || told.send(addresses(&asked, &*lookup)));
        let all = loop {
            match heard.recv_timeout(GLANCE) {
                Ok(said) => break said.ok()?,
                Err(mpsc::RecvTimeoutError::Timeout) if !self.over() => {}
                Err(_) => return None,
            }
        };
        let side = side_of(&all)?;
        let mut home: Vec<IpAddr> = all.into_iter().filter(|one| at_home(*one)).collect();
        home.sort();
        home.dedup();
        home.truncate(MOST_GREETED);
        Some(Found {
            side,
            addresses: home,
        })
    }

    /// Asks a server at home who it is, and nothing else. Only for a plugin that may be given sites at home.
    pub fn greets(&self, at: &Url, found: &Found, taken: Option<&str>) -> Greeted {
        let Some(port) = at.port_or_known_default() else {
            return Greeted::Silent;
        };
        let mut all = found.addresses.iter();
        all.find_map(|ip| self.greeted(at, SocketAddr::new(*ip, port), taken))
            .unwrap_or(Greeted::Silent)
    }

    fn greeted(&self, at: &Url, to: SocketAddr, taken: Option<&str>) -> Option<Greeted> {
        let mut line = TcpStream::connect_timeout(&to, self.patience()?).ok()?;
        let name = match at.host()? {
            url::Host::Domain(name) => ServerName::try_from(name.to_owned()).ok()?,
            url::Host::Ipv4(one) => ServerName::from(IpAddr::V4(one)),
            url::Host::Ipv6(one) => ServerName::from(IpAddr::V6(one)),
        };
        let (config, refused) = weighing(taken)?;
        let mut speaking = ClientConnection::new(Arc::new(config), name).ok()?;
        while speaking.is_handshaking() {
            let patience = Some(self.patience()?);
            line.set_read_timeout(patience).ok()?;
            line.set_write_timeout(patience).ok()?;
            while speaking.wants_write() {
                speaking.write_tls(&mut line).ok()?;
            }
            if speaking.wants_read() {
                let read = speaking.read_tls(&mut line).ok()?;
                if speaking.process_new_packets().is_err() {
                    let turned = refused.lock().unwrap_or_else(PoisonError::into_inner);
                    return turned.clone().map(Greeted::Own);
                }
                if read == 0 {
                    return None;
                }
            }
        }
        Some(Greeted::Known)
    }
}

struct Inside {
    lookup: Arc<Lookup>,
    only: Option<Vec<IpAddr>>,
}

pub fn is_here(ip: IpAddr) -> bool {
    ip.to_canonical().is_loopback()
}

/// Whether a site given at home may be at that address. `only` are the ones it may be at, when the person was shown them.
/// With none, whatever answers for the name on their network may move it from one device to another, never to this computer.
pub fn may_be_at(name: Option<&str>, ip: IpAddr, only: Option<&[IpAddr]>) -> bool {
    match (only, name) {
        (Some(only), _) => only.contains(&ip),
        (None, None | Some("localhost")) => true,
        (None, Some(_)) => !is_here(ip),
    }
}

// A server at home may have an address of the internet too: it is reached by those at home alone.
fn inside(
    name: &str,
    all: Vec<IpAddr>,
    only: Option<&[IpAddr]>,
) -> std::io::Result<Vec<SocketAddr>> {
    let inside: Vec<SocketAddr> = all
        .into_iter()
        .filter(|one| at_home(*one) && may_be_at(Some(name), *one, only))
        .map(|one| SocketAddr::new(one, 0))
        .collect();
    match inside.is_empty() {
        true => Err(Error::new(ErrorKind::PermissionDenied, "not at home")),
        false => Ok(inside),
    }
}

impl reqwest::dns::Resolve for Inside {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let (lookup, only) = (Arc::clone(&self.lookup), self.only.clone());
        let name = name.as_str().to_string();
        Box::pin(async move {
            let asked = name.clone();
            let all = tokio::task::spawn_blocking(move || lookup(&asked)).await??;
            let kept: reqwest::dns::Addrs =
                Box::new(inside(&name, all, only.as_deref())?.into_iter());
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(kept)
        })
    }
}

/// Whether a certificate was turned down while that client asked.
pub struct Turning(Turned);

impl Turning {
    pub fn turned_down(&self) -> bool {
        let turned = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        turned.is_some()
    }
}

/// As `client_kept_to`, but it reaches only this computer and the person's own network, by the one lookup it connects with.
pub fn client_kept_to(
    lets: impl Fn(&Url) -> bool + Send + Sync + 'static,
    taken: Option<&str>,
    only: Option<Vec<IpAddr>>,
) -> Option<(reqwest::Client, Turning)> {
    client_looking_up(lets, taken, only, Arc::new(looked_up))
}

fn client_looking_up(
    lets: impl Fn(&Url) -> bool + Send + Sync + 'static,
    taken: Option<&str>,
    only: Option<Vec<IpAddr>>,
    lookup: Arc<Lookup>,
) -> Option<(reqwest::Client, Turning)> {
    let (config, refused) = weighing(taken)?;
    let kept =
        move |hops: usize, to: &Url| hops < REDIRECTS && lets(to) && says(to) != Some(Side::World);
    let client = reqwest::Client::builder()
        .redirect(redirects(kept))
        .no_proxy()
        .tls_backend_preconfigured(config)
        .dns_resolver(Arc::new(Inside { lookup, only }))
        .retry(reqwest::retry::never())
        .referer(false)
        .user_agent(concat!("tisty/", env!("CARGO_PKG_VERSION")))
        .build()
        .ok()?;
    Some((client, Turning(refused)))
}

#[cfg(test)]
#[path = "afar_home_test.rs"]
mod tests;
