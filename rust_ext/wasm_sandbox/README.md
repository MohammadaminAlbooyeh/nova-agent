# wasm_sandbox (Rust extension)

Runs the code given to the `code_executor` MCP tool in CPython compiled to
WebAssembly, hosted by `wasmtime`.

## Install

Requires Rust (https://rustup.rs). From the repository root:

```bash
pip install ./rust_ext/wasm_sandbox
python scripts/fetch_python_wasi.py
```

The second command downloads a pinned, checksum-verified build from
[brettcannon/cpython-wasi-build](https://github.com/brettcannon/cpython-wasi-build)
into `runtime/python-wasi`. Set `MCP_PYTHON_WASI_DIR` to use another directory.
The Docker image does both steps.

## What the code can and cannot do

- It can import the Python standard library (mounted read-only).
- It has no network, no host files, no host environment variables and cannot
  start processes. Third-party packages are not available.
- Limits: 30 seconds by default (60 at most), 256 MB of linear memory, 64 KB
  each for stdout and stderr.

If the extension or the interpreter is missing, the tool returns an error. It
never runs code on the host.

The first call after startup compiles the interpreter and takes a few seconds.
