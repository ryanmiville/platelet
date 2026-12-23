//! `cargo run -p rymi-control -- --write` regenerates `docs/cli.md` from the command table;
//! `-- --check` fails if it's stale or an example doesn't parse back to its command (run by
//! `scripts/guardrails.sh`).

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/cli.md");
    let docs = rymi_control::cli::docs();
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    match mode.as_str() {
        "--write" => {
            if current != docs
                && let Err(e) = std::fs::write(&path, docs)
            {
                eprintln!("rymi-control: write docs/cli.md: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        "--check" => {
            let mut problems = rymi_control::cli::check();
            if current != docs {
                problems.push("stale: docs/cli.md (run `cargo run -p rymi-control -- --write`)".into());
            }
            for p in &problems {
                eprintln!("rymi-control: {p}");
            }
            if problems.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        _ => {
            eprintln!("usage: cargo run -p rymi-control -- --write | --check");
            ExitCode::FAILURE
        }
    }
}
