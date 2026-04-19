//! Merges a source `.env` (template) into a target `.env` (user's file).
//!
//! The merge is a "rebuild from template" operation: the output follows the
//! source's ordering and comments, but values for overlapping keys come from
//! the target. Keys only in the target (orphans) are appended at the end
//! under a separator so they aren't silently lost.
//!
//! This module is intentionally agnostic to IO — it operates on already-parsed
//! `Vec<Line>` inputs. That makes it trivial to unit-test and leaves room to
//! add alternate merge strategies (e.g. `--append-only`) as separate functions.

use std::collections::{HashMap, HashSet};

use crate::parser::Line;

/// Summary of what changed during a [`merge`] call.
///
/// Order is stable: `added` follows the template's ordering, and `orphans`
/// follows the target file's ordering. Callers can rely on this for
/// deterministic output.
pub struct MergeReport {
    /// Keys present in source but not in target — newly introduced by the
    /// template and added to the output with the template's default value.
    pub added: Vec<String>,
    /// Keys present in target but not in source — likely removed from the
    /// template. Preserved in the output under a separator rather than
    /// dropped, to avoid destroying local overrides.
    pub orphans: Vec<String>,
}

/// Merges `source` into `target`, producing a rebuilt line list and a report.
///
/// For each `KeyValue` in `source`:
/// - if the key exists in `target`, emit it with the target's value (local
///   edits are preserved);
/// - otherwise, emit it with the source's value and record it as "added".
///
/// Comments and blanks from `source` pass through unchanged. Keys that exist
/// in `target` but not in `source` are appended at the end under a
/// `# --- keys not in template ---` separator and recorded as "orphans".
///
/// Duplicate keys in either input resolve to the last occurrence (last-wins).
///
/// # Examples
///
/// ```
/// let src = parser::parse("API=default\nPORT=3000");
/// let tgt = parser::parse("API=secret-123");
/// let (out, report) = merge::merge(&src, &tgt);
/// assert_eq!(report.added, vec!["PORT".to_string()]);
/// assert!(report.orphans.is_empty());
/// ```
pub fn merge(source: &[Line], target: &[Line]) -> (Vec<Line>, MergeReport) {
    let mut target_values: HashMap<String, String> = HashMap::new();
    let mut target_order: Vec<String> = Vec::new();
    for line in target {
        if let Line::KeyValue { key, value, .. } = line {
            if !target_values.contains_key(key) {
                target_order.push(key.clone());
            }
            target_values.insert(key.clone(), value.clone());
        }
    }

    let mut out: Vec<Line> = Vec::with_capacity(source.len());
    let mut added: Vec<String> = Vec::new();
    let mut consumed: HashSet<String> = HashSet::new();

    for line in source {
        match line {
            Line::KeyValue { key, value, export } => {
                if let Some(existing) = target_values.get(key) {
                    out.push(Line::KeyValue {
                        key: key.clone(),
                        value: existing.clone(),
                        export: *export,
                    });
                    consumed.insert(key.clone());
                } else {
                    out.push(Line::KeyValue {
                        key: key.clone(),
                        value: value.clone(),
                        export: *export,
                    });
                    added.push(key.clone());
                }
            }
            other => out.push(other.clone()),
        }
    }

    let orphans: Vec<String> = target_order
        .into_iter()
        .filter(|k| !consumed.contains(k))
        .collect();

    if !orphans.is_empty() {
        out.push(Line::Blank);
        out.push(Line::Comment("# --- keys not in template ---".into()));
        for key in &orphans {
            let value = target_values.get(key).cloned().unwrap_or_default();
            out.push(Line::KeyValue {
                key: key.clone(),
                value,
                export: false,
            });
        }
    }

    (out, MergeReport { added, orphans })
}

/// Renders a line list back to `.env` text.
///
/// Each line gets a trailing `\n`, and `KeyValue` lines re-emit the `export`
/// prefix if it was set. The output always ends with a newline, even if the
/// input did not.
pub fn serialize(lines: &[Line]) -> String {
    let mut s = String::new();
    for line in lines {
        match line {
            Line::KeyValue { key, value, export } => {
                if *export {
                    s.push_str("export ");
                }
                s.push_str(key);
                s.push('=');
                s.push_str(value);
                s.push('\n');
            }
            Line::Comment(c) => {
                s.push_str(c);
                s.push('\n');
            }
            Line::Blank => s.push('\n'),
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    #[test]
    fn overlap_keeps_target_value() {
        let src = parse("API=default");
        let tgt = parse("API=real-secret");
        let (out, report) = merge(&src, &tgt);
        assert_eq!(serialize(&out), "API=real-secret\n");
        assert!(report.added.is_empty());
        assert!(report.orphans.is_empty());
    }

    #[test]
    fn new_key_reported_as_added() {
        let src = parse("API=x\nPORT=3000");
        let tgt = parse("API=real");
        let (out, report) = merge(&src, &tgt);
        assert_eq!(serialize(&out), "API=real\nPORT=3000\n");
        assert_eq!(report.added, vec!["PORT".to_string()]);
        assert!(report.orphans.is_empty());
    }

    #[test]
    fn comments_from_source_preserved() {
        let src = parse("# db\nDB=local\n\n# api\nAPI=x");
        let tgt = parse("DB=prod\nAPI=real");
        let (out, _report) = merge(&src, &tgt);
        assert_eq!(
            serialize(&out),
            "# db\nDB=prod\n\n# api\nAPI=real\n"
        );
    }

    #[test]
    fn orphans_appended_with_separator() {
        let src = parse("API=x");
        let tgt = parse("API=real\nLEGACY=1");
        let (out, report) = merge(&src, &tgt);
        assert_eq!(
            serialize(&out),
            "API=real\n\n# --- keys not in template ---\nLEGACY=1\n"
        );
        assert_eq!(report.orphans, vec!["LEGACY".to_string()]);
    }

    #[test]
    fn empty_target_all_added() {
        let src = parse("A=1\nB=2");
        let tgt: Vec<Line> = parse("");
        let (out, report) = merge(&src, &tgt);
        assert_eq!(serialize(&out), "A=1\nB=2\n");
        assert_eq!(report.added, vec!["A".to_string(), "B".to_string()]);
    }

    #[test]
    fn empty_source_all_orphan() {
        let src: Vec<Line> = parse("");
        let tgt = parse("A=1\nB=2");
        let (out, report) = merge(&src, &tgt);
        assert_eq!(report.orphans, vec!["A".to_string(), "B".to_string()]);
        let s = serialize(&out);
        assert!(s.contains("# --- keys not in template ---"));
        assert!(s.contains("A=1"));
        assert!(s.contains("B=2"));
    }

    #[test]
    fn export_flag_from_source_retained_on_substitution() {
        let src = parse("export DB=default");
        let tgt = parse("DB=real");
        let (out, _) = merge(&src, &tgt);
        assert_eq!(serialize(&out), "export DB=real\n");
    }
}
