//! Hand-rolled command-line argument parsing for `ecp`.
//!
//! Kept dependency-free because the surface is tiny: two positional paths
//! and a `--help` flag. The `Cli` struct is designed so future flags
//! (`--dry-run`, `--remove-orphans`, `--quiet`, etc.) can be added as
//! additional fields without disturbing callers.

use std::path::PathBuf;

/// Parsed command-line arguments for an `ecp` invocation.
pub struct Cli {
    /// Path to the template file (e.g. `.env.example`). Must exist.
    pub source: PathBuf,
    /// Path to the user's env file (e.g. `.env`). Created if it doesn't exist.
    pub target: PathBuf,
}

/// Reasons [`parse_args`] may fail.
///
/// The two variants are separated so `main` can map them to different exit
/// codes: `HelpRequested` exits 0, `Usage` exits 2.
pub enum CliError {
    /// The user passed `-h` or `--help`. Not an error per se — just a signal
    /// to print help and exit successfully.
    HelpRequested,
    /// Argument parsing failed. The inner string is a human-readable reason
    /// suitable for printing to stderr.
    Usage(String),
}

const USAGE: &str = "\
Usage: ecp <source> <target>

Merge environment variables from <source> into <target>, keeping <target>'s
existing values. Keys only in <source> are added (and reported). Keys only
in <target> are kept and a warning is printed (appended under a
`# --- keys not in template ---` separator).

Example:
    ecp .env.example .env

Options:
    -h, --help    Show this help message and exit
";

/// Returns the static usage text printed by `--help` and on usage errors.
pub fn help_text() -> &'static str {
    USAGE
}

/// Parses an iterator of argument strings (typically `std::env::args().skip(1)`)
/// into a [`Cli`].
///
/// Accepts any iterator of string-like items to keep the function trivially
/// unit-testable — tests can pass `vec!["a", "b"]` without constructing real
/// process arguments.
pub fn parse_args<I, S>(args: I) -> Result<Cli, CliError>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut positional: Vec<String> = Vec::new();
    for arg in args {
        let a: String = arg.into();
        match a.as_str() {
            "-h" | "--help" => return Err(CliError::HelpRequested),
            s if s.starts_with('-') && s != "-" => {
                return Err(CliError::Usage(format!("unknown option: {s}")));
            }
            _ => positional.push(a),
        }
    }
    if positional.len() != 2 {
        return Err(CliError::Usage(format!(
            "expected 2 arguments (source and target), got {}",
            positional.len()
        )));
    }
    let mut it = positional.into_iter();
    let source = PathBuf::from(it.next().unwrap());
    let target = PathBuf::from(it.next().unwrap());
    Ok(Cli { source, target })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_two_positional() {
        let cli = match parse_args(vec!["a.env", "b.env"]) {
            Ok(c) => c,
            Err(_) => panic!("expected Ok"),
        };
        assert_eq!(cli.source, PathBuf::from("a.env"));
        assert_eq!(cli.target, PathBuf::from("b.env"));
    }

    #[test]
    fn help_flag_short_and_long() {
        assert!(matches!(parse_args(vec!["-h"]), Err(CliError::HelpRequested)));
        assert!(matches!(
            parse_args(vec!["--help"]),
            Err(CliError::HelpRequested)
        ));
    }

    #[test]
    fn missing_args_is_usage_error() {
        assert!(matches!(parse_args(vec!["a"]), Err(CliError::Usage(_))));
        assert!(matches!(
            parse_args(Vec::<String>::new()),
            Err(CliError::Usage(_))
        ));
    }

    #[test]
    fn too_many_args_is_usage_error() {
        assert!(matches!(
            parse_args(vec!["a", "b", "c"]),
            Err(CliError::Usage(_))
        ));
    }

    #[test]
    fn unknown_flag_is_usage_error() {
        assert!(matches!(
            parse_args(vec!["--foo", "a", "b"]),
            Err(CliError::Usage(_))
        ));
    }
}
