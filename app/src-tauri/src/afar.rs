use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use crate::platform::{Current, Roots};

pub const REDIRECTS: usize = 5;
// How often a call under way looks whether it was stopped or its permission taken back.
pub const GLANCE: Duration = Duration::from_millis(100);

fn embedded(one: Ipv6Addr) -> Option<Ipv4Addr> {
    let [a, b, c, d, e, f, g, h] = one.segments();
    let tail = Ipv4Addr::from((u32::from(g) << 16) | u32::from(h));
    match [a, b, c, d, e, f] {
        [0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, 0, 0xffff] | [0x64, 0xff9b, 0, 0, 0, 0] => Some(tail),
        [0x2002, ..] => Some(Ipv4Addr::from((u32::from(b) << 16) | u32::from(c))),
        _ => None,
    }
}

fn public_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(one) => {
            let [first, second, third, _] = one.octets();
            !(one.is_loopback()
                || one.is_private()
                || one.is_link_local()
                || one.is_unspecified()
                || one.is_multicast()
                || one.is_documentation()
                || first == 0
                || first >= 240
                || (first == 100 && (64..128).contains(&second))
                || (first == 198 && (18..20).contains(&second))
                || (first == 192 && second == 0 && third == 0))
        }
        IpAddr::V6(one) => match embedded(one) {
            Some(inner) => public_address(IpAddr::V4(inner)),
            None => {
                let [first, second, ..] = one.segments();
                // Only what is given out to the world: not a tunnel nor another range kept for protocols, nor the examples'.
                (first & 0xe000) == 0x2000
                    && !(first == 0x2001 && (second < 0x200 || second == 0xdb8))
            }
        },
    }
}

// A stranger's file chooses the address, and a press here must not reach this machine or its network.
pub fn reaches_outside(address: &reqwest::Url) -> bool {
    let Some(port) = address.port_or_known_default() else {
        return false;
    };
    match address.host() {
        Some(url::Host::Ipv4(one)) => public_address(IpAddr::V4(one)),
        Some(url::Host::Ipv6(one)) => public_address(IpAddr::V6(one)),
        Some(url::Host::Domain(name)) => (name, port).to_socket_addrs().is_ok_and(|mut all| {
            let mut any = false;
            all.all(|one| {
                any = true;
                public_address(one.ip())
            }) && any
        }),
        None => false,
    }
}

#[cfg(tisty_flag = "plugin_api_next")]
#[path = "afar_home.rs"]
pub mod home;

type Lookup = dyn Fn(&str) -> std::io::Result<Vec<IpAddr>> + Send + Sync;

fn looked_up(name: &str) -> std::io::Result<Vec<IpAddr>> {
    Ok((name, 0).to_socket_addrs()?.map(|one| one.ip()).collect())
}

/// Checking a name and then letting the connection look it up again leaves a gap a name can
/// change its answer in. Here the one lookup is the one checked and the one connected to, on the
/// first request and on every redirect alike.
struct Pinned {
    lookup: Arc<Lookup>,
}

fn pinned(all: Vec<IpAddr>) -> Result<Vec<SocketAddr>, std::io::Error> {
    let refused = || std::io::Error::new(std::io::ErrorKind::PermissionDenied, "not outside");
    if all.is_empty() || !all.iter().all(|one| public_address(*one)) {
        return Err(refused());
    }
    Ok(all.into_iter().map(|one| SocketAddr::new(one, 0)).collect())
}

impl reqwest::dns::Resolve for Pinned {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let lookup = Arc::clone(&self.lookup);
        let name = name.as_str().to_string();
        Box::pin(async move {
            let all = tokio::task::spawn_blocking(move || lookup(&name)).await??;
            let addrs: reqwest::dns::Addrs = Box::new(pinned(all)?.into_iter());
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(addrs)
        })
    }
}

/// The system's verifier goes to fetch the certificate above the one a server shows from whatever address that one
/// names, before trusting any of it: a request to this machine or its network, past every check here. So who a server
/// is gets weighed in this process alone, against the roots this machine keeps.
fn roots() -> &'static [reqwest::Certificate] {
    static READ: OnceLock<Vec<reqwest::Certificate>> = OnceLock::new();
    READ.get_or_init(|| {
        let all = trusted().iter();
        all.filter_map(|one| reqwest::Certificate::from_der(one).ok())
            .collect()
    })
}

fn trusted() -> &'static [Root] {
    static ROOTS: OnceLock<Vec<Root>> = OnceLock::new();
    ROOTS.get_or_init(|| {
        let kept = rustls_native_certs::load_native_certs().certs;
        let no = Current.turned_down();
        let mut read = rustls::RootCertStore::empty();
        weighed(
            kept,
            webpki_root_certs::TLS_SERVER_ROOT_CERTS,
            &no,
            <Current as Roots>::FILLS,
        )
        .into_iter()
        // One that does not read would leave the client with none.
        .filter(|one| read.add(one.clone()).is_ok())
        .collect()
    })
}

