//! Embedding helpers: a least-recently-used cache and a stand-in embedding.

use std::num::NonZeroUsize;

use lru::LruCache;
use sha2::{Digest, Sha256};

/// Cache of embeddings by text, evicting the least recently used.
pub struct Cache {
    inner: LruCache<String, Vec<f64>>,
}

impl Cache {
    pub fn new(max_size: usize) -> Cache {
        Cache { inner: LruCache::new(NonZeroUsize::new(max_size.max(1)).unwrap()) }
    }
    pub fn get(&mut self, text: &str) -> Option<Vec<f64>> {
        self.inner.get(text).cloned()
    }
    pub fn put(&mut self, text: String, embedding: Vec<f64>) {
        self.inner.put(text, embedding);
    }
    pub fn clear(&mut self) {
        self.inner.clear();
    }
    pub fn len(&self) -> usize {
        self.inner.len()
    }
    pub fn capacity(&self) -> usize {
        self.inner.cap().get()
    }
}

struct XorShift(u64);

impl XorShift {
    fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        // 53 random bits, never exactly zero
        ((self.0 >> 11) as f64 + 1.0) / ((1u64 << 53) as f64 + 1.0)
    }
}

/// A deterministic pseudo-embedding of `dim` normally distributed values.
///
/// It depends only on the text (via SHA-256), unlike Python's `hash()`, which
/// differs between processes. It carries no meaning: identical texts get
/// identical vectors, nothing more.
pub fn stable_embedding(text: &str, dim: usize) -> Vec<f64> {
    let digest = Sha256::digest(text.as_bytes());
    let seed = u64::from_le_bytes(digest[..8].try_into().unwrap()) | 1;
    let mut rng = XorShift(seed);
    (0..dim)
        .map(|_| {
            let (u, v) = (rng.next_f64(), rng.next_f64());
            (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_evicts_least_recently_used() {
        let mut c = Cache::new(2);
        c.put("a".into(), vec![1.0]);
        c.put("b".into(), vec![2.0]);
        assert_eq!(c.get("a"), Some(vec![1.0])); // a is now newest
        c.put("c".into(), vec![3.0]); // evicts b
        assert_eq!(c.get("b"), None);
        assert_eq!(c.get("a"), Some(vec![1.0]));
        assert_eq!(c.len(), 2);
        c.clear();
        assert_eq!(c.len(), 0);
    }

    #[test]
    fn stable_embedding_is_deterministic_and_spread() {
        let a = stable_embedding("hello", 384);
        assert_eq!(a, stable_embedding("hello", 384));
        assert_ne!(a, stable_embedding("hellp", 384));
        assert_eq!(a.len(), 384);
        let mean = a.iter().sum::<f64>() / 384.0;
        assert!(mean.abs() < 0.3, "{mean}");
        assert!(a.iter().all(|x| x.is_finite()));
    }
}
