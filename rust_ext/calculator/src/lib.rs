//! Python bindings for the safe arithmetic evaluator in `eval`.

mod eval;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::IntoPyObjectExt;

/// Evaluate an arithmetic expression and return a Python `int` or `float`.
/// Raises `ValueError` for anything that is not plain arithmetic.
#[pyfunction]
fn evaluate(py: Python<'_>, expression: &str) -> PyResult<Py<PyAny>> {
    match eval::evaluate(expression).map_err(PyValueError::new_err)? {
        eval::Number::Int(i) => i.into_py_any(py),
        eval::Number::Float(f) => f.into_py_any(py),
    }
}

#[pymodule]
fn nova_calculator(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(evaluate, m)?)
}
