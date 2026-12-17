//! Python bindings for HTML text extraction and search-result handling.

mod search;
mod text;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// Visible text of a page, cut to `limit` characters.
#[pyfunction]
#[pyo3(signature = (html, limit=3000))]
fn page_text(html: &str, limit: usize) -> String {
    text::page_text(html, limit)
}

/// Text of every element matching a CSS selector. Raises `ValueError` for a
/// selector that does not parse.
#[pyfunction]
fn select_text(html: &str, selector: &str) -> PyResult<Vec<String>> {
    text::select_text(html, selector).map_err(PyValueError::new_err)
}

/// `(url, title, snippet)` for each result on a Google results page.
#[pyfunction]
#[pyo3(signature = (html, max_results=10))]
fn parse_google(html: &str, max_results: usize) -> Vec<(String, String, String)> {
    search::parse_google(html, max_results)
        .into_iter()
        .map(|h| (h.url, h.title, h.snippet))
        .collect()
}

/// Indices of the results to keep so that each host + path appears once.
#[pyfunction]
fn dedupe_order(urls: Vec<String>) -> Vec<usize> {
    search::dedupe_order(&urls)
}

/// True for advertisements and links that are not http(s) pages.
#[pyfunction]
fn is_ad_or_invalid(url: &str) -> bool {
    search::is_ad_or_invalid(url)
}

/// Result indices ordered best first, from `(title, snippet, domain)` triples.
#[pyfunction]
fn rank_order(query: &str, items: Vec<(String, String, String)>) -> Vec<usize> {
    search::rank_order(query, &items)
}

#[pymodule]
fn html_parse(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(page_text, m)?)?;
    m.add_function(wrap_pyfunction!(select_text, m)?)?;
    m.add_function(wrap_pyfunction!(parse_google, m)?)?;
    m.add_function(wrap_pyfunction!(dedupe_order, m)?)?;
    m.add_function(wrap_pyfunction!(is_ad_or_invalid, m)?)?;
    m.add_function(wrap_pyfunction!(rank_order, m)?)
}
