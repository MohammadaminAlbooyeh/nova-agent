//! A directory of cached search results, one JSON file per query.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use md5::{Digest, Md5};

/// Same key as the original Python cache: md5 of `"{query}_{n}"`, lower-cased
/// and trimmed, so existing cache files are still found.
pub fn cache_key(query: &str, num_results: u64) -> String {
    let text = format!("{query}_{num_results}").to_lowercase();
    let mut hasher = Md5::new();
    hasher.update(text.trim().as_bytes());
    hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub struct FileCache {
    dir: PathBuf,
    ttl: Duration,
}

impl FileCache {
    pub fn new(dir: &Path, ttl_seconds: u64) -> std::io::Result<Self> {
        fs::create_dir_all(dir)?;
        Ok(FileCache { dir: dir.to_path_buf(), ttl: Duration::from_secs(ttl_seconds) })
    }

    fn path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.json"))
    }

    fn fresh(&self, path: &Path, now: SystemTime) -> bool {
        let Ok(modified) = fs::metadata(path).and_then(|m| m.modified()) else {
            return false;
        };
        // A file from the future (clock change) counts as fresh, not as an error.
        now.duration_since(modified).map(|age| age < self.ttl).unwrap_or(true)
    }

    pub fn has(&self, key: &str) -> bool {
        self.fresh(&self.path(key), SystemTime::now())
    }

    /// The cached JSON text, or `None` if it is missing or older than the TTL.
    pub fn get(&self, key: &str) -> Option<String> {
        let path = self.path(key);
        if !self.fresh(&path, SystemTime::now()) {
            return None;
        }
        fs::read_to_string(path).ok()
    }

    /// Writes through a temporary file so a reader never sees half a file.
    pub fn put(&self, key: &str, json: &str) -> std::io::Result<()> {
        let tmp = self.dir.join(format!("{key}.json.tmp"));
        let mut file = fs::File::create(&tmp)?;
        file.write_all(json.as_bytes())?;
        file.sync_all()?;
        fs::rename(&tmp, self.path(key))
    }

    pub fn clear(&self) -> std::io::Result<usize> {
        let mut removed = 0;
        for entry in fs::read_dir(&self.dir)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "json") {
                fs::remove_file(&path)?;
                removed += 1;
            }
        }
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("search_cache_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn key_matches_the_python_formula() {
        // hashlib.md5(b"rust_5").hexdigest()
        assert_eq!(cache_key("rust", 5), "cbb522413f90c30b540ca17f38c2170e");
        assert_eq!(cache_key("  Rust", 5), cache_key("rust", 5));
    }

    #[test]
    fn put_get_and_clear() {
        let dir = temp_dir("roundtrip");
        let cache = FileCache::new(&dir, 3600).unwrap();
        assert!(!cache.has("k"));
        cache.put("k", "{\"a\":1}").unwrap();
        assert!(cache.has("k"));
        assert_eq!(cache.get("k").unwrap(), "{\"a\":1}");
        assert_eq!(cache.clear().unwrap(), 1);
        assert!(cache.get("k").is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn expired_entries_are_misses() {
        let dir = temp_dir("expired");
        let cache = FileCache::new(&dir, 0).unwrap();
        cache.put("k", "{}").unwrap();
        assert!(!cache.has("k"));
        assert!(cache.get("k").is_none());
        fs::remove_dir_all(dir).unwrap();
    }
}
