//! Python bindings for the guarded HTTP client in `client`.

mod address;
mod client;

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

type Reply<'py> = (u16, Vec<(String, String)>, Bound<'py, PyBytes>);

/// Send one request and return `(status, headers, body)`.
///
/// Raises `ValueError` for a request that is rejected up front and
/// `RuntimeError` for one that fails, including a host name that resolves to a
/// non-public address. Blocks, with the GIL released.
#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn request<'py>(
    py: Python<'py>,
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<Vec<u8>>,
    timeout_secs: u64,
    max_bytes: u64,
    allow_private: bool,
) -> PyResult<Reply<'py>> {
    let request = client::Request {
        method,
        url,
        headers,
        body,
        timeout_secs,
        max_bytes,
        allow_private,
    };
    match py.detach(|| client::send(request)) {
        Ok(r) => Ok((r.status, r.headers, PyBytes::new(py, &r.body))),
        Err(client::Error::Rejected(reason)) => Err(PyValueError::new_err(reason)),
        Err(client::Error::Failed(reason)) => Err(PyRuntimeError::new_err(reason)),
    }
}

/// Whether the host of `url` is in `allowed_domains` or a subdomain of one.
///
/// Uses the URL parser of the HTTP client, so a policy check and the request
/// it allows cannot disagree about the host.
#[pyfunction]
fn host_allowed(url: &str, allowed_domains: Vec<String>) -> bool {
    address::host_allowed(url, &allowed_domains)
}

#[pymodule]
fn web_guard(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(request, m)?)?;
    m.add_function(wrap_pyfunction!(host_allowed, m)?)
}
