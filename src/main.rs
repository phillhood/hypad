//! shypad entry point: daemon by default, CLI client for subcommands.

mod app;
mod note_view;
mod render;

fn main() {
    // CLI dispatch is added in Task 9; for now always run the daemon.
    if let Err(e) = app::run() {
        eprintln!("shypad: {e}");
        std::process::exit(1);
    }
}
