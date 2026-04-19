//! Line-preserving parser for `.env`-style files.
//!
//! Unlike a typical env loader (which returns a `HashMap`), this parser keeps
//! the original structure — comments, blank lines, and ordering — so the file
//! can be re-serialized with minimal disruption. That's essential for `ecp`'s
//! "rebuild the target using the template's layout" merge strategy.
//!
//! # Supported syntax
//!
//! - `KEY=value`
//! - `KEY="quoted value"` / `KEY='quoted value'` (quotes are retained verbatim
//!   in the stored value; the parser does not unquote or interpret escapes)
//! - Optional leading `export ` prefix
//! - Full-line `# comments` and blank lines are preserved
//!
//! Malformed lines (not matching any of the above) are retained as
//! [`Line::Comment`] rather than being dropped, so a round-trip through
//! [`parse`] + `serialize` never loses content.
//!
//! # Not supported
//!
//! Multi-line quoted values, inline `# comments` after a value, and escape
//! sequence interpretation. These are rare in `.env.example` files and adding
//! them would require a real tokenizer.

/// A single line from a `.env` file, classified for structure-preserving
/// round-tripping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// A `KEY=VALUE` assignment, optionally prefixed with `export`.
    ///
    /// `value` holds the raw right-hand side verbatim (including surrounding
    /// quotes, if any). `export` is `true` iff the original line had an
    /// `export ` prefix — preserved so re-serialization keeps the same shape.
    KeyValue {
        key: String,
        value: String,
        export: bool,
    },
    /// A comment or unparseable line, stored verbatim (without the trailing
    /// newline). Storing malformed lines here keeps the parser lossless.
    Comment(String),
    /// A blank (whitespace-only) line.
    Blank,
}

/// Parses an `.env` file's contents into an ordered `Vec<Line>`.
///
/// The output preserves order, comments, and blank lines so that the result
/// can be round-tripped back to text (see `merge::serialize`). Line endings
/// are normalized: both `\n` and `\r\n` input are accepted, but the stored
/// content never includes trailing newlines.
///
/// # Examples
///
/// ```
/// let lines = parser::parse("# db\nDB_URL=postgres://x\n");
/// assert_eq!(lines.len(), 2);
/// ```
pub fn parse(input: &str) -> Vec<Line> {
    input.lines().map(parse_line).collect()
}

fn parse_line(line: &str) -> Line {
    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return Line::Blank;
    }
    if trimmed.starts_with('#') {
        return Line::Comment(line.to_string());
    }

    let (rest, export) = match trimmed.strip_prefix("export ") {
        Some(r) => (r.trim_start(), true),
        None => (trimmed, false),
    };

    if let Some(eq_idx) = rest.find('=') {
        let key = &rest[..eq_idx];
        let value = &rest[eq_idx + 1..];
        if is_valid_key(key) {
            return Line::KeyValue {
                key: key.to_string(),
                value: value.to_string(),
                export,
            };
        }
    }
    Line::Comment(line.to_string())
}

fn is_valid_key(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kv(key: &str, value: &str) -> Line {
        Line::KeyValue {
            key: key.into(),
            value: value.into(),
            export: false,
        }
    }

    #[test]
    fn simple_key_value() {
        assert_eq!(parse("FOO=bar"), vec![kv("FOO", "bar")]);
    }

    #[test]
    fn quoted_value_preserved_verbatim() {
        assert_eq!(
            parse("FOO=\"hello world\""),
            vec![kv("FOO", "\"hello world\"")]
        );
    }

    #[test]
    fn export_prefix() {
        assert_eq!(
            parse("export DATABASE_URL=postgres://x"),
            vec![Line::KeyValue {
                key: "DATABASE_URL".into(),
                value: "postgres://x".into(),
                export: true,
            }]
        );
    }

    #[test]
    fn comments_and_blanks_preserved() {
        let input = "# header\n\nFOO=bar\n";
        assert_eq!(
            parse(input),
            vec![
                Line::Comment("# header".into()),
                Line::Blank,
                kv("FOO", "bar"),
            ]
        );
    }

    #[test]
    fn malformed_line_retained_as_comment() {
        assert_eq!(
            parse("not a valid line"),
            vec![Line::Comment("not a valid line".into())]
        );
    }

    #[test]
    fn value_with_equals_sign() {
        assert_eq!(parse("FOO=a=b=c"), vec![kv("FOO", "a=b=c")]);
    }

    #[test]
    fn empty_value() {
        assert_eq!(parse("FOO="), vec![kv("FOO", "")]);
    }

    #[test]
    fn empty_input() {
        assert_eq!(parse(""), Vec::<Line>::new());
    }
}
