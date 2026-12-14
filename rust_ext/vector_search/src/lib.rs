//! Python bindings for the vector index.

mod index;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

#[pyclass]
struct VectorIndex {
    inner: index::Index,
}

#[pymethods]
impl VectorIndex {
    #[new]
    fn new(dimension: usize) -> PyResult<Self> {
        let inner = index::Index::new(dimension).map_err(PyValueError::new_err)?;
        Ok(Self { inner })
    }

    fn upsert(&mut self, id: String, vector: Vec<f32>) -> PyResult<()> {
        self.inner.upsert(id, vector).map_err(PyValueError::new_err)
    }

    fn remove(&mut self, id: &str) -> bool {
        self.inner.remove(id)
    }

    fn clear(&mut self) {
        self.inner.clear();
    }

    /// Search with the GIL released.
    fn search(&self, py: Python<'_>, query: Vec<f32>, top_k: usize) -> PyResult<Vec<(String, f32)>> {
        py.detach(|| self.inner.search(query, top_k))
            .map_err(PyValueError::new_err)
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }

    fn __contains__(&self, id: &str) -> bool {
        self.inner.contains(id)
    }
}

#[pymodule]
fn vector_search(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<VectorIndex>()
}
