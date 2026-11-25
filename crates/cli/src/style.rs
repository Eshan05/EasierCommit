//! Colour for a person at a terminal. Renderers always paint; output goes through `anstream`, which strips the codes
//! when stdout or stderr is not a terminal (an agent, a pipe) or `NO_COLOR` is set, so those get the same plain text.
//! `CLICOLOR_FORCE=1` keeps colour through a pipe, e.g. into `less -R`.

use std::fmt::Display;

use anstyle::{AnsiColor, Style};

pub const BOLD: Style = Style::new().bold();
pub const DIM: Style = Style::new().dimmed();
/// Repository and branch names.
pub const NAME: Style = AnsiColor::Cyan.on_default().bold();
pub const BRANCH: Style = AnsiColor::Cyan.on_default();
/// Commit hashes, yellow as in `git log`.
pub const SHA: Style = AnsiColor::Yellow.on_default();
pub const GOOD: Style = AnsiColor::Green.on_default();
pub const WARN: Style = AnsiColor::Yellow.on_default();
pub const BAD: Style = AnsiColor::Red.on_default();

pub fn paint(style: Style, text: impl Display) -> String {
    format!("{style}{text}{style:#}")
}

/// Pads to `width` characters, then paints, so escape codes never upset column alignment.
pub fn pad(style: Style, text: &str, width: usize) -> String {
    let fill = width.saturating_sub(text.chars().count());
    format!("{}{}", paint(style, text), " ".repeat(fill))
}
