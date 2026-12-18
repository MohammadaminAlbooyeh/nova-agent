//! Python bindings for Fernet symmetric encryption.
//!
//! Tokens and keys are the same format as `cryptography.fernet.Fernet`, so
//! values encrypted by the Python implementation (such as stored OAuth
//! tokens) decrypt here and the other way round.

use pyo3::create_exception;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

create_exception!(fernet_crypto, InvalidToken, PyValueError, "The token is invalid, tampered with or was made with another key.");

#[pyclass]
struct Fernet {
    inner: fernet::Fernet,
}

#[pymethods]
impl Fernet {
    /// `key` is a url-safe base64 string of 32 bytes. Raises `ValueError`.
    #[new]
    fn new(key: &str) -> PyResult<Self> {
        let inner = fernet::Fernet::new(key)
            .ok_or_else(|| PyValueError::new_err("Fernet key must be 32 url-safe base64-encoded bytes."))?;
        Ok(Fernet { inner })
    }

    fn encrypt(&self, data: &[u8]) -> String {
        self.inner.encrypt(data)
    }

    /// Plaintext bytes. Raises `InvalidToken`.
    fn decrypt<'py>(&self, py: Python<'py>, token: &str) -> PyResult<Bound<'py, pyo3::types::PyBytes>> {
        let plain = self.inner.decrypt(token).map_err(|_| InvalidToken::new_err("invalid token"))?;
        Ok(pyo3::types::PyBytes::new(py, &plain))
    }
}

/// Encrypts with the first key and decrypts with any of them, so an
/// encryption key can be rotated without making stored tokens unreadable.
#[pyclass]
struct MultiFernet {
    keys: Vec<fernet::Fernet>,
}

#[pymethods]
impl MultiFernet {
    /// `keys`: newest first. Raises `ValueError` for no keys or a malformed key.
    #[new]
    fn new(keys: Vec<String>) -> PyResult<Self> {
        if keys.is_empty() {
            return Err(PyValueError::new_err("MultiFernet needs at least one key."));
        }
        let keys = keys
            .iter()
            .map(|k| {
                fernet::Fernet::new(k)
                    .ok_or_else(|| PyValueError::new_err("Fernet key must be 32 url-safe base64-encoded bytes."))
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(MultiFernet { keys })
    }

    fn encrypt(&self, data: &[u8]) -> String {
        self.keys[0].encrypt(data)
    }

    /// Plaintext bytes. Raises `InvalidToken` if no key opens the token.
    fn decrypt<'py>(&self, py: Python<'py>, token: &str) -> PyResult<Bound<'py, pyo3::types::PyBytes>> {
        for key in &self.keys {
            if let Ok(plain) = key.decrypt(token) {
                return Ok(pyo3::types::PyBytes::new(py, &plain));
            }
        }
        Err(InvalidToken::new_err("invalid token"))
    }

    /// Re-encrypts a token under the newest key.
    fn rotate(&self, token: &str) -> PyResult<String> {
        for key in &self.keys {
            if let Ok(plain) = key.decrypt(token) {
                return Ok(self.keys[0].encrypt(&plain));
            }
        }
        Err(InvalidToken::new_err("invalid token"))
    }
}

/// A new random key.
#[pyfunction]
fn generate_key() -> String {
    fernet::Fernet::generate_key()
}

#[pymodule]
fn fernet_crypto(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(generate_key, m)?)?;
    m.add_class::<Fernet>()?;
    m.add_class::<MultiFernet>()?;
    m.add("InvalidToken", m.py().get_type::<InvalidToken>())
}
