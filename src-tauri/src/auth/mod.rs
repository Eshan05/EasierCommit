//! GitHub OAuth Device Flow + keychain token storage. This is the FALLBACK
//! auth path (for machines without `gh`); identity/API access lives in the
//! `github` module, which prefers `gh` when available.

pub mod flow;
pub mod store;

use crate::error::AppError;

const APP_USER_AGENT: &str = "easiercommit";
/// read:user → contribution data; user:email → verified emails.
pub(crate) const SCOPE: &str = "read:user user:email";

/// Resolve the OAuth App client id. Runtime env var wins (handy in dev); fall
/// back to a baked-in constant for distribution.
pub(crate) fn client_id() -> Result<String, AppError> {
    if let Ok(v) = std::env::var("EASIERCOMMIT_GITHUB_CLIENT_ID") {
        if !v.trim().is_empty() {
            return Ok(v.trim().to_string());
        }
    }
    const BAKED_CLIENT_ID: &str = ""; // set this before distributing
    if !BAKED_CLIENT_ID.is_empty() {
        return Ok(BAKED_CLIENT_ID.to_string());
    }
    Err(AppError::NoClientId)
}

pub(crate) fn http() -> Result<reqwest::blocking::Client, AppError> {
    reqwest::blocking::Client::builder()
        .user_agent(APP_USER_AGENT)
        .build()
        .map_err(|e| AppError::Http(e.to_string()))
}

/// Delete the token from the OS keychain. Does NOT revoke the grant on GitHub —
/// a desktop app can't safely embed the client secret the revocation endpoint
/// needs. Revoke manually at github.com → Settings → Applications if desired.
pub fn sign_out() -> Result<(), AppError> {
    store::delete_token()
}
