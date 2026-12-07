//! `commander-sandbox`: `npm run sandbox -- <feature|all>`.

#![forbid(unsafe_code)]

use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use commander_core::Timestamp;
use commander_sandbox::{Line, run};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect();
    let root = match std::env::current_dir() {
        Ok(root) => root,
        Err(error) => {
            print(&[Line::Err(format!("cannot read the working folder: {error}"))]);
            return ExitCode::from(1);
        }
    };
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let done = run(&args, &root, Timestamp::from_secs(secs));
    print(&done.lines);
    ExitCode::from(done.status)
}

#[expect(clippy::print_stdout, clippy::print_stderr, reason = "the generator's output")]
fn print(lines: &[Line]) {
    for line in lines {
        match line {
            Line::Out(text) => println!("{text}"),
            Line::Err(text) => eprintln!("{text}"),
        }
    }
}
