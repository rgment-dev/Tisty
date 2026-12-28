use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, ProtocolVersion};
use tisty_carrier::testing::{Greeting, HYBRID, X25519, greeted};

use super::*;

const PATIENCE: Duration = Duration::from_secs(5);

// Who the server is does not matter here, only which exchange the two agree on.
#[derive(Debug)]
struct Anyone;

impl ServerCertVerifier for Anyone {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

fn asking() -> Arc<ClientConfig> {
    let config = ClientConfig::builder_with_provider(Arc::new(provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Anyone))
        .with_no_client_auth();
    Arc::new(config)
}

fn agreed(
    line: &mut (impl Read + Write),
    host: &str,
) -> std::io::Result<(NamedGroup, ProtocolVersion)> {
    let name = ServerName::try_from(host.to_string()).unwrap();
    let mut session = ClientConnection::new(asking(), name).unwrap();
    while session.is_handshaking() {
        session.complete_io(line)?;
    }
    let group = session.negotiated_key_exchange_group().unwrap().name();
    Ok((group, session.protocol_version().unwrap()))
}

fn agreed_with(
    groups: Vec<&'static dyn rustls::crypto::SupportedKxGroup>,
    versions: &[&'static rustls::SupportedProtocolVersion],
) -> (NamedGroup, ProtocolVersion) {
    let mut server = aws_lc_rs::default_provider();
    server.kx_groups = groups;
    let (at, met) = crate::afar::tests::greeting_with(server, versions, vec![0]);
    let mut line = TcpStream::connect(at).unwrap();
    line.set_read_timeout(Some(PATIENCE)).unwrap();
    let said = agreed(&mut line, "localhost").unwrap();
    assert!(met.join().unwrap());
    said
}

#[track_caller]
fn offers_the_hybrid(who: &str, said: Option<Greeting>) {
    let said = said.unwrap_or_else(|| panic!("{who} greeted nobody"));
    assert_eq!(said.groups.first(), Some(&HYBRID), "{who}: {said:x?}");
    assert_eq!(said.shares.first(), Some(&HYBRID), "{who}: {said:x?}");
    assert!(said.groups.contains(&X25519), "{who}: {said:x?}");
}

fn windowless() -> tauri::App<tauri::test::MockRuntime> {
    let mut context = tauri::test::mock_context(tauri::test::noop_assets());
    let updater = serde_json::json!({ "endpoints": ["https://feed.example/"], "pubkey": "" });
    context
        .config_mut()
        .plugins
        .0
        .insert("updater".into(), updater);
    tauri::test::mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .unwrap()
}

fn checked_for_updates(feed: &str) {
    use tauri_plugin_updater::UpdaterExt;

    let updater = windowless()
        .updater_builder()
        .endpoints(vec![feed.parse().unwrap()])
        .unwrap()
        .timeout(PATIENCE)
        .no_proxy()
        .build()
        .unwrap();
    assert!(tauri::async_runtime::block_on(updater.check()).is_err());
}

fn downloaded(from: &str) {
    let app = windowless();
    let target = tauri_plugin_updater::target().unwrap();
    let raw = serde_json::json!({
        "version": "99.0.0",
        "platforms": { target: { "signature": "", "url": from } },
    });
    let mut update = crate::answers::updating::restored(app.handle(), "99.0.0", raw, None)
        .unwrap()
        .unwrap();
    update.no_proxy = true;
    let got = tauri::async_runtime::block_on(update.download(|_, _| {}, || {}));
    assert!(got.is_err());
}

#[test]
fn nothing_the_updater_does_takes_the_hybrid_from_what_tisty_connects() {
    secure_connections();
    type Ask = fn(&str);
    let asking: [(&str, Ask); 10] = [
        ("the updater's own check", checked_for_updates),
        ("the download of an update", downloaded),
        ("the feed of versions", |at| {
            assert!(crate::update::Asker::new().unwrap().fetch(at).is_none());
        }),
        ("a cloud", |at| {
            let cloud = tisty_carrier::net::client(PATIENCE).unwrap();
            assert!(cloud.get(at).send().is_err());
        }),
        ("the first look at a cloud", |at| {
            tisty_carrier::net::probe_at(at, PATIENCE, PATIENCE);
        }),
        ("the help", |at| {
            let help = crate::bringing::client(PATIENCE).unwrap();
            assert!(help.get(at).send().is_err());
        }),
        ("what Folio signs", |at| {
            assert!(crate::reaching::brought(at).is_none());
        }),
        ("the directory", |at| {
            let directory = crate::afar::client_over_https(PATIENCE).unwrap();
            assert!(directory.get(at).send().is_err());
        }),
        ("a preview", |at| {
            let afar = crate::afar::client(PATIENCE).unwrap();
            assert!(afar.get(at).send().is_err());
        }),
        ("a plugin", |at| {
            let plugin = crate::afar::client_kept_to(|_| true).unwrap();
            assert!(tauri::async_runtime::block_on(plugin.get(at).send()).is_err());
        }),
    ];
    for (who, ask) in asking {
        offers_the_hybrid(who, greeted(ask));
    }
    assert!(hybrid_first());
}

#[test]
fn a_server_that_knows_the_hybrid_gets_it() {
    let said = agreed_with(provider().kx_groups, rustls::DEFAULT_VERSIONS);
    assert_eq!(said, (FIRST, ProtocolVersion::TLSv1_3));
}

#[test]
fn a_server_that_knows_only_x25519_still_connects() {
    let said = agreed_with(vec![aws_lc_rs::kx_group::X25519], rustls::DEFAULT_VERSIONS);
    assert_eq!(said, (NamedGroup::X25519, ProtocolVersion::TLSv1_3));
}

#[test]
fn a_server_that_knows_only_the_nist_curves_still_connects() {
    for (only, name) in [
        (aws_lc_rs::kx_group::SECP256R1, NamedGroup::secp256r1),
        (aws_lc_rs::kx_group::SECP384R1, NamedGroup::secp384r1),
    ] {
        let said = agreed_with(vec![only], rustls::DEFAULT_VERSIONS);
        assert_eq!(said, (name, ProtocolVersion::TLSv1_3));
    }
}

#[test]
fn a_server_that_speaks_only_tls_1_2_still_connects() {
    let (group, version) = agreed_with(provider().kx_groups, &[&rustls::version::TLS12]);
    assert_ne!(group, FIRST);
    assert_eq!(version, ProtocolVersion::TLSv1_2);
}

const HOSTS: [&str; 15] = [
    "www.googleapis.com",
    "oauth2.googleapis.com",
    "graph.microsoft.com",
    "my.microsoftpersonalcontent.com",
    "onedrive.live.com",
    "login.microsoftonline.com",
    "displaycatalog.mp.microsoft.com",
    "raw.githubusercontent.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "www.tisty.app",
    "rgment.dev",
    "markdown.tisty.app",
    "tisty.cl",
];

#[test]
#[ignore = "reaches the real servers: by hand, with --run-ignored only --no-capture"]
fn every_server_tisty_talks_to_still_answers() {
    secure_connections();
    let client = tisty_carrier::net::client(Duration::from_secs(20)).unwrap();
    let mut silent = Vec::new();
    for host in HOSTS {
        let met = TcpStream::connect((host, 443)).and_then(|mut line| {
            line.set_read_timeout(Some(Duration::from_secs(10)))?;
            agreed(&mut line, host)
        });
        let said = client.get(format!("https://{host}/")).send();
        let status = said.map(|answer| answer.status().as_u16());
        println!("{host} | {met:?} | {status:?}");
        if met.is_err() || status.is_err() {
            silent.push(host);
        }
    }
    assert!(silent.is_empty(), "{silent:?}");
}
