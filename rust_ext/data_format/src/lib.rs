//! Python bindings for converting data between JSON, CSV and text.

mod formats;
mod pyrepr;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// Converts `data` from `input_format` (`json`, `csv`, anything else is text)
/// to `output_format` (`json`, `csv`, anything else is text). Raises
/// `ValueError` for input that does not parse or cannot be written as CSV.
#[pyfunction]
fn convert(data: &str, input_format: &str, output_format: &str) -> PyResult<String> {
    formats::convert(data, input_format, output_format).map_err(PyValueError::new_err)
}

/// `data` parsed from `input_format` and written back as compact JSON, for
/// callers that need another output format (for example YAML).
#[pyfunction]
fn parse_to_json(data: &str, input_format: &str) -> PyResult<String> {
    let value = formats::parse(data, input_format).map_err(PyValueError::new_err)?;
    serde_json::to_string(&value).map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pymodule]
fn data_format(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(convert, m)?)?;
    m.add_function(wrap_pyfunction!(parse_to_json, m)?)
}
