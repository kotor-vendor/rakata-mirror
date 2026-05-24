//! Vanilla game corpus inspection and validation tool.

#![warn(clippy::as_conversions)]

mod common;
mod mdl;
mod modules;
mod twoda;
mod utc;
mod uti;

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

    #[command(subcommand)]
    command: Command,
}

/// Top-level subcommands grouped by format.
#[derive(Subcommand)]
enum Command {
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
}

fn main() {
    let cli = Cli::parse();
    let game_dir = cli.game_dir.as_path();
    match cli.command {
        Command::Mdl(cmd) => match cmd {
            mdl::MdlCommand::Extract { resref, output } => {
                mdl::extract::run(game_dir, &resref, &output);
            }
            mdl::MdlCommand::Inspect { resref, output } => {
                mdl::inspect::run(game_dir, &resref, output.as_deref());
            }
            mdl::MdlCommand::Corpus { quick } => mdl::corpus::run(game_dir, quick),
            mdl::MdlCommand::AsciiCorpus => mdl::ascii_corpus::run(game_dir),
            mdl::MdlCommand::RewriteAll { output } => {
                mdl::rewrite_all::run(game_dir, &output);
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
            utc::UtcCommand::ClassStats => utc::class_stats::run(game_dir),
            utc::UtcCommand::FeatStats => utc::feat_stats::run(game_dir),
            utc::UtcCommand::SpecialAbilityStats => utc::special_ability_stats::run(game_dir),
            utc::UtcCommand::Detail { list } => utc::detail::run(game_dir, list),
        },
        Command::Uti(cmd) => match cmd {
            uti::UtiCommand::PropertyStats => uti::property_stats::run(game_dir),
        },
    }
}
