use serde::ser::SerializeStruct;
use thiserror::Error;

// One error type for every command. Serializes to `{ kind, message }` so the
// FE can branch on `kind` while still showing a human message.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("could not run git (is it installed and on PATH?): {0}")]
    GitSpawn(String),
    #[error("{0}")]
    Git(String),
    #[error("not a git repository: {0}")]
    NotARepo(String),
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("network error talking to GitHub: {0}")]
    Http(String),
    #[error("{0}")]
    Auth(String),
    #[error("OS keychain error: {0}")]
    Keychain(String),
    #[error(
        "GitHub OAuth Client ID is not configured. Create a GitHub OAuth App \
         with Device Flow enabled, then set EASIERCOMMIT_GITHUB_CLIENT_ID (or \
         bake it into auth/mod.rs)."
    )]
    NoClientId,
    #[error("io error: {0}")]
    Io(String),
    /// A commit would push a day past the configured daily limit.
    #[error("{0}")]
    Limit(String),
}

impl AppError {
    fn kind(&self) -> &'static str {
        match self {
            AppError::GitSpawn(_) => "git_spawn",
            AppError::Git(_) => "git",
            AppError::NotARepo(_) => "not_a_repo",
            AppError::Invalid(_) => "invalid",
            AppError::Http(_) => "http",
            AppError::Auth(_) => "auth",
            AppError::Keychain(_) => "keychain",
            AppError::NoClientId => "no_client_id",
            AppError::Io(_) => "io",
            AppError::Limit(_) => "limit",
        }
    }
}

impl serde::Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut st = serializer.serialize_struct("AppError", 2)?;
        st.serialize_field("kind", self.kind())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}
