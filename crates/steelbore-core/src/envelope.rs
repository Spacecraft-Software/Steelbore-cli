// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The CLI Standard §6 envelope and the writer that puts a result on stdout
//! in the resolved format (SBC-SRS-004, 005, 007).

use std::fmt;
use std::io::{self, Write};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::mode::{Format, Output, OutputMode};
use crate::text::printable;

/// The `metadata` half of the envelope.
#[derive(Debug, Clone, Serialize)]
pub struct Metadata {
    /// The tool's name.
    pub tool: &'static str,
    /// The tool's version.
    pub version: &'static str,
    /// The invocation, as parsed.
    pub command: String,
    /// When the result was produced (ISO 8601 UTC).
    pub timestamp: String,
    /// Set when `--dry-run` was given and nothing was changed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dry_run: bool,
    /// The maintainer line; carried by `--version` (CLI Standard §3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maintainer: Option<&'static str>,
    /// The project URL; carried by `--version`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub website: Option<&'static str>,
}

/// One command result: `{"metadata": …, "data": …}`.
#[derive(Debug, Clone, Serialize)]
pub struct Response<T> {
    /// Who produced the result, when and for which invocation.
    pub metadata: Metadata,
    /// The result itself.
    pub data: T,
}

impl<T: Serialize> Response<T> {
    /// A response stamped with the current time.
    #[must_use]
    pub fn new(tool: &'static str, command: impl Into<String>, data: T) -> Self {
        Self {
            metadata: Metadata {
                tool,
                version: crate::VERSION,
                command: command.into(),
                timestamp: crate::time::now(),
                dry_run: false,
                maintainer: None,
                website: None,
            },
            data,
        }
    }

    /// Marks the response as a `--dry-run` plan.
    #[must_use]
    pub const fn dry_run(mut self, dry_run: bool) -> Self {
        self.metadata.dry_run = dry_run;
        self
    }

    /// Adds the maintainer and project URL to the metadata.
    #[must_use]
    pub const fn with_attribution(mut self) -> Self {
        self.metadata.maintainer = Some(crate::MAINTAINER);
        self.metadata.website = Some(crate::WEBSITE);
        self
    }
}

/// Per-invocation rendering options from the global flags.
#[derive(Debug, Clone, Default)]
pub struct RenderOptions {
    /// `--fields`: keep only these keys of each data record.
    pub fields: Vec<String>,
    /// `--print0`: end each record with NUL instead of a newline.
    pub print0: bool,
}

/// Why a result could not be written.
#[derive(Debug)]
pub enum RenderError {
    /// stdout failed.
    Io(io::Error),
    /// `--fields` named a key no data record has.
    UnknownField(String),
    /// The result did not serialize; a bug in the command.
    Serialize(serde_json::Error),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "cannot write the result: {e}"),
            Self::UnknownField(name) => write!(f, "no field `{name}` in the result"),
            Self::Serialize(e) => write!(f, "cannot serialize the result: {e}"),
        }
    }
}

impl std::error::Error for RenderError {}

impl From<io::Error> for RenderError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Writes `response` to `w` in the resolved format.
///
/// Human mode writes `human`, the command's text rendering, one record per
/// entry. Every machine format is built from the same envelope, so JSON is a
/// superset of the text.
///
/// # Errors
///
/// [`RenderError::UnknownField`] when `--fields` names a key that no record
/// has; otherwise a write or serialization failure.
pub fn write_response<T: Serialize>(
    out: &Output,
    opts: &RenderOptions,
    response: &Response<T>,
    human: &[String],
    w: &mut impl Write,
) -> Result<(), RenderError> {
    let end: &[u8] = if opts.print0 { b"\0" } else { b"\n" };
    // `--fields` is checked in every mode, so a wrong name fails the same
    // way at a terminal as through a pipe.
    let mut data = serde_json::to_value(&response.data).map_err(RenderError::Serialize)?;
    select_fields(&mut data, &opts.fields)?;
    let format = match out.mode {
        OutputMode::Human => {
            for line in human {
                // Text from manifests and tools is shown, never obeyed.
                w.write_all(printable(line).as_bytes())?;
                w.write_all(end)?;
            }
            return Ok(());
        }
        OutputMode::Machine(format) => format,
    };
    let metadata = serde_json::to_value(&response.metadata).map_err(RenderError::Serialize)?;

    match format {
        Format::Json | Format::Explore => {
            let mut doc = Map::new();
            doc.insert("metadata".to_owned(), metadata);
            doc.insert("data".to_owned(), data);
            serde_json::to_writer(&mut *w, &doc).map_err(RenderError::Serialize)?;
            w.write_all(end)?;
        }
        Format::Yaml => {
            // Flow style: the JSON text is a valid YAML 1.2 document, which
            // needs no YAML emitter and cannot mis-quote a value.
            let mut doc = Map::new();
            doc.insert("metadata".to_owned(), metadata);
            doc.insert("data".to_owned(), data);
            serde_json::to_writer_pretty(&mut *w, &doc).map_err(RenderError::Serialize)?;
            w.write_all(end)?;
        }
        Format::Jsonl => {
            let mut head = Map::new();
            head.insert("metadata".to_owned(), metadata);
            serde_json::to_writer(&mut *w, &head).map_err(RenderError::Serialize)?;
            w.write_all(end)?;
            for record in records(&data) {
                serde_json::to_writer(&mut *w, record).map_err(RenderError::Serialize)?;
                w.write_all(end)?;
            }
        }
        Format::Csv => write_csv(&data, &opts.fields, end, w)?,
    }
    Ok(())
}

