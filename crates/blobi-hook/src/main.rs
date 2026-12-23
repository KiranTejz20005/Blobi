//! Replacement for `scripts/nfy-hook.ps1` / `.cmd`: connect to `\\.\pipe\blobi`,
//! send one message line, print the one-line reply, exit. Std only, no runtime.
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

const PIPE: &str = r"\\.\pipe\blobi";
const CONNECT_TIMEOUT: Duration = Duration::from_millis(1500);

fn connect(path: &str) -> std::io::Result<std::fs::File> {
    let start = Instant::now();
    loop {
        match OpenOptions::new().read(true).write(true).open(path) {
            Ok(f) => return Ok(f),
            // Not listening yet (2, 3) or all instances busy (231): retry until the timeout.
            Err(e)
                if matches!(e.raw_os_error(), Some(2) | Some(3) | Some(231))
                    && start.elapsed() < CONNECT_TIMEOUT =>
            {
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(e),
        }
    }
}

fn exchange(path: &str, message: &str) -> std::io::Result<Option<String>> {
    let mut pipe = connect(path)?;
    pipe.write_all(message.trim_end_matches(['\r', '\n']).as_bytes())?;
    pipe.write_all(b"\n")?;
    pipe.flush()?;
    let mut reply = String::new();
    BufReader::new(pipe).read_line(&mut reply)?;
    let reply = reply.trim_end();
    Ok(if reply.is_empty() {
        None
    } else {
        Some(reply.to_string())
    })
}

fn main() {
    let message = match std::env::args().nth(1) {
        Some(m) => m,
        None => {
            eprintln!("usage: blobi-hook <json-message>");
            std::process::exit(2);
        }
    };
    match exchange(PIPE, &message) {
        Ok(Some(reply)) => println!("{reply}"),
        Ok(None) => {}
        Err(e) => {
            eprintln!("Could not connect to Blobi pipe {PIPE}: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_pipe_times_out_with_error() {
        let start = Instant::now();
        assert!(exchange(r"\\.\pipe\blobi-hook-test-absent", "{}").is_err());
        assert!(start.elapsed() >= CONNECT_TIMEOUT);
    }

    #[test]
    fn the_pipe_path_is_the_one_the_app_listens_on() {
        // What `blobi_net::pipe::PIPE_PATH` says; this crate depends on nothing, so it is repeated.
        let source = include_str!("../../blobi-net/src/pipe.rs");
        assert!(source.contains(&format!("pub const PIPE_PATH: &str = r\"{PIPE}\";")));
        assert!(PIPE.starts_with(r"\\.\pipe\"));
    }
}
