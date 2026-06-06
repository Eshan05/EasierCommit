//! GitHub OAuth Device Flow: no client secret, no redirect server — ideal for
//! a desktop app. Show the user a code, they authorize in a browser, we poll.

use std::thread::sleep;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::error::AppError;

use super::{client_id, http, store, SCOPE};
use crate::github::{status, AuthStatus};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStart {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Deserialize)]
struct DeviceCodeResp {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: u64,
}

/// Step 1: request a device + user code from GitHub.
pub fn start() -> Result<DeviceStart, AppError> {
    let cid = client_id()?;
    let resp: DeviceCodeResp = http()?
        .post("https://github.com/login/device/code")
        .header("Accept", "application/json")
        .form(&[("client_id", cid.as_str()), ("scope", SCOPE)])
        .send()
        .map_err(|e| AppError::Http(e.to_string()))?
        .error_for_status()
        .map_err(|e| AppError::Http(e.to_string()))?
        .json()
        .map_err(|e| AppError::Http(e.to_string()))?;

    Ok(DeviceStart {
        device_code: resp.device_code,
        user_code: resp.user_code,
        verification_uri: resp.verification_uri,
        expires_in: resp.expires_in,
        interval: resp.interval,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PollArgs {
    pub device_code: String,
    pub interval: u64,
}

#[derive(Deserialize)]
struct TokenResp {
    access_token: Option<String>,
    error: Option<String>,
    interval: Option<u64>,
}

/// Step 2: poll until the user authorizes (or it expires). On success the token
/// is stored in the keychain and the resolved auth status is returned.
pub fn poll(args: PollArgs) -> Result<AuthStatus, AppError> {
    let cid = client_id()?;
    let client = http()?;
    let mut interval = args.interval.max(1);
    let deadline = Instant::now() + Duration::from_secs(15 * 60);

    loop {
        if Instant::now() > deadline {
            return Err(AppError::Auth(
                "the device code expired before authorization — please try again".into(),
            ));
        }
        sleep(Duration::from_secs(interval));

        let resp: TokenResp = client
            .post("https://github.com/login/oauth/access_token")
            .header("Accept", "application/json")
            .form(&[
                ("client_id", cid.as_str()),
                ("device_code", args.device_code.as_str()),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .send()
            .map_err(|e| AppError::Http(e.to_string()))?
            .json()
            .map_err(|e| AppError::Http(e.to_string()))?;

        if let Some(token) = resp.access_token {
            store::store_token(&token)?;
            return status();
        }

        match resp.error.as_deref() {
            Some("authorization_pending") => continue,
            Some("slow_down") => {
                interval = resp.interval.unwrap_or(interval + 5);
                continue;
            }
            Some("expired_token") => {
                return Err(AppError::Auth(
                    "the device code expired before authorization — please try again".into(),
                ))
            }
            Some("access_denied") => {
                return Err(AppError::Auth("authorization was denied".into()))
            }
            Some(other) => return Err(AppError::Auth(format!("GitHub error: {other}"))),
            None => {
                return Err(AppError::Auth(
                    "unexpected empty response from GitHub".into(),
                ))
            }
        }
    }
}
