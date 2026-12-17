//! Plain text of a Gmail message, from its MIME parts.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use scraper::{Html, Node};

/// One MIME leaf: its type and base64url-encoded data.
pub struct Part {
    pub mime: String,
    pub data: String,
}

fn decode(data: &str) -> String {
    let data = data.trim_end_matches('=');
    match URL_SAFE_NO_PAD.decode(data) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => String::new(),
    }
}

/// Text of an HTML document. `script` and `style` content is dropped and
/// every other text node is separated by a space.
pub fn html_to_text(html: &str) -> String {
    let doc = Html::parse_document(html);
    let mut out = String::new();
    for node in doc.tree.nodes() {
        let Node::Text(text) = node.value() else { continue };
        let hidden = node.ancestors().any(|a| {
            matches!(a.value(), Node::Element(e) if matches!(e.name(), "script" | "style" | "head"))
        });
        if !hidden {
            out.push_str(text);
            out.push(' ');
        }
    }
    out
}

/// Collapse runs of three or more newlines into one blank line.
fn squeeze_blank_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut newlines = 0;
    for c in text.chars() {
        if c == '\n' {
            newlines += 1;
            if newlines <= 2 {
                out.push(c);
            }
        } else {
            newlines = 0;
            out.push(c);
        }
    }
    out
}

/// The text of a message: `text/plain` parts if there are any, otherwise the
/// `text/html` parts with their markup removed. Cut to `limit` characters.
pub fn extract(parts: &[Part], limit: usize) -> String {
    let plain: Vec<String> = parts
        .iter()
        .filter(|p| p.mime == "text/plain")
        .map(|p| decode(&p.data))
        .collect();
    let text = if !plain.is_empty() {
        plain.join("\n")
    } else {
        let html: Vec<String> = parts
            .iter()
            .filter(|p| p.mime == "text/html")
            .map(|p| decode(&p.data))
            .collect();
        html_to_text(&html.join("\n"))
    };
    let text = squeeze_blank_lines(&text);
    let text = text.trim();
    if text.chars().count() <= limit {
        text.to_string()
    } else {
        let cut: String = text.chars().take(limit).collect();
        format!("{cut}... [truncated]")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(mime: &str, text: &str) -> Part {
        Part { mime: mime.into(), data: base64::engine::general_purpose::URL_SAFE.encode(text) }
    }

    #[test]
    fn prefers_plain_text() {
        let parts = [part("text/html", "<p>html</p>"), part("text/plain", "plain")];
        assert_eq!(extract(&parts, 100), "plain");
    }

    #[test]
    fn falls_back_to_html_without_scripts() {
        let parts = [part(
            "text/html",
            "<html><head><title>t</title><style>p{}</style></head><body><p>Hello</p><script>evil()</script><b>world</b></body></html>",
        )];
        let text = extract(&parts, 100);
        assert!(text.contains("Hello") && text.contains("world"), "{text}");
        assert!(!text.contains("evil") && !text.contains("p{}") && !text.contains('<'), "{text}");
    }

    #[test]
    fn truncates_and_squeezes() {
        assert_eq!(extract(&[part("text/plain", "a\n\n\n\n\nb")], 100), "a\n\nb");
        assert_eq!(extract(&[part("text/plain", "abcdef")], 3), "abc... [truncated]");
    }

    #[test]
    fn bad_data_is_empty() {
        assert_eq!(extract(&[Part { mime: "text/plain".into(), data: "!!!".into() }], 10), "");
    }
}
