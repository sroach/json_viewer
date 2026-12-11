use serde_json::Value;

/// What happened to a value at a given JSON path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    /// Key/element exists only in the right-hand (B) document.
    Added,
    /// Key/element exists only in the left-hand (A) document.
    Removed,
    /// Present in both, same type, different value.
    Modified,
    /// Present in both under the same key/index, but of different JSON types.
    TypeChanged,
}

impl DiffKind {
    /// Display symbol used in the change list.
    pub fn symbol(&self) -> &'static str {
        match self {
            DiffKind::Added => "+",
            DiffKind::Removed => "-",
            DiffKind::Modified => "~",
            DiffKind::TypeChanged => "T",
        }
    }

    /// CSS class suffix used for color coding.
    pub fn css_class(&self) -> &'static str {
        match self {
            DiffKind::Added => "added",
            DiffKind::Removed => "removed",
            DiffKind::Modified => "modified",
            DiffKind::TypeChanged => "type-changed",
        }
    }
}

/// A single difference between two JSON documents, labeled with a JSONPath.
#[derive(Debug, Clone, PartialEq)]
pub struct DiffEntry {
    pub kind: DiffKind,
    /// JSONPath of the difference, e.g. `$.store.book[0].title`.
    pub path: String,
    /// Compact JSON of the value in A (`None` for added entries).
    pub old_value: Option<String>,
    /// Compact JSON of the value in B (`None` for removed entries).
    pub new_value: Option<String>,
}

/// Number of entries per kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DiffSummary {
    pub added: usize,
    pub removed: usize,
    pub modified: usize,
    pub type_changed: usize,
}

impl DiffSummary {
    pub fn total(&self) -> usize {
        self.added + self.removed + self.modified + self.type_changed
    }
}

/// Options controlling how two documents are compared.
#[derive(Debug, Clone, Default)]
pub struct DiffOptions {
    /// JSONPath patterns whose matches are skipped, e.g. `$.items[*].updatedAt`.
    /// Supports literal keys, `[n]` indices and a single `[*]` wildcard per segment.
    pub ignore_patterns: Vec<String>,
    /// When true, array elements are matched by deep equality before diffing,
    /// so a pure reordering does not report differences.
    pub array_order_insensitive: bool,
}

/// One segment of a path under construction: an object key or an array index.
#[derive(Debug, Clone)]
enum Seg {
    Key(String),
    Index(usize),
}

/// One segment of an ignore pattern (see `DiffOptions::ignore_patterns`).
enum IgnoreSegment {
    Key(String),
    Index(usize),
    Wildcard,
}

/// Parses an ignore pattern like `$.items[*].updatedAt` or `users.0.name`.
/// A leading `$` is optional. Returns `None` for malformed patterns.
fn parse_ignore_pattern(pattern: &str) -> Option<Vec<IgnoreSegment>> {
    let s = pattern.trim();
    let s = s.strip_prefix('$').unwrap_or(s);
    let bytes = s.as_bytes();
    let mut pos = 0;
    let mut segments: Vec<IgnoreSegment> = Vec::new();

    while pos < bytes.len() {
        match bytes[pos] {
            b'.' => {
                pos += 1;
                let start = pos;
                while pos < bytes.len() && bytes[pos] != b'.' && bytes[pos] != b'[' {
                    pos += 1;
                }
                let key = &s[start..pos];
                if key.is_empty() {
                    return None;
                }
                segments.push(IgnoreSegment::Key(key.to_string()));
            }
            b'[' => {
                pos += 1;
                let start = pos;
                while pos < bytes.len() && bytes[pos] != b']' {
                    pos += 1;
                }
                if pos >= bytes.len() {
                    return None;
                }
                let inner = &s[start..pos];
                pos += 1; // closing bracket
                if inner.trim() == "*" {
                    segments.push(IgnoreSegment::Wildcard);
                } else {
                    let index = inner.trim().parse::<usize>().ok()?;
                    segments.push(IgnoreSegment::Index(index));
                }
            }
            _ => {
                if !segments.is_empty() {
                    return None;
                }
                let start = pos;
                while pos < bytes.len() && bytes[pos] != b'.' && bytes[pos] != b'[' {
                    pos += 1;
                }
                segments.push(IgnoreSegment::Key(s[start..pos].to_string()));
            }
        }
    }

    if segments.is_empty() {
        return None;
    }
    Some(segments)
}

