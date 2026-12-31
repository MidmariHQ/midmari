//! The calls to other computers.

use crate::platform::trusted;
use std::sync::Arc;
use std::time::Duration;
use ureq::Agent;
use ureq::tls::TlsConfig;

const LONGEST: Duration = Duration::from_secs(10);

/// Trusts what the system trusts. It answers after 10 seconds at the latest, and gives each status back.
pub fn agent(redirects: u32) -> Agent {
    let tls = TlsConfig::builder()
        .root_certs(trusted())
        .unversioned_rustls_crypto_provider(
            Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
        );
    let config = Agent::config_builder()
        .tls_config(tls.build())
        .timeout_global(Some(LONGEST))
        .http_status_as_error(false)
        .max_redirects(redirects)
        .user_agent("Midmari");
    config.build().into()
}
