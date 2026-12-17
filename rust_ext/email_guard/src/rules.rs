//! The rules that decide whether the agent may answer an email.
//!
//! Pure functions over data the caller already fetched, so they behave the
//! same when candidates are listed and when a reply is created.

use std::collections::HashMap;

/// The user's auto-reply settings. Missing keys take the defaults the UI shows.
#[derive(Debug, Clone)]
pub struct Filters {
    pub skip_ignored: bool,
    pub skip_automated: bool,
    pub only_unread: bool,
    pub only_important: bool,
    pub skip_already_replied: bool,
    pub ignore_terms: Vec<String>,
    pub important_terms: Vec<String>,
    pub allowed_senders: Vec<String>,
}

impl Default for Filters {
    fn default() -> Self {
        Filters {
            skip_ignored: true,
            skip_automated: true,
            only_unread: true,
            only_important: false,
            skip_already_replied: true,
            ignore_terms: vec![],
            important_terms: vec![],
            allowed_senders: vec![],
        }
    }
}

/// True if any non-empty term occurs in `haystack`, ignoring case.
pub fn matches_any(haystack: &str, terms: &[String]) -> bool {
    let haystack = haystack.to_lowercase();
    terms
        .iter()
        .filter(|t| !t.is_empty())
        .any(|t| haystack.contains(&t.to_lowercase()))
}

/// Bulk mail, mailing lists and auto-responders: replying is useless or harmful.
pub fn is_automated(headers: &HashMap<String, String>) -> bool {
    if headers.contains_key("List-Unsubscribe") || headers.contains_key("List-Id") {
        return true;
    }
    let precedence = headers
        .get("Precedence")
        .map(|v| v.to_lowercase())
        .unwrap_or_default();
    if matches!(precedence.as_str(), "bulk" | "list" | "junk") {
        return true;
    }
    let auto = headers
        .get("Auto-Submitted")
        .map(|v| v.to_lowercase())
        .unwrap_or_else(|| "no".into());
    auto != "no"
}

/// Why the agent must NOT reply to this message, or `None` if it may.
pub fn reply_skip_reason(
    headers: &HashMap<String, String>,
    labels: &[String],
    last_sender_is_me: bool,
    filters: &Filters,
) -> Option<&'static str> {
    let sender = headers.get("From").map(String::as_str).unwrap_or("");
    let subject = headers.get("Subject").map(String::as_str).unwrap_or("");
    let haystack = format!("{sender} {subject}");

    if filters.skip_ignored && matches_any(&haystack, &filters.ignore_terms) {
        return Some("matches an ignore term");
    }
    if filters.skip_automated && is_automated(headers) {
        return Some("automated or mailing-list mail");
    }
    if filters.only_unread && !labels.iter().any(|l| l == "UNREAD") {
        return Some("already read");
    }
    if filters.only_important && !matches_any(&haystack, &filters.important_terms) {
        return Some("not marked important");
    }
    if !filters.allowed_senders.is_empty() && !matches_any(sender, &filters.allowed_senders) {
        return Some("sender not in the allowed list");
    }
    if filters.skip_already_replied && last_sender_is_me {
        return Some("last message in the thread is already yours");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    fn unread() -> Vec<String> {
        vec!["UNREAD".into(), "INBOX".into()]
    }

    #[test]
    fn plain_unread_mail_is_allowed() {
        let h = headers(&[("From", "Alice <a@corp.com>"), ("Subject", "Hi")]);
        assert_eq!(reply_skip_reason(&h, &unread(), false, &Filters::default()), None);
    }

    #[test]
    fn automated_mail_is_skipped() {
        for extra in [
            ("List-Unsubscribe", "<mailto:x>"),
            ("List-Id", "list"),
            ("Precedence", "Bulk"),
            ("Auto-Submitted", "auto-replied"),
        ] {
            let h = headers(&[("From", "a@b.c"), extra]);
            assert_eq!(
                reply_skip_reason(&h, &unread(), false, &Filters::default()),
                Some("automated or mailing-list mail"),
                "{extra:?}"
            );
        }
        let h = headers(&[("Auto-Submitted", "No")]);
        assert!(!is_automated(&h));
    }

    #[test]
    fn ignore_terms_win_and_ignore_case() {
        let f = Filters { ignore_terms: vec!["NEWSLETTER".into(), "".into()], ..Filters::default() };
        let h = headers(&[("From", "a@b.c"), ("Subject", "Weekly newsletter")]);
        assert_eq!(reply_skip_reason(&h, &unread(), false, &f), Some("matches an ignore term"));
    }

    #[test]
    fn read_mail_unimportant_mail_and_unknown_senders() {
        let h = headers(&[("From", "boss@corp.com"), ("Subject", "Hi")]);
        assert_eq!(
            reply_skip_reason(&h, &["INBOX".into()], false, &Filters::default()),
            Some("already read")
        );
        let f = Filters { only_important: true, important_terms: vec!["urgent".into()], ..Filters::default() };
        assert_eq!(reply_skip_reason(&h, &unread(), false, &f), Some("not marked important"));
        let f = Filters { allowed_senders: vec!["@other.com".into()], ..Filters::default() };
        assert_eq!(reply_skip_reason(&h, &unread(), false, &f), Some("sender not in the allowed list"));
        assert_eq!(
            reply_skip_reason(&h, &unread(), true, &Filters::default()),
            Some("last message in the thread is already yours")
        );
    }

    #[test]
    fn switches_turn_rules_off() {
        let f = Filters { only_unread: false, skip_already_replied: false, ..Filters::default() };
        let h = headers(&[("From", "a@b.c")]);
        assert_eq!(reply_skip_reason(&h, &[], true, &f), None);
    }
}