/// Returns true if `path` matches any of the compiled ignore patterns.
fn matches_ignore(path: &[Seg], patterns: &[Vec<IgnoreSegment>]) -> bool {
    patterns.iter().any(|pattern| {
        pattern.len() == path.len()
            && pattern.iter().zip(path.iter()).all(|(p, seg)| match (p, seg) {
                (IgnoreSegment::Wildcard, _) => true,
                (IgnoreSegment::Key(pk), Seg::Key(sk)) => pk == sk,
                (IgnoreSegment::Index(pi), Seg::Index(si)) => pi == si,
                _ => false,
            })
    })
}

/// Formats path segments in JSONPath notation: `$.store.book[0].title`.
fn to_json_path(segments: &[Seg]) -> String {
    let mut out = String::from("$");
    for seg in segments {
        match seg {
            Seg::Key(k) => {
                out.push('.');
                out.push_str(k);
            }
            Seg::Index(i) => {
                out.push('[');
                out.push_str(&i.to_string());
                out.push(']');
            }
        }
    }
    out
}

fn compact(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// Broad JSON type used to detect type changes (numbers all compare equal-typed).
fn type_rank(value: &Value) -> u8 {
    match value {
        Value::Null => 0,
        Value::Bool(_) => 1,
        Value::Number(_) => 2,
        Value::String(_) => 3,
        Value::Array(_) => 4,
        Value::Object(_) => 5,
    }
}

fn push_entry(out: &mut Vec<DiffEntry>, kind: DiffKind, segments: &[Seg], old: Option<&Value>, new: Option<&Value>, compiled_patterns: &[Vec<IgnoreSegment>]) {
    if matches_ignore(segments, compiled_patterns) {
        return;
    }
    out.push(DiffEntry {
        kind,
        path: to_json_path(segments),
        old_value: old.map(compact),
        new_value: new.map(compact),
    });
}

/// Recursively diffs two values, appending every difference to `out`.
fn diff_values(a: &Value, b: &Value, opts: &DiffOptions, compiled_patterns: &[Vec<IgnoreSegment>], segments: &mut Vec<Seg>, out: &mut Vec<DiffEntry>) {
    if matches_ignore(segments, compiled_patterns) {
        return;
    }

    match (a, b) {
        (Value::Object(oa), Value::Object(ob)) => {
            for (key, va) in oa {
                segments.push(Seg::Key(key.clone()));
                match ob.get(key) {
                    Some(vb) => diff_values(va, vb, opts, compiled_patterns, segments, out),
                    None => push_entry(out, DiffKind::Removed, segments, Some(va), None, compiled_patterns),
                }
                segments.pop();
            }
            for (key, vb) in ob {
                if !oa.contains_key(key) {
                    segments.push(Seg::Key(key.clone()));
                    push_entry(out, DiffKind::Added, segments, None, Some(vb), compiled_patterns);
                    segments.pop();
                }
            }
        }
        (Value::Array(aa), Value::Array(ab)) => {
            if opts.array_order_insensitive {
                diff_arrays_unordered(aa, ab, opts, compiled_patterns, segments, out);
            } else {
                for i in 0..aa.len().max(ab.len()) {
                    segments.push(Seg::Index(i));
                    match (aa.get(i), ab.get(i)) {
                        (Some(x), Some(y)) => diff_values(x, y, opts, compiled_patterns, segments, out),
                        (Some(x), None) => push_entry(out, DiffKind::Removed, segments, Some(x), None, compiled_patterns),
                        (None, Some(y)) => push_entry(out, DiffKind::Added, segments, None, Some(y), compiled_patterns),
                        (None, None) => {}
                    }
                    segments.pop();
                }
            }
        }
        _ => {
            if type_rank(a) != type_rank(b) {
                push_entry(out, DiffKind::TypeChanged, segments, Some(a), Some(b), compiled_patterns);
            } else if a != b {
                push_entry(out, DiffKind::Modified, segments, Some(a), Some(b), compiled_patterns);
            }
        }
    }
}

/// Diffs two arrays when element order should not matter:
/// pass 1 matches identical elements by deep equality, pass 2 pairs the
/// remaining unmatched elements in their original relative order.
fn diff_arrays_unordered(
    aa: &[Value],
    ab: &[Value],
    opts: &DiffOptions,
    compiled_patterns: &[Vec<IgnoreSegment>],
    segments: &mut Vec<Seg>,
    out: &mut Vec<DiffEntry>,
) {
    let mut matched_a = vec![false; aa.len()];
    let mut matched_b = vec![false; ab.len()];

    for (i, x) in aa.iter().enumerate() {
        if let Some(j) = ab.iter().position(|y| y == x) {
            if !matched_b[j] {
                matched_a[i] = true;
                matched_b[j] = true;
            }
        }
    }

    let a_remaining: Vec<usize> = (0..aa.len()).filter(|i| !matched_a[*i]).collect();
    let b_remaining: Vec<usize> = (0..ab.len()).filter(|j| !matched_b[*j]).collect();

    for (k, &i) in a_remaining.iter().enumerate() {
        segments.push(Seg::Index(i));
        if let Some(&j) = b_remaining.get(k) {
            diff_values(&aa[i], &ab[j], opts, compiled_patterns, segments, out);
        } else {
            push_entry(out, DiffKind::Removed, segments, Some(&aa[i]), None, compiled_patterns);
        }
        segments.pop();
    }
    for &j in b_remaining.get(a_remaining.len()..).unwrap_or(&[]) {
        segments.push(Seg::Index(j));
        push_entry(out, DiffKind::Added, segments, None, Some(&ab[j]), compiled_patterns);
        segments.pop();
    }
}

/// Compares two JSON documents and returns a flat list of differences.
/// Object key order is always ignored (`serde_json` maps are sorted);
/// array ordering and ignore patterns are controlled by `opts`.
pub fn diff(a: &Value, b: &Value, opts: &DiffOptions) -> Vec<DiffEntry> {
    let compiled_patterns: Vec<Vec<IgnoreSegment>> =
        opts.ignore_patterns.iter().filter_map(|p| parse_ignore_pattern(p)).collect();
    let mut out = Vec::new();
    diff_values(a, b, opts, &compiled_patterns, &mut Vec::new(), &mut out);
    out
}

/// Counts entries per kind for the summary bar.
pub fn summarize(entries: &[DiffEntry]) -> DiffSummary {
    let mut summary = DiffSummary::default();
    for entry in entries {
        match entry.kind {
            DiffKind::Added => summary.added += 1,
            DiffKind::Removed => summary.removed += 1,
            DiffKind::Modified => summary.modified += 1,
            DiffKind::TypeChanged => summary.type_changed += 1,
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    fn default_opts() -> DiffOptions {
        DiffOptions::default()
    }

    #[test]
    fn test_identical_documents_have_no_differences() {
        let a = parse(r#"{"x": 1, "y": [1, 2, {"k": true}]}"#);
        let b = parse(r#"{"x": 1, "y": [1, 2, {"k": true}]}"#);
        assert!(diff(&a, &b, &default_opts()).is_empty());
    }

    #[test]
    fn test_object_key_order_is_ignored() {
        let a = parse(r#"{"x": 1, "y": 2}"#);
        let b = parse(r#"{"y": 2, "x": 1}"#);
        assert!(diff(&a, &b, &default_opts()).is_empty());
    }

    #[test]
    fn test_added_and_removed_keys() {
        let a = parse(r#"{"gone": 1, "same": 2}"#);
        let b = parse(r#"{"same": 2, "new": 3}"#);
        let entries = diff(&a, &b, &default_opts());
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].kind, DiffKind::Removed);
        assert_eq!(entries[0].path, "$.gone");
        assert_eq!(entries[0].old_value.as_deref(), Some("1"));
        assert_eq!(entries[0].new_value, None);
        assert_eq!(entries[1].kind, DiffKind::Added);
        assert_eq!(entries[1].path, "$.new");
        assert_eq!(entries[1].new_value.as_deref(), Some("3"));
    }

    #[test]
    fn test_modified_scalar() {
        let a = parse(r#"{"user": {"age": 30}}"#);
        let b = parse(r#"{"user": {"age": 31}}"#);
        let entries = diff(&a, &b, &default_opts());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, DiffKind::Modified);
        assert_eq!(entries[0].path, "$.user.age");
        assert_eq!(entries[0].old_value.as_deref(), Some("30"));
        assert_eq!(entries[0].new_value.as_deref(), Some("31"));
    }

    #[test]
    fn test_type_change() {
        let a = parse(r#"{"v": "30"}"#);
        let b = parse(r#"{"v": 30}"#);
        let entries = diff(&a, &b, &default_opts());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, DiffKind::TypeChanged);
    }

    #[test]
    fn test_nested_structure_paths() {
        let a = parse(r#"{"store": {"book": [{"title": "A"}, {"title": "B"}]}}"#);
        let b = parse(r#"{"store": {"book": [{"title": "A"}, {"title": "C"}], "sale": true}}"#);
        let entries = diff(&a, &b, &default_opts());
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().any(|e| e.path == "$.store.book[1].title" && e.kind == DiffKind::Modified));
        assert!(entries.iter().any(|e| e.path == "$.store.sale" && e.kind == DiffKind::Added));
    }

    #[test]
    fn test_array_length_difference() {
        let a = parse(r#"[1, 2]"#);
        let b = parse(r#"[1, 2, 3, 4]"#);
        let entries = diff(&a, &b, &default_opts());
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().all(|e| e.kind == DiffKind::Added));
        assert_eq!(entries[0].path, "$[2]");
        assert_eq!(entries[1].path, "$[3]");
    }

    #[test]
    fn test_root_type_change() {
        let a = parse(r#"{"x": 1}"#);
        let b = parse(r#"[1]"#);
        let entries = diff(&a, &b, &default_opts());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, DiffKind::TypeChanged);
        assert_eq!(entries[0].path, "$");
    }

    #[test]
    fn test_ignore_pattern_skips_subtree() {
        let opts = DiffOptions {
            ignore_patterns: vec!["$.items[*].updatedAt".to_string()],
            ..Default::default()
        };
        let a = parse(r#"{"items": [{"id": 1, "updatedAt": "2020"}, {"id": 2, "updatedAt": "2021"}]}"#);
        let b = parse(r#"{"items": [{"id": 1, "updatedAt": "2022"}, {"id": 2, "updatedAt": "2023"}]}"#);
        assert!(diff(&a, &b, &opts).is_empty());

        // Other fields still diff; the extra element is still reported.
        let c = parse(r#"{"items": [{"id": 9, "updatedAt": "2020"}]}"#);
        let entries = diff(&a, &c, &opts);
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().any(|e| e.path == "$.items[0].id" && e.kind == DiffKind::Modified));
        assert!(entries.iter().any(|e| e.path == "$.items[1]" && e.kind == DiffKind::Removed));
    }

    #[test]
    fn test_ignore_pattern_without_root_marker() {
        let opts = DiffOptions {
            ignore_patterns: vec!["meta.version".to_string()],
            ..Default::default()
        };
        let a = parse(r#"{"meta": {"version": 1}, "data": 2}"#);
        let b = parse(r#"{"meta": {"version": 2}, "data": 3}"#);
        let entries = diff(&a, &b, &opts);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "$.data");
    }

    #[test]
    fn test_array_order_insensitive_reorder_is_clean() {
        let opts = DiffOptions {
            array_order_insensitive: true,
            ..Default::default()
        };
        let a = parse(r#"{"list": [1, 2, 3]}"#);
        let b = parse(r#"{"list": [3, 1, 2]}"#);
        assert!(diff(&a, &b, &opts).is_empty());

        // Ordered mode would report changes for the same input.
        assert!(!diff(&a, &b, &default_opts()).is_empty());
    }

    #[test]
    fn test_array_order_insensitive_with_real_changes() {
        let opts = DiffOptions {
            array_order_insensitive: true,
            ..Default::default()
        };
        let a = parse(r#"{"list": [1, 2, 3, 4]}"#);
        let b = parse(r#"{"list": [4, 1, 2, 5]}"#);
        let entries = diff(&a, &b, &opts);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, DiffKind::Modified);
        assert_eq!(entries[0].old_value.as_deref(), Some("3"));
        assert_eq!(entries[0].new_value.as_deref(), Some("5"));
    }

    #[test]
    fn test_array_order_insensitive_matches_objects_by_equality() {
        let opts = DiffOptions {
            array_order_insensitive: true,
            ..Default::default()
        };
        let a = parse(r#"{"users": [{"name": "Alice"}, {"name": "Bob"}]}"#);
        let b = parse(r#"{"users": [{"name": "Bob"}, {"name": "Alice"}]}"#);
        assert!(diff(&a, &b, &opts).is_empty());

        let c = parse(r#"{"users": [{"name": "Bob"}, {"name": "Carol"}]}"#);
        let entries = diff(&a, &c, &opts);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, DiffKind::Modified);
    }

    #[test]
    fn test_malformed_ignore_pattern_is_tolerated() {
        let opts = DiffOptions {
            ignore_patterns: vec!["$.items[".to_string()],
            ..Default::default()
        };
        let a = parse(r#"{"x": 1}"#);
        let b = parse(r#"{"x": 2}"#);
        // Malformed patterns are skipped, the diff itself still runs.
        let entries = diff(&a, &b, &opts);
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn test_summarize_counts() {
        let a = parse(r#"{"a": 1, "b": 2, "c": 3, "d": 4, "e": "5"}"#);
        let b = parse(r#"{"b": "2", "c": 4, "f": 6}"#);
        let summary = summarize(&diff(&a, &b, &default_opts()));
        assert_eq!(summary.added, 1); // f
        assert_eq!(summary.removed, 3); // a, d, e
        assert_eq!(summary.modified, 1); // c: 3 -> 4
        assert_eq!(summary.type_changed, 1); // b: 2 -> "2"
        assert_eq!(summary.total(), 6);
    }
}