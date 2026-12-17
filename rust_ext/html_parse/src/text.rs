//! Text and element extraction from untrusted HTML.

use scraper::{ElementRef, Html, Node, Selector};

fn is_hidden(name: &str) -> bool {
    matches!(name, "script" | "style" | "noscript" | "template" | "head")
}

/// Visible text below `element`: trimmed text nodes joined by single spaces.
/// Content of `script`, `style` and similar elements is left out.
pub fn element_text(element: ElementRef<'_>) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for node in element.descendants() {
        let Node::Text(text) = node.value() else { continue };
        let hidden = node.ancestors().any(|a| {
            matches!(a.value(), Node::Element(e) if is_hidden(e.name()))
        });
        let text = text.trim();
        if !hidden && !text.is_empty() {
            parts.push(text);
        }
    }
    parts.join(" ")
}

/// Text of the whole page, cut to `limit` characters.
pub fn page_text(html: &str, limit: usize) -> String {
    let doc = Html::parse_document(html);
    let text = element_text(doc.root_element());
    text.chars().take(limit).collect()
}

/// Text of every element matching a CSS selector, in document order.
pub fn select_text(html: &str, selector: &str) -> Result<Vec<String>, String> {
    let selector = Selector::parse(selector).map_err(|e| format!("invalid selector: {e}"))?;
    let doc = Html::parse_document(html);
    Ok(doc.select(&selector).map(element_text).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "<html><head><title>T</title></head><body>\
        <h1> Title </h1><p class=a>one <b>two</b></p><p class=a>three</p>\
        <script>evil()</script><style>p{}</style></body></html>";

    #[test]
    fn page_text_skips_scripts_and_head() {
        assert_eq!(page_text(PAGE, 100), "Title one two three");
        assert_eq!(page_text(PAGE, 5), "Title");
    }

    #[test]
    fn select_text_returns_each_match() {
        assert_eq!(select_text(PAGE, "p.a").unwrap(), vec!["one two", "three"]);
        assert!(select_text(PAGE, "h2").unwrap().is_empty());
    }

    #[test]
    fn bad_selector_is_an_error() {
        assert!(select_text(PAGE, "p[").is_err());
    }

    #[test]
    fn broken_html_does_not_panic() {
        assert_eq!(page_text("<p>unclosed <b>bold", 100), "unclosed bold");
        assert_eq!(page_text("", 100), "");
    }
}
