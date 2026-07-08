//! CLI <-> daemon IPC over a unix socket. One JSON command per line, one JSON reply.

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    New,
    List,
    Hide,
    Show,
    Toggle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case")]
pub enum Reply {
    Ok,
    Notes { ids: Vec<String> },
    Error { message: String },
}

pub fn encode<T: Serialize>(v: &T) -> String {
    let mut s = serde_json::to_string(v).expect("serializable");
    s.push('\n');
    s
}

pub fn decode_command(line: &str) -> Result<Command> {
    serde_json::from_str(line.trim()).context("decoding command")
}

pub fn decode_reply(line: &str) -> Result<Reply> {
    serde_json::from_str(line.trim()).context("decoding reply")
}

pub fn socket_path() -> Result<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .context("XDG_RUNTIME_DIR not set")?;
    Ok(dir.join("shypad.sock"))
}

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};

/// Client: connect to a running daemon, send one command, return its reply.
pub fn send(cmd: &Command) -> Result<Reply> {
    let path = socket_path()?;
    let mut stream = UnixStream::connect(&path)
        .with_context(|| format!("connecting to {} (is the daemon running?)", path.display()))?;
    stream.write_all(encode(cmd).as_bytes())?;
    stream.flush()?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    decode_reply(&line)
}

/// Daemon-side: bind the unix socket and stream decoded commands to the app.
/// Each connection gets an immediate `Reply::Ok` (v1 simplification per the
/// plan: `List` doesn't wait for a real ids snapshot from `App` state).
pub fn listen_stream() -> impl iced::futures::Stream<Item = Command> {
    use iced::futures::SinkExt;

    iced::stream::channel(100, async move |mut sender| {
        let Ok(path) = socket_path() else { return };
        let _ = std::fs::remove_file(&path); // clear a stale socket from a crashed prior run
        let Ok(listener) = UnixListener::bind(&path) else { return }; // socket busy: a live daemon owns it

        // UnixListener::accept blocks, so run it on a dedicated OS thread and
        // relay into the async Sender via a std::sync::mpsc bridge.
        let (relay_tx, relay_rx) = std::sync::mpsc::channel::<Command>();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                handle_client(stream, &relay_tx);
            }
        });

        loop {
            match relay_rx.recv() {
                Ok(cmd) => {
                    if sender.send(cmd).await.is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    })
}

fn handle_client(mut stream: UnixStream, relay_tx: &std::sync::mpsc::Sender<Command>) {
    let Ok(cloned) = stream.try_clone() else { return };
    let mut reader = BufReader::new(cloned);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.is_empty() {
        return;
    }
    let Ok(cmd) = decode_command(&line) else { return };
    let _ = relay_tx.send(cmd);
    let _ = stream.write_all(encode(&Reply::Ok).as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_round_trips() {
        for c in [Command::New, Command::List, Command::Hide, Command::Show, Command::Toggle] {
            let line = encode(&c);
            assert!(line.ends_with('\n'));
            assert_eq!(decode_command(&line).unwrap(), c);
        }
    }

    #[test]
    fn reply_round_trips() {
        let r = Reply::Notes { ids: vec!["a".into(), "b".into()] };
        assert_eq!(decode_reply(&encode(&r)).unwrap(), r);
    }

    #[test]
    fn decode_rejects_garbage() {
        assert!(decode_command("not json\n").is_err());
    }
}