/// The records of a result: the elements of an array, or the value itself.
fn records(data: &Value) -> Vec<&Value> {
    match data {
        Value::Array(items) => items.iter().collect(),
        other => vec![other],
    }
}

/// Narrows every object record to `fields`, in the order given.
fn select_fields(data: &mut Value, fields: &[String]) -> Result<(), RenderError> {
    if fields.is_empty() {
        return Ok(());
    }
    // An empty list has no records to check a field against.
    let empty = matches!(data, Value::Array(items) if items.is_empty());
    // A repeated name selects its field once; duplicates are dropped, so
    // `--fields a,a` is `--fields a`, not an unknown field.
    let mut wanted: Vec<&str> = Vec::with_capacity(fields.len());
    for name in fields {
        if !wanted.contains(&name.as_str()) {
            wanted.push(name);
        }
    }
    let mut seen = vec![false; wanted.len()];
    let mut narrow = |record: &mut Value| {
        if let Value::Object(map) = record {
            let mut kept = Map::new();
            for (name, found) in wanted.iter().zip(seen.iter_mut()) {
                if let Some(v) = map.remove(*name) {
                    kept.insert((*name).to_owned(), v);
                    *found = true;
                }
            }
            *map = kept;
        }
    };
    match data {
        Value::Array(items) => items.iter_mut().for_each(&mut narrow),
        other => narrow(other),
    }
    match wanted.iter().zip(&seen).find(|(_, found)| !**found) {
        Some((name, _)) if !empty => Err(RenderError::UnknownField((*name).to_owned())),
        _ => Ok(()),
    }
}

/// RFC 4180 CSV: a header, then a row per record. The header is the
/// `--fields` names in the order given, or else every key in first-seen
/// order. A scalar record is one `value` column; a nested value is written
/// as its JSON text.
fn write_csv(data: &Value, fields: &[String], end: &[u8], w: &mut impl Write) -> io::Result<()> {
    let rows = records(data);
    let mut header: Vec<&str> = Vec::new();
    if rows.iter().any(|row| row.is_object()) {
        for name in fields {
            if !header.contains(&name.as_str()) {
                header.push(name);
            }
        }
    }
    for row in &rows {
        match row {
            Value::Object(map) => {
                for key in map.keys() {
                    if !header.contains(&key.as_str()) {
                        header.push(key);
                    }
                }
            }
            _ if !header.contains(&"value") => header.push("value"),
            _ => {}
        }
    }
    write_csv_row(w, header.iter().map(|h| (*h).to_owned()), end)?;
    for row in rows {
        let cells = header.iter().map(|key| match row {
            Value::Object(map) => map.get(*key).map_or_else(String::new, cell),
            scalar if *key == "value" => cell(scalar),
            _ => String::new(),
        });
        write_csv_row(w, cells, end)?;
    }
    Ok(())
}

fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn write_csv_row(
    w: &mut impl Write,
    cells: impl Iterator<Item = String>,
    end: &[u8],
) -> io::Result<()> {
    for (i, cell) in cells.enumerate() {
        if i > 0 {
            w.write_all(b",")?;
        }
        if cell.contains([',', '"', '\n', '\r']) {
            write!(w, "\"{}\"", cell.replace('"', "\"\""))?;
        } else {
            w.write_all(cell.as_bytes())?;
        }
    }
    // RFC 4180 ends rows with CRLF; LF is what every POSIX tool expects and
    // what the Standard requires of text (§6.5), so LF it is.
    w.write_all(end)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{RenderError, RenderOptions, Response, write_response};
    use crate::env::Environment;
    use crate::mode::{Format, Output, OutputFlags};

    fn render(format: Format, opts: &RenderOptions, data: Value) -> Result<String, RenderError> {
        let flags = OutputFlags {
            format: Some(format),
            ..OutputFlags::default()
        };
        let out = Output::resolve(&flags, &Environment::empty());
        let response = Response::new("steelbore", "steelbore test", data);
        let mut buf = Vec::new();
        write_response(&out, opts, &response, &[], &mut buf)?;
        Ok(String::from_utf8(buf).expect("UTF-8"))
    }

    #[test]
    fn json_is_one_document_in_the_envelope() {
        let text =
            render(Format::Json, &RenderOptions::default(), json!([{"a": 1}])).expect("renders");
        assert!(!text.starts_with('\u{feff}'), "no byte-order mark");
        let v: Value = serde_json::from_str(&text).expect("one JSON document");
        assert_eq!(v["metadata"]["tool"], "steelbore");
        assert!(
            v["metadata"]["timestamp"]
                .as_str()
                .is_some_and(|t| t.ends_with('Z'))
        );
        assert_eq!(v["data"][0]["a"], 1);
    }

    #[test]
    fn fields_narrow_records_and_reject_unknown_names() {
        let opts = RenderOptions {
            fields: vec!["b".to_owned()],
            print0: false,
        };
        let text = render(Format::Json, &opts, json!([{"a": 1, "b": 2}])).expect("renders");
        let v: Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!(v["data"], json!([{"b": 2}]));

        let opts = RenderOptions {
            fields: vec!["nope".to_owned()],
            print0: false,
        };
        assert!(matches!(
            render(Format::Json, &opts, json!([{"a": 1}])),
            Err(RenderError::UnknownField(name)) if name == "nope"
        ));
    }

    #[test]
    fn csv_quotes_and_jsonl_splits_records() {
        let data = json!([{"name": "a,b", "n": 1}, {"name": "say \"hi\"", "n": 2}]);
        let csv = render(Format::Csv, &RenderOptions::default(), data.clone()).expect("renders");
        assert_eq!(csv, "name,n\n\"a,b\",1\n\"say \"\"hi\"\"\",2\n");

        let jsonl = render(Format::Jsonl, &RenderOptions::default(), data).expect("renders");
        assert_eq!(jsonl.lines().count(), 3);
    }

    #[test]
    fn print0_ends_records_with_nul() {
        let opts = RenderOptions {
            fields: Vec::new(),
            print0: true,
        };
        let jsonl = render(Format::Jsonl, &opts, json!(["x", "y"])).expect("renders");
        assert_eq!(jsonl.matches('\0').count(), 3);
        assert!(!jsonl.contains('\n'));
    }

    #[test]
    fn print0_ends_whole_documents_with_nul() {
        let opts = RenderOptions {
            fields: Vec::new(),
            print0: true,
        };
        for format in [Format::Json, Format::Yaml] {
            let text = render(format, &opts, json!({"k": "v"})).expect("renders");
            assert!(text.ends_with('\0'), "{format:?} ends with NUL");
            assert_eq!(text.matches('\0').count(), 1);
        }
    }

    #[test]
    fn csv_header_follows_the_requested_field_order() {
        let opts = RenderOptions {
            fields: vec!["a".to_owned(), "b".to_owned()],
            print0: false,
        };
        let csv = render(Format::Csv, &opts, json!([{"b": 2}, {"a": 1, "b": 3}])).expect("renders");
        assert_eq!(csv, "a,b\n,2\n1,3\n");
    }

    #[test]
    fn human_mode_rejects_unknown_fields_too() {
        let env = Environment::empty().with_terminals(true, true);
        let out = Output::resolve(&OutputFlags::default(), &env);
        let response = Response::new("steelbore", "steelbore test", json!({"a": 1}));
        let opts = RenderOptions {
            fields: vec!["nope".to_owned()],
            print0: false,
        };
        let mut buf = Vec::new();
        let result = write_response(&out, &opts, &response, &["a 1".to_owned()], &mut buf);
        assert!(matches!(result, Err(RenderError::UnknownField(name)) if name == "nope"));
        assert_eq!(buf, b"", "nothing is written before the check");
    }

    #[test]
    fn yaml_is_valid_flow_yaml() {
        let text =
            render(Format::Yaml, &RenderOptions::default(), json!({"k": "v"})).expect("renders");
        let v: Value = serde_json::from_str(&text).expect("flow YAML is JSON text");
        assert_eq!(v["data"]["k"], "v");
    }
}
