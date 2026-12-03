use pyo3::prelude::*;
use rayon::prelude::*;

fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    let mut dot = 0.0f32;
    let mut norm_a = 0.0f32;
    let mut norm_b = 0.0f32;
    for i in 0..a.len().min(b.len()) {
        dot += a[i] * b[i];
        norm_a += a[i] * a[i];
        norm_b += b[i] * b[i];
    }
    dot / (norm_a.sqrt() * norm_b.sqrt() + 1e-8)
}

/// Brute-force cosine-similarity search over a set of (id, embedding) pairs.
/// Returns the top_k (id, similarity) pairs sorted by similarity descending.
#[pyfunction]
fn brute_force_search(
    query: Vec<f32>,
    ids: Vec<String>,
    embeddings: Vec<Vec<f32>>,
    top_k: usize,
) -> PyResult<Vec<(String, f32)>> {
    if ids.len() != embeddings.len() {
        return Err(pyo3::exceptions::PyValueError::new_err(
            "ids and embeddings must have the same length",
        ));
    }

    let mut scored: Vec<(String, f32)> = ids
        .into_par_iter()
        .zip(embeddings.into_par_iter())
        .filter(|(_, emb)| !emb.is_empty())
        .map(|(id, emb)| (id, cosine_similarity(&query, &emb)))
        .collect();

    scored.sort_unstable_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(top_k);
    Ok(scored)
}

#[pymodule]
fn vector_search(_py: Python, m: &PyModule) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(brute_force_search, m)?)?;
    Ok(())
}
