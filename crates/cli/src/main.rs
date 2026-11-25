//! `ec`: EasierCommit from the command line. It runs the same commit code as the desktop app.

mod cmd;
mod gather;
mod output;
mod peers;
mod render;
mod style;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "ec", version, about = "Granular, optionally backdated commits, and your contribution heatmap, from the command line")]
struct Cli {
    /// Print one JSON document on stdout instead of text, including for errors.
    #[arg(long, global = true)]
    json: bool,

    /// Repository to work in, for the commands that work in one. Same as giving -C after the command.
    #[arg(short = 'C', long = "repo", value_name = "PATH")]
    repo: Option<String>,

    #[command(subcommand)]
    command: Command,
}

/// Options every command can read.
pub struct Globals {
    pub repo: String,
    pub json: bool,
}

/// For the commands that work in a repository: status, commit, day, heatmap, unpushed and `repos add`.
#[derive(clap::Args, Default)]
pub struct RepoArg {
    /// Repository to work in. Any folder inside the work tree works. Defaults to the current folder.
    #[arg(short = 'C', long = "repo", value_name = "PATH")]
    pub repo: Option<String>,
}

/// For the commands that ask GitHub: commit (the daily limit), day, heatmap and unpushed (which repos are forks).
#[derive(clap::Args)]
pub struct Network {
    /// Use known pushed history instead of GitHub counts and use cached peer inventories.
    #[arg(long, env = "EASIERCOMMIT_OFFLINE", value_parser = clap::builder::FalseyValueParser::new())]
    pub offline: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Show the branch and every changed file, with line counts.
    Status {
        #[command(flatten)]
        at: RepoArg,
    },
    /// Commit whole files with a chosen author and committer date, within the daily limit.
    Commit(cmd::commit::Args),
    /// Everything on one day across your repos: GitHub's count, your commits, what a push adds.
    Day(cmd::day::Args),
    /// Draw your contribution calendar as it is and as it will be after a push.
    Heatmap(cmd::heatmap::Args),
    /// Every commit of yours not pushed yet, by repository and branch, and whether GitHub will count it.
    Unpushed(cmd::unpushed::Args),
    /// Choose which repositories the day and heatmap views include.
    Repos {
        #[command(subcommand)]
        action: cmd::repos::Action,
    },
    /// Exchange repository activity over SSH.
    Peer {
        #[command(subcommand)]
        action: PeerAction,
    },
    /// Show or change settings such as the daily limit.
    Config {
        #[command(subcommand)]
        action: cmd::config::Action,
    },
}

#[derive(Subcommand)]
enum PeerAction {
    /// Print a versioned, local-only inventory of the registered repositories.
    Snapshot,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let out = output::Output { json: cli.json };
    let at = match &cli.command {
        Command::Status { at } => Some(at),
        Command::Commit(args) => Some(&args.at),
        Command::Day(args) => Some(&args.at),
        Command::Heatmap(args) => Some(&args.at),
        Command::Unpushed(args) => Some(&args.at),
        Command::Repos { action: cmd::repos::Action::Add { at, .. } } => Some(at),
        Command::Repos { .. } | Command::Config { .. } | Command::Peer { .. } => None,
    };
    if at.is_none() && cli.repo.is_some() {
        // Accepting it would suggest it changed something.
        return out.fail(&easiercommit_core::error::AppError::Invalid(
            "-C has no effect on this command; it works with status, commit, day, heatmap, unpushed and repos add".into(),
        ));
    }
    let repo = at.and_then(|a| a.repo.clone()).or(cli.repo).unwrap_or_else(|| ".".into());
    let globals = Globals { repo, json: cli.json };
    let result = match cli.command {
        Command::Status { .. } => cmd::status::run(&globals.repo, &out),
        Command::Commit(args) => cmd::commit::run(&globals, args, &out),
        Command::Day(args) => cmd::day::run(&globals, args),
        Command::Heatmap(args) => cmd::heatmap::run(&globals, args),
        Command::Unpushed(args) => cmd::unpushed::run(&globals, args, &out),
        Command::Repos { action } => cmd::repos::run(&globals.repo, action, &out),
        Command::Config { action } => cmd::config::run(action, &out),
        Command::Peer { action: PeerAction::Snapshot } => peers::export().map(|json| println!("{json}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => out.fail(&error),
    }
}
