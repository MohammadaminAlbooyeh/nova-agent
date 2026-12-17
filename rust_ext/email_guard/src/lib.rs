//! Python bindings for the email rules in `rules` and `body`.

mod body;
mod rules;

use std::collections::HashMap;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

fn flag(filters: &Bound<'_, PyDict>, key: &str, default: bool) -> PyResult<bool> {
    match filters.get_item(key)? {
        Some(v) if !v.is_none() => v.is_truthy(),
        _ => Ok(default),
    }
}

fn terms(filters: &Bound<'_, PyDict>, key: &str) -> PyResult<Vec<String>> {
    match filters.get_item(key)? {
        Some(v) if !v.is_none() => v.extract(),
        _ => Ok(vec![]),
    }
}

fn read_filters(filters: &Bound<'_, PyDict>) -> PyResult<rules::Filters> {
    Ok(rules::Filters {
        skip_ignored: flag(filters, "reply_skip_ignored", true)?,
        skip_automated: flag(filters, "reply_skip_automated", true)?,
        only_unread: flag(filters, "reply_only_unread", true)?,
        only_important: flag(filters, "reply_only_important", false)?,
        skip_already_replied: flag(filters, "reply_skip_already_replied", true)?,
        ignore_terms: terms(filters, "ignore_terms")?,
        important_terms: terms(filters, "important_terms")?,
        allowed_senders: terms(filters, "reply_allowed_senders")?,
    })
}

/// Why the agent must not reply to a message, or `None` if it may.
#[pyfunction]
fn reply_skip_reason(
    headers: HashMap<String, String>,
    labels: Vec<String>,
    last_sender_is_me: bool,
    filters: &Bound<'_, PyDict>,
) -> PyResult<Option<&'static str>> {
    let filters = read_filters(filters)?;
    Ok(rules::reply_skip_reason(&headers, &labels, last_sender_is_me, &filters))
}

/// True for bulk mail, mailing lists and auto-responders.
#[pyfunction]
fn is_automated(headers: HashMap<String, String>) -> bool {
    rules::is_automated(&headers)
}

/// True if any non-empty term occurs in `haystack`, ignoring case.
#[pyfunction]
fn matches_any(haystack: &str, terms: Vec<String>) -> bool {
    rules::matches_any(haystack, &terms)
}

fn collect(part: &Bound<'_, PyAny>, out: &mut Vec<body::Part>, depth: usize) -> PyResult<()> {
    let part = part
        .cast::<PyDict>()
        .map_err(|_| PyTypeError::new_err("message parts must be dicts"))?;
    if depth > 64 {
        return Ok(());
    }
    let mime: String = match part.get_item("mimeType")? {
        Some(v) if !v.is_none() => v.extract()?,
        _ => String::new(),
    };
    if let Some(data) = part
        .get_item("body")?
        .and_then(|b| b.cast_into::<PyDict>().ok())
        .and_then(|b| b.get_item("data").ok().flatten())
        .filter(|d| !d.is_none())
    {
        out.push(body::Part { mime, data: data.extract()? });
    }
    if let Some(subs) = part.get_item("parts")?.filter(|s| !s.is_none()) {
        for sub in subs.cast::<PyList>()?.iter() {
            collect(&sub, out, depth + 1)?;
        }
    }
    Ok(())
}

/// Plain text of a Gmail message (falls back to the text of its HTML).
#[pyfunction]
#[pyo3(signature = (message, limit=3000))]
fn extract_body(message: &Bound<'_, PyDict>, limit: usize) -> PyResult<String> {
    let mut parts = Vec::new();
    if let Some(payload) = message.get_item("payload")?.filter(|p| !p.is_none()) {
        collect(&payload, &mut parts, 0)?;
    }
    Ok(body::extract(&parts, limit))
}

/// Text of an HTML document, without scripts and styles.
#[pyfunction]
fn html_to_text(html: &str) -> String {
    body::html_to_text(html)
}

#[pymodule]
fn email_guard(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(reply_skip_reason, m)?)?;
    m.add_function(wrap_pyfunction!(is_automated, m)?)?;
    m.add_function(wrap_pyfunction!(matches_any, m)?)?;
    m.add_function(wrap_pyfunction!(extract_body, m)?)?;
    m.add_function(wrap_pyfunction!(html_to_text, m)?)
}
