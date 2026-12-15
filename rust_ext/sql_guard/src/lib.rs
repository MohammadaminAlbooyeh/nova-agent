//! Python bindings for the SQL validator in `guard`.

mod guard;

use pyo3::prelude::*;

/// Why `sql` (a full statement) must be rejected, or `None` if it is allowed.
#[pyfunction]
fn query_rejection(sql: &str) -> Option<String> {
    guard::check_query(sql).err()
}

/// Why `condition` (a bare WHERE condition) must be rejected, or `None` if it is allowed.
#[pyfunction]
fn where_rejection(condition: &str) -> Option<String> {
    guard::check_where(condition).err()
}

#[pymodule]
fn sql_guard(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(query_rejection, m)?)?;
    m.add_function(wrap_pyfunction!(where_rejection, m)?)
}
