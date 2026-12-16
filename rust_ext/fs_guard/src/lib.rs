//! Python bindings for the workspace sandbox in `sandbox`.
//!
//! Every function takes the workspace root first. Escapes raise
//! `PermissionError`; other failures raise the usual `OSError` subclasses.

mod sandbox;

use pyo3::prelude::*;
use pyo3::types::PyBytes;
use sandbox::Workspace;

#[pyfunction]
fn read<'py>(py: Python<'py>, root: &str, path: &str) -> PyResult<Bound<'py, PyBytes>> {
    let data = Workspace::open(root)?.read(path)?;
    Ok(PyBytes::new(py, &data))
}

#[pyfunction]
fn write(root: &str, path: &str, data: &[u8], append: bool) -> PyResult<()> {
    Ok(Workspace::open(root)?.write(path, data, append)?)
}

#[pyfunction]
fn list_dir(root: &str, path: &str) -> PyResult<Vec<String>> {
    Ok(Workspace::open(root)?.list(path)?)
}

#[pyfunction]
fn copy(root: &str, source: &str, destination: &str) -> PyResult<()> {
    Ok(Workspace::open(root)?.copy(source, destination)?)
}

#[pyfunction]
fn rename(root: &str, source: &str, destination: &str) -> PyResult<()> {
    Ok(Workspace::open(root)?.rename(source, destination)?)
}

#[pyfunction]
fn remove(root: &str, path: &str) -> PyResult<()> {
    Ok(Workspace::open(root)?.remove(path)?)
}

#[pyfunction]
fn mkdir(root: &str, path: &str) -> PyResult<()> {
    Ok(Workspace::open(root)?.mkdir(path)?)
}

#[pymodule]
fn fs_guard(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(read, m)?)?;
    m.add_function(wrap_pyfunction!(write, m)?)?;
    m.add_function(wrap_pyfunction!(list_dir, m)?)?;
    m.add_function(wrap_pyfunction!(copy, m)?)?;
    m.add_function(wrap_pyfunction!(rename, m)?)?;
    m.add_function(wrap_pyfunction!(remove, m)?)?;
    m.add_function(wrap_pyfunction!(mkdir, m)?)
}
