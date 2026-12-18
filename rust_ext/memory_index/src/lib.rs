//! Python bindings for memory retrieval and embedding helpers.

mod consolidate;
mod embedding;
mod retrieval;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// Keys of the memories matching `query`, best first.
///
/// `strategy` is `keyword`, `recent_first` or `relevance_decay`; `entries` are
/// `(key, text, timestamp_seconds, access_count)`.
#[pyfunction]
#[pyo3(signature = (strategy, query, entries, now, limit=10))]
fn rank(
    strategy: &str,
    query: &str,
    entries: Vec<(String, String, f64, u64)>,
    now: f64,
    limit: usize,
) -> PyResult<Vec<String>> {
    let strategy = retrieval::Strategy::parse(strategy)
        .ok_or_else(|| PyValueError::new_err(format!("unknown strategy: {strategy}")))?;
    let entries: Vec<retrieval::Entry> = entries
        .into_iter()
        .map(|(key, text, timestamp, access_count)| retrieval::Entry { key, text, timestamp, access_count })
        .collect();
    Ok(retrieval::rank(strategy, query, &entries, now, limit))
}

/// Keys to delete so each distinct value keeps one memory. `entries` are
/// `(key, serialized_value, timestamp_seconds, access_count)`.
#[pyfunction]
fn duplicates(entries: Vec<(String, String, f64, u64)>) -> Vec<String> {
    consolidate::duplicates(
        entries
            .into_iter()
            .map(|(key, value, timestamp, access_count)| consolidate::DedupeEntry { key, value, timestamp, access_count })
            .collect(),
    )
}

/// The `overflow` keys to prune first. `entries` are
/// `(key, access_count, last_accessed_seconds)`.
#[pyfunction]
fn prune(entries: Vec<(String, u64, f64)>, overflow: usize) -> Vec<String> {
    consolidate::prune(entries, overflow)
}

/// Least-recently-used cache of embeddings.
#[pyclass]
struct EmbeddingCache {
    inner: embedding::Cache,
}

#[pymethods]
impl EmbeddingCache {
    #[new]
    #[pyo3(signature = (max_size=1000))]
    fn new(max_size: usize) -> Self {
        EmbeddingCache { inner: embedding::Cache::new(max_size) }
    }
    fn get(&mut self, text: &str) -> Option<Vec<f64>> {
        self.inner.get(text)
    }
    fn put(&mut self, text: String, embedding: Vec<f64>) {
        self.inner.put(text, embedding);
    }
    fn clear(&mut self) {
        self.inner.clear();
    }
    fn size(&self) -> usize {
        self.inner.len()
    }
    #[getter]
    fn max_size(&self) -> usize {
        self.inner.capacity()
    }
}

/// A deterministic pseudo-embedding that depends only on the text.
#[pyfunction]
fn stable_embedding(text: &str, dim: usize) -> Vec<f64> {
    embedding::stable_embedding(text, dim)
}

#[pymodule]
fn memory_index(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(rank, m)?)?;
    m.add_function(wrap_pyfunction!(stable_embedding, m)?)?;
    m.add_function(wrap_pyfunction!(duplicates, m)?)?;
    m.add_function(wrap_pyfunction!(prune, m)?)?;
    m.add_class::<EmbeddingCache>()
}
