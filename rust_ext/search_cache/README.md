# search_cache (Rust extension)

The on-disk cache for web-search results (`FileSearchCache`). Rust computes the
cache key, checks expiry by file age, writes through a temporary file and
renames it (so a reader never sees half a file) and clears the directory. The
in-memory cache stays in Python because it holds Python objects.

Like the other extensions it is required: without it `FileSearchCache` fails.

## Install

```bash
pip install ./rust_ext/search_cache
```

## Functions

- `cache_key(query, num_results)`: md5 of `"{query}_{n}"`, lower-cased and
  trimmed; the same key as before, so existing cache files are still found.
- `FileCache(directory, ttl_seconds)`: `has(key)`, `get(key)` (JSON text or
  `None`), `put(key, json)`, `clear()`. Raises `OSError` on I/O errors.

## Test

```bash
cargo test
```
