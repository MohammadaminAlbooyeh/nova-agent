# memory_index (Rust extension)

Helpers for the agent's long-term memory, next to `vector_search`.

## Install

Requires Rust (https://rustup.rs). From the repository root:

```bash
pip install ./rust_ext/memory_index
```

## Functions

- `rank(strategy, query, entries, now, limit)`: keys of the memories that match
  a query, best first. Strategies: `keyword` (most accessed), `recent_first`,
  `relevance_decay` (access count discounted by age).
- `duplicates(entries)`: keys to delete so each distinct value keeps one
  memory (the more-accessed one, the older on a tie).
- `prune(entries, overflow)`: the `overflow` keys to drop first (fewest
  accesses, then longest untouched). Together these are `LongTermMemory.consolidate`.
- `EmbeddingCache(max_size)`: least-recently-used cache of embeddings.
- `stable_embedding(text, dim)`: deterministic stand-in embedding used when no
  embedding model is available. It is seeded from SHA-256 of the text, so it is
  the same in every process; the old fallback used Python's `hash()`, which is
  randomised per process and made stored fallback vectors unusable after a
  restart. It carries no meaning beyond "same text, same vector".

## Test

```bash
cargo test
```
