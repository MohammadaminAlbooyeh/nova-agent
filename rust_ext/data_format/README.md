# data_format (Rust extension)

Converts data between JSON, CSV and text for the `data_formatter` MCP tool
(`serde_json` and `csv`). Output is the same as the earlier Python code:
`json.dumps(indent=2)` layout with non-ASCII escaped, `csv.DictWriter` CRLF
rows, and Python `str()` for text output. Big integers are kept exactly and
object keys keep their input order. Like the other extensions it is required:
without it the tool fails.

## Install

```bash
pip install ./rust_ext/data_format
```

## Functions

- `convert(data, input_format, output_format)`: formats are `json`, `csv`
  and `text` (anything unknown is text). Raises `ValueError` for input that
  does not parse or cannot be written as CSV.
- `parse_to_json(data, input_format)`: compact JSON of the parsed input. The
  tool uses it for YAML output, which stays with PyYAML so key sorting and
  quoting do not change.

## Test

```bash
cargo test
```
