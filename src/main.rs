//! `ecp` — merge environment variables from a template into an existing `.env`.
//!
//! Typical usage is `ecp .env.example .env`: keys present in `.env` keep their
//! filled-in values, keys new in the template are added (and reported), and
//! keys no longer in the template are preserved under a separator with a
//! warning.
//!
//! The binary reads both files, runs them through [`parser::parse`] and
//! [`merge::merge`], then writes the serialized result back to the target.

mod cli;
mod merge;
mod parser;

use std::fs;
use std::io;
use std::path::Path;
use std::process::ExitCode;

use cli::{Cli, CliError};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match cli::parse_args(args) {
        Ok(cli) => cli,
        Err(CliError::HelpRequested) => {
            print!("{}", cli::help_text());
            return ExitCode::SUCCESS;
        }
        Err(CliError::Usage(msg)) => {
            eprintln!("error: {msg}\n");
            eprint!("{}", cli::help_text());
            return ExitCode::from(2);
        }
    };

    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Executes a full merge pass for the given CLI invocation.
///
/// Reads `cli.source` (required) and `cli.target` (treated as empty if it
/// doesn't exist), merges them, writes the result back to `cli.target`, and
/// prints the report to stdout/stderr. All IO errors are wrapped with the
/// offending path so the user sees which file failed.
fn run(cli: &Cli) -> io::Result<()> {
    let source_text = fs::read_to_string(&cli.source).map_err(|e| {
        io::Error::new(e.kind(), format!("reading {}: {e}", cli.source.display()))
    })?;

    let target_text = match fs::read_to_string(&cli.target) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            return Err(io::Error::new(
                e.kind(),
                format!("reading {}: {e}", cli.target.display()),
            ));
        }
    };

    let source_lines = parser::parse(&source_text);
    let target_lines = parser::parse(&target_text);
    let (merged, report) = merge::merge(&source_lines, &target_lines);
    let output = merge::serialize(&merged);

    fs::write(&cli.target, output).map_err(|e| {
        io::Error::new(e.kind(), format!("writing {}: {e}", cli.target.display()))
    })?;

    report_to_user(cli.target.as_path(), &report);
    Ok(())
}

/// Prints the merge outcome to the user.
///
/// Added keys go to stdout; orphan warnings go to stderr so they can be
/// filtered separately in shell pipelines. When both lists are empty the
/// function prints a single "up to date" line.
fn report_to_user(target: &Path, report: &merge::MergeReport) {
    let name = target.display();

    if report.added.is_empty() && report.orphans.is_empty() {
        println!("{name} is already up to date.");
        return;
    }

    if !report.added.is_empty() {
        let n = report.added.len();
        println!(
            "Added {n} new key{plural} to {name}:",
            plural = if n == 1 { "" } else { "s" }
        );
        for key in &report.added {
            println!("  - {key}");
        }
    }

    if !report.orphans.is_empty() {
        let n = report.orphans.len();
        eprintln!(
            "warning: {n} key{plural} in {name} {verb} no longer in the template (kept):",
            plural = if n == 1 { "" } else { "s" },
            verb = if n == 1 { "is" } else { "are" },
        );
        for key in &report.orphans {
            eprintln!("  - {key}");
        }
    }
}
