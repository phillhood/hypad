//! shypad entry point: daemon by default, CLI client for subcommands.

mod app;
mod cli;
mod note_view;
mod render;

use clap::Parser;

fn main() {
    let parsed = cli::Cli::parse();
    match parsed.cmd {
        None => {
            if let Err(e) = app::run() {
                eprintln!("shypad: {e}");
                std::process::exit(1);
            }
        }
        Some(cmd) => std::process::exit(cli::run(&cmd)),
    }
}
