//! Choosing which stored memories to drop: exact duplicates first, then the
//! least valuable ones when the store is over its limit.

use std::collections::HashMap;

/// `(key, serialized_value, timestamp_seconds, access_count)`.
pub struct DedupeEntry {
    pub key: String,
    pub value: String,
    pub timestamp: f64,
    pub access_count: u64,
}

/// Keys to remove so that each distinct value keeps one entry. Entries are
/// visited oldest first; of two duplicates the more-accessed one is kept, and
/// the earlier one on a tie.
pub fn duplicates(mut entries: Vec<DedupeEntry>) -> Vec<String> {
    entries.sort_by(|a, b| a.timestamp.total_cmp(&b.timestamp)); // stable
    let mut kept: HashMap<String, (String, u64)> = HashMap::new(); // value -> (key, access_count)
    let mut remove = Vec::new();
    for e in entries {
        match kept.get_mut(&e.value) {
            None => {
                kept.insert(e.value, (e.key, e.access_count));
            }
            Some((kept_key, kept_count)) => {
                if e.access_count > *kept_count {
                    remove.push(std::mem::replace(kept_key, e.key));
                    *kept_count = e.access_count;
                } else {
                    remove.push(e.key);
                }
            }
        }
    }
    remove
}

/// `(key, access_count, last_accessed_seconds)`.
pub type PruneEntry = (String, u64, f64);

/// The `overflow` least valuable keys: fewest accesses, then longest untouched.
pub fn prune(mut entries: Vec<PruneEntry>, overflow: usize) -> Vec<String> {
    entries.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2))); // stable
    entries.into_iter().take(overflow).map(|e| e.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(key: &str, value: &str, ts: f64, n: u64) -> DedupeEntry {
        DedupeEntry { key: key.into(), value: value.into(), timestamp: ts, access_count: n }
    }

    #[test]
    fn the_older_duplicate_is_kept_on_a_tie() {
        let out = duplicates(vec![d("new", "v", 2.0, 0), d("old", "v", 1.0, 0), d("other", "w", 3.0, 0)]);
        assert_eq!(out, vec!["new"]);
    }

    #[test]
    fn the_more_accessed_duplicate_wins() {
        let out = duplicates(vec![d("old", "v", 1.0, 0), d("new", "v", 2.0, 5)]);
        assert_eq!(out, vec!["old"]);
    }

    #[test]
    fn three_way_duplicates_keep_the_best() {
        let out = duplicates(vec![d("a", "v", 1.0, 1), d("b", "v", 2.0, 4), d("c", "v", 3.0, 2)]);
        assert_eq!(out, vec!["a", "c"]);
    }

    #[test]
    fn prune_drops_rarely_used_then_stalest() {
        let entries = vec![("hot".into(), 9, 1.0), ("stale".into(), 0, 1.0), ("fresh".into(), 0, 5.0)];
        assert_eq!(prune(entries, 2), vec!["stale", "fresh"]);
    }

    #[test]
    fn prune_overflow_larger_than_store() {
        assert_eq!(prune(vec![("a".into(), 0, 0.0)], 5), vec!["a"]);
    }
}
