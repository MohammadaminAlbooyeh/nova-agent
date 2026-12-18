//! JSON / CSV / text conversion.

use std::io;

use serde::Serialize;
use serde_json::ser::{Formatter, PrettyFormatter};
use serde_json::{Map, Value};

use crate::pyrepr;

pub fn parse(data: &str, input_format: &str) -> Result<Value, String> {
    match input_format {
        "json" => serde_json::from_str(data).map_err(|e| format!("invalid JSON: {e}")),
        "csv" => parse_csv(data),
        _ => Ok(Value::String(data.to_string())),
    }
}

fn parse_csv(data: &str) -> Result<Value, String> {
    let mut reader = csv::ReaderBuilder::new().flexible(true).from_reader(data.as_bytes());
    let headers: Vec<String> = reader
        .headers()
        .map_err(|e| format!("invalid CSV: {e}"))?
        .iter()
        .map(str::to_string)
        .collect();
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| format!("invalid CSV: {e}"))?;
        let mut row = Map::new();
        for (i, name) in headers.iter().enumerate() {
            // a short row leaves the missing columns null, like csv.DictReader
            let value = record.get(i).map_or(Value::Null, |v| Value::String(v.to_string()));
            row.insert(name.clone(), value);
        }
        rows.push(Value::Object(row));
    }
    Ok(Value::Array(rows))
}

/// `json.dumps(value, indent=2)`: two-space indent and non-ASCII escaped.
pub fn to_json(value: &Value) -> Result<String, String> {
    let mut out = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut out, AsciiPretty(PrettyFormatter::with_indent(b"  ")));
    value.serialize(&mut ser).map_err(|e| e.to_string())?;
    String::from_utf8(out).map_err(|e| e.to_string())
}

pub fn to_csv(value: &Value) -> Result<String, String> {
    let rows = match value {
        Value::Array(rows) if !rows.is_empty() => rows,
        other => return Ok(pyrepr::text(other)),
    };
    let first = rows[0].as_object().ok_or("CSV output needs a list of objects")?;
    let fields: Vec<&String> = first.keys().collect();

    let mut writer = csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(Vec::new());
    writer.write_record(fields.iter().map(|f| f.as_str())).map_err(|e| e.to_string())?;
    for row in rows {
        let row = row.as_object().ok_or("CSV output needs a list of objects")?;
        if let Some(extra) = row.keys().find(|k| !first.contains_key(*k)) {
            return Err(format!("dict contains fields not in fieldnames: {}", pyrepr::repr(&Value::String(extra.clone()))));
        }
        let cells: Vec<String> = fields
            .iter()
            .map(|f| match row.get(*f) {
                None | Some(Value::Null) => String::new(),
                Some(v) => pyrepr::text(v),
            })
            .collect();
        writer.write_record(&cells).map_err(|e| e.to_string())?;
    }
    let bytes = writer.into_inner().map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

pub fn convert(data: &str, input_format: &str, output_format: &str) -> Result<String, String> {
    let value = parse(data, input_format)?;
    match output_format {
        "json" => to_json(&value),
        "csv" => to_csv(&value),
        _ => Ok(pyrepr::text(&value)),
    }
}

/// Pretty printer that writes every non-ASCII character as `\uXXXX`.
struct AsciiPretty<'a>(PrettyFormatter<'a>);

impl Formatter for AsciiPretty<'_> {
    fn begin_array<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> { self.0.begin_array(w) }
    fn end_array<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> { self.0.end_array(w) }
    fn begin_array_value<W: ?Sized + io::Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> { self.0.begin_array_value(w, first) }
    fn end_array_value<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> { self.0.end_array_value(w) }
    fn begin_object<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> { self.0.begin_object(w) }
    fn end_object<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> { self.0.end_object(w) }
    fn begin_object_key<W: ?Sized + io::Write>(&mut self, w: &mut W, first: bool) -> io::Result<()> { self.0.begin_object_key(w, first) }
    fn begin_object_value<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> { self.0.begin_object_value(w) }
    fn end_object_value<W: ?Sized + io::Write>(&mut self, w: &mut W) -> io::Result<()> { self.0.end_object_value(w) }

    fn write_string_fragment<W: ?Sized + io::Write>(&mut self, w: &mut W, fragment: &str) -> io::Result<()> {
        let mut start = 0;
        for (i, c) in fragment.char_indices() {
            if c.is_ascii() {
                continue;
            }
            w.write_all(fragment[start..i].as_bytes())?;
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                write!(w, "\\u{unit:04x}")?;
            }
            start = i + c.len_utf8();
        }
        w.write_all(fragment[start..].as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_is_indented_and_ascii_escaped() {
        let out = convert(r#"{"b":[1,2],"a":"é😀","e":[],"o":{}}"#, "json", "json").unwrap();
        assert_eq!(
            out,
            "{\n  \"b\": [\n    1,\n    2\n  ],\n  \"a\": \"\\u00e9\\ud83d\\ude00\",\n  \"e\": [],\n  \"o\": {}\n}"
        );
    }

    #[test]
    fn big_numbers_survive() {
        assert_eq!(convert("[123456789012345678901234567890]", "json", "json").unwrap(), "[\n  123456789012345678901234567890\n]");
    }

    #[test]
    fn csv_to_json_and_back() {
        let json = convert("name,age\nAda,36\nLin,29\n", "csv", "json").unwrap();
        assert!(json.contains("\"name\": \"Ada\""));
        let csv = convert(&json, "json", "csv").unwrap();
        assert_eq!(csv, "name,age\r\nAda,36\r\nLin,29\r\n");
    }

    #[test]
    fn short_csv_rows_are_null() {
        let v = parse("a,b\n1\n", "csv").unwrap();
        assert_eq!(pyrepr::repr(&v), "[{'a': '1', 'b': None}]");
    }

    #[test]
    fn csv_quotes_and_non_string_cells() {
        let out = convert(r#"[{"a":"x,y","b":null,"c":[1],"d":true}]"#, "json", "csv").unwrap();
        assert_eq!(out, "a,b,c,d\r\n\"x,y\",,[1],True\r\n");
    }

    #[test]
    fn csv_output_of_a_non_list_is_its_text() {
        assert_eq!(convert(r#"{"a":1}"#, "json", "csv").unwrap(), "{'a': 1}");
        assert_eq!(convert("[]", "json", "csv").unwrap(), "[]");
    }

    #[test]
    fn extra_fields_are_an_error() {
        assert!(convert(r#"[{"a":1},{"a":2,"b":3}]"#, "json", "csv").is_err());
    }

    #[test]
    fn text_passes_through() {
        assert_eq!(convert("hello", "text", "text").unwrap(), "hello");
        assert_eq!(convert("[1, 2]", "json", "text").unwrap(), "[1, 2]");
        assert!(convert("{", "json", "text").is_err());
    }
}
