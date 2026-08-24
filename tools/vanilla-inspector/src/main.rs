//! Vanilla game corpus inspection and validation tool.

#![warn(clippy::as_conversions)]

mod common;
mod gff;
mod mdl;
mod modules;
mod save;
mod survey;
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
    /// Corpus field-frequency surveys.
    #[command(subcommand)]
    Survey(survey::SurveyCommand),
    /// MDL/MDX model format commands.
    #[command(subcommand)]
    Mdl(mdl::MdlCommand),
    /// Module catalogue commands.
    #[command(subcommand)]
    Modules(modules::ModulesCommand),
    /// 2DA table inspection commands.
    #[command(subcommand)]
    Twoda(twoda::TwodaCommand),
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
            validate::ValidateCommand::Gff { saves } => {
                gff::corpus::run(game_dir, saves.as_deref(), threads);
            }
            validate::ValidateCommand::Bytes { saves } => {
                gff::fidelity::run(game_dir, saves.as_deref(), threads);
            }
            validate::ValidateCommand::StructIds { saves } => {
                gff::struct_ids::run(game_dir, saves.as_deref());
            }
            validate::ValidateCommand::Mdl { quick, ascii } => {
                if ascii {
                    mdl::ascii_corpus::run(game_dir, threads);
                } else {
                    mdl::corpus::run(game_dir, quick, threads);
                }
            }
        },
        Command::Survey(cmd) => match cmd {
            survey::SurveyCommand::Utc { field, detail } => {
                if detail {
                    utc::detail::run(game_dir, field, threads);
                } else {
                    match field {
                        utc::detail::ListKind::Classes => {
                            utc::class_stats::run(game_dir, threads);
                        }
                        utc::detail::ListKind::Feats => utc::feat_stats::run(game_dir, threads),
                        utc::detail::ListKind::SpecialAbilities => {
                            utc::special_ability_stats::run(game_dir, threads);
                        }
                    }
                }
            }
            survey::SurveyCommand::Labels { saves } => {
                gff::census::run(game_dir, saves.as_deref());
            }
            survey::SurveyCommand::Absent { saves } => {
                gff::absent::run(game_dir, saves.as_deref(), threads);
            }
            survey::SurveyCommand::Uti { field } => match field {
                survey::UtiField::Properties => uti::property_stats::run(game_dir, threads),
            },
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
        Command::Save(cmd) => match cmd {
            save::SaveCommand::Inspect {
                save: save_path,
                module,
            } => save::inspect::run(game_dir, &save_path, module.as_deref()),
            save::SaveCommand::Survey { saves } => save::survey::run(game_dir, &saves, threads),
        },
    }
}
