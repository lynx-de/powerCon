//! `powercon-cli`: runs the commands of the registry without a window.
//!
//!   powercon-cli --version
//!   powercon-cli commands              list command ids with their params
//!   powercon-cli run <id> [<json>]     run a command, print its result as JSON
//!   powercon-cli run <id> -            the same with the JSON from standard input, for passwords: arguments are
//!                                      visible to everyone on the computer
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

use std::io::{Read, Write};
use std::process::ExitCode;

use powercon_engine::{CommandSpec, Session, commands};
use serde_json::Value;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("powercon-cli: {msg}");
    ExitCode::FAILURE
}

/// Prints a line. A reader that closed the pipe (`| head`) ends the program quietly; `println!` would panic.
fn out(line: impl std::fmt::Display) -> ExitCode {
    match writeln!(std::io::stdout(), "{line}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => fail(e),
    }
}

/// Far more than the params of any command.
const MAX_INPUT: u64 = 1024 * 1024;

fn run(id: &str, params: Option<&str>) -> ExitCode {
    let mut input = Vec::new();
    let is_argument = params != Some("-");
    let params = if !is_argument {
        if let Err(e) = std::io::stdin().take(MAX_INPUT + 1).read_to_end(&mut input) {
            return fail(e);
        }
        if input.len() as u64 > MAX_INPUT {
            return fail("the params on standard input are larger than 1 MiB");
        }
        Some(input.as_slice())
    } else {
        params.map(str::as_bytes)
    };
    let params = match params.map(serde_json::from_slice::<Value>) {
        None => Value::Null,
        Some(Ok(v)) => v,
        Some(Err(e)) => return fail(format!("params are not JSON: {e}")),
    };
    if is_argument && params.get("password").is_some_and(|p| !p.is_null()) {
        return fail(format!("a password in an argument is visible to everyone on the computer; use run {id} -"));
    }
    match Session::open().and_then(|s| s.run(id, &params)) {
        Ok(v) => out(format_args!("{v:#}")),
        Err(e) => fail(e),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["--version"] => out(concat!("powercon-cli ", env!("CARGO_PKG_VERSION"))),
        ["commands"] => {
            let line = |c: &CommandSpec| {
                let params = if c.params.is_empty() { String::new() } else { format!("\n{:<20}   {}", "", c.params) };
                format!("{:<20} {}{params}", c.id, c.label)
            };
            out(commands().iter().map(line).collect::<Vec<_>>().join("\n"))
        }
        ["run", id] => run(id, None),
        ["run", id, params] => run(id, Some(params)),
        _ => fail(format!("unknown call: {} (see powercon-cli commands)", args.join(" "))),
    }
}
