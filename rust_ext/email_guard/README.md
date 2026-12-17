# email_guard (Rust extension)

The rules behind the `gmail_reply_candidates` and `gmail_reply` MCP tools: which
emails the agent may answer, and what text it is shown for them.

Like the other guards it is required: without it those tools fail instead of
replying without checking.

## Install

Requires Rust (https://rustup.rs). From the repository root:

```bash
pip install ./rust_ext/email_guard
```

## What it does

- `reply_skip_reason(headers, labels, last_sender_is_me, filters)` returns why a
  message must not be answered (ignore terms, bulk/list/auto-submitted mail,
  already read, not important, sender not allowed, thread already answered), or
  `None`.
- `extract_body(message, limit)` returns the plain text of a Gmail message. If it
  has no `text/plain` part, the `text/html` part is parsed with html5ever and its
  text is used. `script` and `style` content is dropped.
- `is_automated`, `matches_any` and `html_to_text` are the building blocks.

## Test

```bash
cargo test
```
