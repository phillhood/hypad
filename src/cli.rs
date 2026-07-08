//! Thin CLI client: parse a subcommand and send it to the running daemon.

use clap::{Parser, Subcommand};
use shypad::ipc::{self, Command as IpcCmd};

#[derive(Parser)]
#[command(name = "shypad")]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Option<Cmd>,
}

#[derive(Subcommand)]
pub enum Cmd {
    New,
    List,
    Hide,
    Show,
    Toggle,
}

pub fn to_ipc(cmd: &Cmd) -> IpcCmd {
    match cmd {
        Cmd::New => IpcCmd::New,
        Cmd::List => IpcCmd::List,
        Cmd::Hide => IpcCmd::Hide,
        Cmd::Show => IpcCmd::Show,
        Cmd::Toggle => IpcCmd::Toggle,
    }
}

pub fn run(cmd: &Cmd) -> i32 {
    match ipc::send(&to_ipc(cmd)) {
        Ok(reply) => {
            println!("{reply:?}");
            0
        }
        Err(e) => {
            eprintln!("shypad: {e}");
            1
        }
    }
}
