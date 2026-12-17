# html_parse (Rust extension)

Parses HTML that comes from the web, which is untrusted input, for the
`web_scraper` and `web_search` MCP tools. It uses the html5ever parser through
the `scraper` crate. Like the other extensions it is required: without it those
tools fail.

## Install

Requires Rust (https://rustup.rs). From the repository root:

```bash
pip install ./rust_ext/html_parse
```

## Functions

- `page_text(html, limit)`: visible text of a page. `script`, `style`,
  `noscript`, `template` and `head` content is left out.
- `select_text(html, selector)`: text of each element matching a CSS selector;
  `ValueError` for a selector that does not parse.
- `parse_google(html, max_results)`: `(url, title, snippet)` for each result.
- `dedupe_order`, `is_ad_or_invalid`, `rank_order`: de-duplicate, drop
  advertisements and rank search results.

## Test

```bash
cargo test
```
