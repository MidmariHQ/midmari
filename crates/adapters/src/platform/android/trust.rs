//! The certificates that Android trusts.

use std::fs::{read, read_dir};
use std::sync::LazyLock;
use ureq::tls::{Certificate, RootCerts};

/// The first folder is the one that Android updates through its store. An older Android has only the second.
const FOLDERS: [&str; 2] = [
    "/apex/com.android.conscrypt/cacerts",
    "/system/etc/security/cacerts",
];

/// The check of the system itself needs a Java library beside the app. Its certificates are plain files, so the app reads
/// those, once in its life.
pub fn trusted() -> RootCerts {
    static TRUSTED: LazyLock<RootCerts> = LazyLock::new(|| {
        let all = FOLDERS.iter().map(|folder| certificates(folder));
        let all = all.into_iter().find(|c| !c.is_empty()).unwrap_or_default();
        if all.is_empty() {
            eprintln!("Android shows no certificate, so no page is safe to read");
        }
        RootCerts::new_with_certs(&all)
    });
    TRUSTED.clone()
}

fn certificates(folder: &str) -> Vec<Certificate<'static>> {
    let files = read_dir(folder).into_iter().flatten().flatten();
    files
        .filter_map(|file| Certificate::from_pem(&read(file.path()).ok()?).ok())
        .collect()
}
