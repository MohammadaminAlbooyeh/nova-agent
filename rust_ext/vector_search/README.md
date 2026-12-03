# vector_search (Rust extension)

Drop-in accelerator for the brute-force cosine-similarity fallback used by
`agent/memory/vector_store.py` when FAISS is not available (or as the only
backend for `InMemoryVectorStore`).

`agent/memory/vector_store.py` tries `import vector_search` and transparently
falls back to the original numpy implementation if the extension isn't built,
so building this is optional.

## Build

Requires Rust (https://rustup.rs) and `maturin`:

```bash
pip install maturin
cd rust_ext/vector_search
maturin develop --release
```

This installs the `vector_search` module into the currently active Python
environment (venv). Re-run `maturin develop --release` after any change to
`src/lib.rs`.

## What it does

`brute_force_search(query, ids, embeddings, top_k)` computes cosine similarity
between `query` and every vector in `embeddings` in parallel (via `rayon`,
using all CPU cores) and returns the top-k `(id, similarity)` pairs sorted
descending — functionally identical to the numpy loop it replaces, just not
bound by Python's GIL for the compute-heavy part.
