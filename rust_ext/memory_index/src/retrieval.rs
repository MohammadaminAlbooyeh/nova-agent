//! Ranking of stored memories for a text query.

/// What the ranking needs to know about one memory.
pub struct Entry {
    pub key: String,
    pub text: String,
    /// Seconds since the epoch.
    pub timestamp: f64,
    pub access_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Strategy {
    /// Most accessed first.
    Keyword,
    /// Newest first.
    RecentFirst,
    /// Access count, discounted by age.
    RelevanceDecay,
}

impl Strategy {
    pub fn parse(name: &str) -> Option<Strategy> {
        match name {
            "keyword" => Some(Strategy::Keyword),
            "recent_first" => Some(Strategy::RecentFirst),
            "relevance_decay" => Some(Strategy::RelevanceDecay),
            _ => None,
        }
    }
}

/// Keys of the memories whose key or text contains `query` (ignoring case),
/// best first, at most `limit`. Ties keep their original order.
pub fn rank(strategy: Strategy, query: &str, entries: &[Entry], now: f64, limit: usize) -> Vec<String> {
    let query = query.to_lowercase();
    let mut hits: Vec<(&Entry, f64)> = entries
        .iter()
        .filter(|e| e.key.to_lowercase().contains(&query) || e.text.to_lowercase().contains(&query))
        .map(|e| {
            let score = match strategy {
                Strategy::Keyword => e.access_count as f64,
                Strategy::RecentFirst => e.timestamp,
                Strategy::RelevanceDecay => {
                    let age_hours = (now - e.timestamp) / 3600.0;
                    e.access_count as f64 / (1.0 + age_hours / 24.0)
                }
            };
            (e, score)
        })
        .collect();
    hits.sort_by(|a, b| b.1.total_cmp(&a.1));
    hits.into_iter().take(limit).map(|(e, _)| e.key.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: &str, text: &str, timestamp: f64, access_count: u64) -> Entry {
        Entry { key: key.into(), text: text.into(), timestamp, access_count }
    }

    fn sample() -> Vec<Entry> {
        vec![
            entry("old_popular", "Rust notes", 0.0, 10),
            entry("new_quiet", "more RUST", 100_000.0, 1),
            entry("unrelated", "python", 100_000.0, 99),
            entry("rust_key", "x", 50_000.0, 1),
        ]
    }

    #[test]
    fn only_matching_memories_are_returned() {
        let keys = rank(Strategy::Keyword, "rust", &sample(), 100_000.0, 10);
        assert_eq!(keys, vec!["old_popular", "new_quiet", "rust_key"]);
    }

    #[test]
    fn recent_first_orders_by_time() {
        let keys = rank(Strategy::RecentFirst, "rust", &sample(), 100_000.0, 10);
        assert_eq!(keys, vec!["new_quiet", "rust_key", "old_popular"]);
    }

    #[test]
    fn decay_discounts_old_memories() {
        // 10 accesses 100000 s (~27.8 h) ago -> 10 / 2.157 = 4.6, beats 1 access.
        let keys = rank(Strategy::RelevanceDecay, "rust", &sample(), 100_000.0, 10);
        assert_eq!(keys[0], "old_popular");
        let keys = rank(Strategy::RelevanceDecay, "rust", &sample(), 100_000_000.0, 10);
        assert_eq!(keys[0], "old_popular");
        assert_eq!(keys.len(), 3);
    }

    #[test]
    fn limit_applies_and_empty_input_is_fine() {
        assert_eq!(rank(Strategy::Keyword, "rust", &sample(), 0.0, 1).len(), 1);
        assert!(rank(Strategy::Keyword, "rust", &[], 0.0, 10).is_empty());
    }
}
