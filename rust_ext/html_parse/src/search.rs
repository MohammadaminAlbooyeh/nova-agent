//! Parsing and ranking of web search results.

use std::collections::HashSet;

use url_key::host_and_path;
use scraper::{Html, Selector};

use crate::text::element_text;

/// One search hit as found on the page.
#[derive(Debug, PartialEq)]
pub struct Hit {
    pub url: String,
    pub title: String,
    pub snippet: String,
}

/// Results of a Google results page: `div.g` blocks with a link and a heading.
pub fn parse_google(html: &str, max: usize) -> Vec<Hit> {
    let doc = Html::parse_document(html);
    let block = Selector::parse("div.g").unwrap();
    let link = Selector::parse("a[href]").unwrap();
    let title = Selector::parse("h3").unwrap();
    let snippet = Selector::parse("span.st").unwrap();

    let mut hits = Vec::new();
    for container in doc.select(&block).take(max) {
        let (Some(a), Some(h)) = (container.select(&link).next(), container.select(&title).next())
        else {
            continue;
        };
        hits.push(Hit {
            url: a.value().attr("href").unwrap_or_default().to_string(),
            title: element_text(h),
            snippet: container.select(&snippet).next().map(element_text).unwrap_or_default(),
        });
    }
    hits
}

/// Indices of the first result for every distinct host + path.
pub fn dedupe_order(urls: &[String]) -> Vec<usize> {
    let mut seen = HashSet::new();
    let mut keep = Vec::new();
    for (i, url) in urls.iter().enumerate() {
        if seen.insert(host_and_path(url)) {
            keep.push(i);
        }
    }
    keep
}

/// Whether a result is an advertisement or not a web page.
pub fn is_ad_or_invalid(url: &str) -> bool {
    let lower = url.to_lowercase();
    let web = lower.starts_with("http://") || lower.starts_with("https://");
    !web || lower.contains("/aclk?") || lower.contains("googleadservices.com")
        || lower.contains("doubleclick.net")
}

fn words(text: &str) -> HashSet<String> {
    text.to_lowercase().split_whitespace().map(str::to_string).collect()
}

/// Result indices, best match first: title words count double, snippet words
/// once, and a few reference sites get a point. Ties keep their order.
pub fn rank_order(query: &str, items: &[(String, String, String)]) -> Vec<usize> {
    let query = words(query);
    let score = |(title, snippet, domain): &(String, String, String)| -> usize {
        let mut s = query.intersection(&words(title)).count() * 2;
        s += query.intersection(&words(snippet)).count();
        if matches!(domain.as_str(), "wikipedia.org" | "github.com" | "stackoverflow.com") {
            s += 1;
        }
        s
    };
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(score(&items[i])));
    order
}

mod url_key {
    /// `host/path` of a URL, the key two results are compared by.
    pub fn host_and_path(url: &str) -> String {
        let rest = url.split_once("://").map_or(url, |(_, r)| r);
        let rest = rest.split(['?', '#']).next().unwrap_or("");
        rest.to_lowercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_result_blocks() {
        let html = r#"<div class="g"><a href="https://a.com/x"><h3>A title</h3></a>
            <span class="st">About A</span></div>
            <div class="g"><span>no link</span></div>
            <div class="g"><a href="https://b.com"><h3>B</h3></a></div>"#;
        assert_eq!(
            parse_google(html, 10),
            vec![
                Hit { url: "https://a.com/x".into(), title: "A title".into(), snippet: "About A".into() },
                Hit { url: "https://b.com".into(), title: "B".into(), snippet: "".into() },
            ]
        );
        assert_eq!(parse_google(html, 1).len(), 1);
        assert!(parse_google("", 10).is_empty());
    }

    #[test]
    fn dedupe_ignores_scheme_query_and_case() {
        let urls: Vec<String> = ["https://A.com/p?x=1", "http://a.com/p", "https://a.com/q"]
            .map(String::from).to_vec();
        assert_eq!(dedupe_order(&urls), vec![0, 2]);
    }

    #[test]
    fn ads_are_recognised() {
        assert!(is_ad_or_invalid("/url?q=x"));
        assert!(is_ad_or_invalid("https://www.google.com/aclk?sa=l"));
        assert!(!is_ad_or_invalid("https://example.com/a"));
    }

    #[test]
    fn ranking_prefers_title_matches_and_is_stable() {
        let items = vec![
            ("other".to_string(), "rust guide".to_string(), "x.com".to_string()),
            ("Rust guide".to_string(), "".to_string(), "x.com".to_string()),
            ("none".to_string(), "none".to_string(), "x.com".to_string()),
            ("none2".to_string(), "none".to_string(), "x.com".to_string()),
        ];
        assert_eq!(rank_order("rust guide", &items), vec![1, 0, 2, 3]);
    }
}
