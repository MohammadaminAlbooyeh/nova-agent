# doc_parse (Rust extension)

Extracts text from uploaded PDF and DOCX files, which are untrusted binary
input, for `POST /documents/upload` and the `file_reader` tool. It replaces
`pypdf` and `python-docx`. Like the other extensions it is required: without
it PDF and DOCX parsing fails.

## Install

Requires Rust (https://rustup.rs). From the repository root:

```bash
pip install ./rust_ext/doc_parse
```

## Functions

- `extract_pdf(content: bytes) -> str`: text of a PDF (`pdf-extract`).
- `extract_docx(content: bytes) -> str`: one paragraph per line, including
  table cells, tabs and line breaks. The zip entry is size-limited.

Both raise `ValueError` for a file that cannot be parsed. A parser panic on a
malformed PDF is caught and reported the same way.

## Test

```bash
cargo test
```
