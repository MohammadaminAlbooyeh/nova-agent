//! Python bindings for extracting text from uploaded documents.

mod docx;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// Text of a PDF. Raises `ValueError` if the file cannot be parsed.
#[pyfunction]
fn extract_pdf(py: Python<'_>, content: &Bound<'_, PyBytes>) -> PyResult<String> {
    let bytes = content.as_bytes().to_vec();
    // pdf-extract can panic on malformed files; report those as errors.
    py.detach(move || {
        std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&bytes))
            .map_err(|_| "could not parse the PDF".to_string())?
            .map_err(|e| format!("could not parse the PDF: {e}"))
    })
    .map_err(PyValueError::new_err)
}

/// Text of a .docx file, one paragraph per line. Raises `ValueError` if the
/// file is not a valid .docx.
#[pyfunction]
fn extract_docx(py: Python<'_>, content: &Bound<'_, PyBytes>) -> PyResult<String> {
    let bytes = content.as_bytes().to_vec();
    py.detach(move || docx::extract(&bytes)).map_err(PyValueError::new_err)
}

#[pymodule]
fn doc_parse(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(extract_pdf, m)?)?;
    m.add_function(wrap_pyfunction!(extract_docx, m)?)
}
