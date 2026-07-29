//! Vanilla game corpus inspection and validation tool.

#![warn(clippy::as_conversions)]

mod common;
mod mdl;
mod modules;
mod save;
mod twoda;
mod utc;
mod uti;
mod validate;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Vanilla game corpus inspection and validation tool.
#[derive(Parser)]
#[command(name = "vanilla-inspector")]
struct Cli {
    /// Path to game installation directory. Reads from
    /// `RAKATA_K1_GAME_DIR` if not given on the CLI.
    #[arg(long, env = "RAKATA_K1_GAME_DIR")]
    game_dir: PathBuf,

    /// Override the worker thread count for corpus-walking
    /// subcommands. Defaults to `available_parallelism()` (typically
    /// the core count). Use `--threads 1` for deterministic
    /// single-threaded output, or a higher count when the
    /// auto-detected value underreports actual parallelism.
    /// Non-corpus subcommands ignore this flag.
    #[arg(long, global = true)]
    threads: Option<usize>,

    #[command(subcommand)]
    command: Command,
}

/// Top-level subcommands.
///
/// Corpus-walking work lives under `validate` and `survey`. Everything else
/// is single-resource or catalogue inspection, grouped by format.
#[derive(Subcommand)]
enum Command {
    /// Corpus round-trip validation.
    #[command(subcommand)]
    Validate(validate::ValidateCommand),
    /// MDL/MDX model format commands.
    #[command(subcommand)]
    Mdl(mdl::MdlCommand),
    /// Module catalogue commands.
    #[command(subcommand)]
    Modules(modules::ModulesCommand),
    /// 2DA table inspection commands.
    #[command(subcommand)]
    Twoda(twoda::TwodaCommand),
    /// UTC (creature blueprint) inspection commands.
    #[command(subcommand)]
    Utc(utc::UtcCommand),
    /// UTI (item blueprint) inspection commands.
    #[command(subcommand)]
    Uti(uti::UtiCommand),
    /// Save game inspection commands.
    #[command(subcommand)]
    Save(save::SaveCommand),
}

fn main() {
    let cli = Cli::parse();
    let game_dir = cli.game_dir.as_path();
    let threads = cli.threads;
    match cli.command {
        Command::Validate(cmd) => match cmd {
            validate::ValidateCommand::Mdl { quick, ascii } => {
                if ascii {
                    mdl::ascii_corpus::run(game_dir, threads);
                } else {
                    mdl::corpus::run(game_dir, quick, threads);
                }
            }
        },
        Command::Mdl(cmd) => match cmd {
            mdl::MdlCommand::Extract { resref, output } => {
                mdl::extract::run(game_dir, &resref, &output);
            }
            mdl::MdlCommand::Inspect { resref, output } => {
                mdl::inspect::run(game_dir, &resref, output.as_deref());
            }
        },
        Command::Modules(cmd) => match cmd {
            modules::ModulesCommand::List => modules::list::run(game_dir),
            modules::ModulesCommand::Show { name } => modules::show::run(game_dir, &name),
        },
        Command::Twoda(cmd) => match cmd {
            twoda::TwodaCommand::Dump { table_name } => twoda::dump::run(game_dir, &table_name),
            twoda::TwodaCommand::Cell {
                table_name,
                row,
                column,
            } => twoda::cell::run(game_dir, &table_name, row, &column),
        },
        Command::Utc(cmd) => match cmd {
            utc::UtcCommand::ClassStats => utc::class_stats::run(game_dir, threads),
            utc::UtcCommand::FeatStats => utc::feat_stats::run(game_dir, threads),
            utc::UtcCommand::SpecialAbilityStats => {
                utc::special_ability_stats::run(game_dir, threads);
            }
            utc::UtcCommand::Detail { list } => utc::detail::run(game_dir, list, threads),
        },
        Command::Uti(cmd) => match cmd {
            uti::UtiCommand::PropertyStats => uti::property_stats::run(game_dir, threads),
        },
        Command::Save(cmd) => match cmd {
            save::SaveCommand::Inspect {
                save: save_path,
                module,
            } => save::inspect::run(game_dir, &save_path, module.as_deref()),
        },
    }
}
