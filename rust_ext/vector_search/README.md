# vector_search (Rust extension)

Exact cosine-similarity index used by the vector stores in
`agent/memory/vector_store.py`. The extension is required to run the agent.

## Build

Requires Rust (https://rustup.rs):

```bash
pip install ./rust_ext/vector_search
```

Re-run the command after any change under `src/`.

## Test

```bash
cargo test --manifest-path rust_ext/vector_search/Cargo.toml
pytest tests/unit/test_vector_store.py
```

## API

```python
index = vector_search.VectorIndex(dimension=384)
index.upsert("id", vector)        # insert or replace
index.search(query, top_k=5)      # [(id, similarity), ...], best first
index.remove("id")                # True if it existed
index.clear()
len(index), "id" in index
```

Vectors are normalized on insert and kept in Rust, so a search only converts
the query. Searching runs in parallel (`rayon`) with the GIL released.
Vectors with the wrong dimension or non-finite values raise `ValueError`.

## Benchmark

```bash
python scripts/benchmark_vector_search.py
```
