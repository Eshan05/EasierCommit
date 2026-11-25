//! Everything EasierCommit does to repositories and GitHub, with no UI attached.
//! The Tauri app and the `ec` CLI both call into this crate, so they share one commit path.

pub mod activity;
pub mod config;
pub mod error;
pub mod git;
pub mod heatmap;

#[cfg(feature = "github")]
pub mod auth;
#[cfg(feature = "github")]
pub mod github;
