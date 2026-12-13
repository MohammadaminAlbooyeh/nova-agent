# nova_calculator (Rust extension)

The evaluator behind the `calculator` MCP tool. It replaces Python's `eval()`,
which could be escaped through object introspection even with empty
`__builtins__`. Only arithmetic is parsed, so no input can execute code.

Unlike `vector_search`, this extension is **required** by the calculator tool.
There is deliberately no `eval()` fallback.

## Install

Requires Rust (https://rustup.rs). From the repository root:

```bash
pip install ./rust_ext/calculator
```

Re-run it after changing the Rust sources. The Docker image builds it
automatically.

## Supported syntax

- Integers and floats, including exponent notation (`1e3`)
- `+ - * / // % **` and parentheses, with Python precedence
- `abs`, `round`, `min`, `max`, `sum`, `pow`, `int`, `float`
- Lists only as arguments to `min`, `max` and `sum`

## Differences from the previous `eval()` version

- Integers are limited to 128 bits; larger results are an error
- Input is limited to 1000 characters and 64 levels of nesting
- Comparisons, strings, variables and other Python syntax are rejected

## Test

```bash
cargo test
```
