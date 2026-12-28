use rustls::NamedGroup;
use rustls::crypto::{CryptoProvider, aws_lc_rs};

/// X25519 and ML-KEM-768 together: opening what somebody records today takes breaking both.
const FIRST: NamedGroup = NamedGroup::X25519MLKEM768;

fn provider() -> CryptoProvider {
    let mut provider = aws_lc_rs::default_provider();
    provider.kx_groups.retain(|group| group.name() != FIRST);
    provider
        .kx_groups
        .insert(0, aws_lc_rs::kx_group::X25519MLKEM768);
    provider
}

/// Before anything connects: the first to set it wins, and the updater's own check sets `ring`, without ML-KEM.
pub(crate) fn secure_connections() {
    let _ = provider().install_default();
}

pub(crate) fn hybrid_first() -> bool {
    CryptoProvider::get_default()
        .and_then(|provider| provider.kx_groups.first())
        .is_some_and(|group| group.name() == FIRST)
}

#[cfg(test)]
#[path = "tls_test.rs"]
mod tests;
