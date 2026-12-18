//! Python bindings for the on-disk search-result cache.

mod cache;

use std::path::PathBuf;

use pyo3::exceptions::PyOSError;
use pyo3::prelude::*;

/// The cache key for a query; identical to the previous Python implementation.
#[pyfunction]
fn cache_key(query: &str, num_results: u64) -> String {
    cache::cache_key(query, num_results)
}

/// A directory of cached results, one JSON file per key, expired by file age.
#[pyclass]
struct FileCache {
    inner: cache::FileCache,
}

#[pymethods]
impl FileCache {
    #[new]
    fn new(directory: PathBuf, ttl_seconds: u64) -> PyResult<Self> {
        let inner = cache::FileCache::new(&directory, ttl_seconds)
            .map_err(|e| PyOSError::new_err(e.to_string()))?;
        Ok(FileCache { inner })
    }
    fn has(&self, key: &str) -> bool {
        self.inner.has(key)
    }
    /// The cached JSON text, or `None` if missing or expired.
    fn get(&self, key: &str) -> Option<String> {
        self.inner.get(key)
    }
    fn put(&self, key: &str, json: &str) -> PyResult<()> {
        self.inner.put(key, json).map_err(|e| PyOSError::new_err(e.to_string()))
    }
    /// Removes every cached file; returns how many.
    fn clear(&self) -> PyResult<usize> {
        self.inner.clear().map_err(|e| PyOSError::new_err(e.to_string()))
    }
}

#[pymodule]
fn search_cache(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(cache_key, m)?)?;
    m.add_class::<FileCache>()
}