type Root = rustls::pki_types::CertificateDer<'static>;

/// The roots Tisty brings stand in only where this machine's say too little: a system that keeps none to read, and
/// Windows (`fills`), which takes each in the first time something needs it. What it turned down is never brought back.
fn weighed(kept: Vec<Root>, brought: &[Root], turned_down: &[Vec<u8>], fills: bool) -> Vec<Root> {
    let more = match fills || kept.is_empty() {
        true => brought,
        false => &[],
    };
    let more = more.iter().filter(|one| !kept.contains(one)).cloned();
    let mut all: Vec<Root> = more.collect();
    all.extend(kept);
    all.retain(|one| !turned_down.iter().any(|no| no.as_slice() == one.as_ref()));
    all
}

/// An IP written in the address never reaches the resolver, so `reaches_outside` stays the guard
/// for those, before asking and on each redirect. No proxy: one would look the name up itself,
/// past the check, and a proxy on this network is refused by the resolver anyway.
pub fn client(patience: Duration) -> reqwest::Result<reqwest::blocking::Client> {
    client_looking_up(patience, Arc::new(looked_up))
}

/// As [`client`], but it asks nothing outside HTTPS, neither at first nor on a redirect.
pub fn client_over_https(patience: Duration) -> reqwest::Result<reqwest::blocking::Client> {
    reqwest::blocking::ClientBuilder::from(building(Arc::new(looked_up), follows))
        .timeout(patience)
        .https_only(true)
        .build()
}

/// As [`client`], but a redirect is followed only to where `lets` says yes as well, and is never told the address it
/// came from, which may carry a key. It sets no limit of its own: whoever asks drops the request to end it.
pub fn client_kept_to(
    lets: impl Fn(&reqwest::Url) -> bool + Send + Sync + 'static,
) -> reqwest::Result<reqwest::Client> {
    // A name is judged on connecting, by the one lookup that counts: one made here would hold up whoever waits.
    let kept = move |hops: usize, to: &reqwest::Url| {
        let named = matches!(to.host(), Some(url::Host::Domain(_)));
        hops < REDIRECTS && lets(to) && (named || reaches_outside(to))
    };
    building(Arc::new(looked_up), kept)
        .referer(false)
        // What was let out once goes out once.
        .retry(reqwest::retry::never())
        .build()
}

fn client_looking_up(
    patience: Duration,
    lookup: Arc<Lookup>,
) -> reqwest::Result<reqwest::blocking::Client> {
    reqwest::blocking::ClientBuilder::from(building(lookup, follows))
        .timeout(patience)
        .build()
}

fn building(
    lookup: Arc<Lookup>,
    follows: impl Fn(usize, &reqwest::Url) -> bool + Send + Sync + 'static,
) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .redirect(redirects(follows))
        .no_proxy()
        .tls_certs_only(roots().iter().cloned())
        .dns_resolver(Arc::new(Pinned { lookup }))
        .user_agent(concat!("tisty/", env!("CARGO_PKG_VERSION")))
}

pub fn follows(hops: usize, to: &reqwest::Url) -> bool {
    hops < REDIRECTS && reaches_outside(to)
}

fn redirects(
    follows: impl Fn(usize, &reqwest::Url) -> bool + Send + Sync + 'static,
) -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(move |attempt| {
        if follows(attempt.previous().len(), attempt.url()) {
            attempt.follow()
        } else {
            attempt.stop()
        }
    })
}

/// Why some work on the way did not end by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Stopped,
    Failed,
}

// Dropping the work is what ends it, wherever it was: greeting, sending, following a redirect or reading the answer.
pub fn until<T>(
    patience: Duration,
    stopped: &dyn Fn() -> bool,
    work: impl Future<Output = Result<T, Ended>>,
) -> Result<T, Ended> {
    let started = Instant::now();
    // Of its own, so nothing a far server does holds a thread the window or the cloud works on.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Ended::Failed)?;
    let said = runtime.block_on(async {
        let mut work = std::pin::pin!(work);
        loop {
            if stopped() {
                return Err(Ended::Stopped);
            }
            let left = patience.saturating_sub(started.elapsed());
            if left.is_zero() {
                return Err(Ended::Failed);
            }
            if let Ok(said) = tokio::time::timeout(left.min(GLANCE), &mut work).await {
                return said;
            }
        }
    });
    // A lookup under way cannot be ended, and is not waited for either.
    runtime.shutdown_background();
    said
}

#[cfg(test)]
#[path = "afar_test.rs"]
pub(crate) mod tests;
