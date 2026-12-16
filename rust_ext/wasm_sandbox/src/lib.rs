//! Python bindings for the WebAssembly sandbox in `sandbox`.

mod sandbox;

use std::path::PathBuf;
use std::time::Duration;

use pyo3::exceptions::{PyRuntimeError, PyTimeoutError};
use pyo3::prelude::*;

/// Run `code` and return `(exit_code, stdout, stderr)`.
///
/// Raises `TimeoutError` when the time limit is hit and `RuntimeError` when the
/// guest crashes or the runtime cannot be loaded. Blocks, with the GIL released.
#[pyfunction]
fn run(
    py: Python<'_>,
    runtime_dir: PathBuf,
    code: &str,
    timeout_secs: u64,
    memory_bytes: usize,
    output_bytes: usize,
) -> PyResult<(i32, String, String)> {
    let limits = sandbox::Limits {
        timeout: Duration::from_secs(timeout_secs),
        memory_bytes,
        output_bytes,
    };
    match py.detach(|| sandbox::run(&runtime_dir, code, limits)) {
        Ok(outcome) => Ok((
            outcome.exit_code,
            String::from_utf8_lossy(&outcome.stdout).into_owned(),
            String::from_utf8_lossy(&outcome.stderr).into_owned(),
        )),
        Err(sandbox::Error::Timeout) => Err(PyTimeoutError::new_err("time limit exceeded")),
        Err(sandbox::Error::Failed(reason)) => Err(PyRuntimeError::new_err(reason)),
    }
}

#[pymodule]
fn wasm_sandbox(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(run, m)?)
}
