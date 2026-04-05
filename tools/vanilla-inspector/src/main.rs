//! Vanilla game corpus inspection and validation tool.

#![warn(clippy::as_conversions)]

mod mdl;

use clap::Parser;

/// Vanilla game corpus inspection and validation tool.
#[derive(Parser)]
#[command(name = "vanilla-inspector")]
enum Cli {
    /// MDL/MDX model format commands.
    #[command(subcommand)]
    Mdl(mdl::MdlCommand),
}

fn main() {
    let cli = Cli::parse();
    match cli {
        Cli::Mdl(cmd) => match cmd {
            mdl::MdlCommand::Extract {
                game_dir,
                resref,
                output,
            } => mdl::extract::run(&game_dir, &resref, &output),
            mdl::MdlCommand::Inspect {
                game_dir,
                resref,
                output,
            } => mdl::inspect::run(&game_dir, &resref, output.as_deref()),
            mdl::MdlCommand::Corpus { game_dir } => mdl::corpus::run(&game_dir),
            mdl::MdlCommand::AsciiCorpus { game_dir } => mdl::ascii_corpus::run(&game_dir),
            mdl::MdlCommand::RewriteAll { game_dir, output } => {
                mdl::rewrite_all::run(&game_dir, &output);
            }
        },
    }
}
