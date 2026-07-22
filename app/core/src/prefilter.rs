//! On-device pre-filter. Pure, rule-based, NO model call.
//!
//! Purpose (workflow-1 §4): keep the paid cloud call count low. Most inbox
//! volume never reaches the extraction endpoint. This runs entirely locally.
//!
//! It also produces the *redacted snippet* that is the only body text allowed
//! to leave the device — never the full email.

/// A minimal view of an email the pre-filter needs. The app builds this from
/// the Gmail message; the full body is never carried past this point.
pub struct EmailPreview<'a> {
    pub sender: &'a str, // e.g. "billing@spotify.com"
    pub subject: &'a str,
    /// Plain-text body. Used only locally to cut a snippet; never sent whole.
    pub body: &'a str,
}

/// Sender local-parts that typically front billing/receipt mail.
const SENDER_HINTS: &[&str] = &[
    "billing", "noreply", "no-reply", "receipts", "receipt", "invoice",
    "payments", "payment", "subscriptions", "account",
];

/// Known payment processors / billing domains (extend as real data comes in).
const PROCESSOR_DOMAINS: &[&str] = &[
    "stripe.com", "paypal.com", "braintree", "chargebee.com", "recurly.com",
    "paddle.com", "apple.com", "google.com",
];

/// Subject keywords that indicate a recurring charge / renewal.
const SUBJECT_KEYWORDS: &[&str] = &[
    "renewal", "renew", "receipt", "subscription", "payment confirmation",
    "payment received", "your invoice", "trial ending", "trial will end",
    "auto-renew", "membership", "billed", "was charged", "recurring",
];

/// Result of the local pass. When `passed` is false, no cloud call is made.
pub struct PrefilterResult {
    pub passed: bool,
    /// Redacted, bounded snippet safe to send. Empty when not passed.
    pub snippet: String,
}

/// Max chars of body we ever put on the wire.
const SNIPPET_MAX: usize = 400;

pub fn evaluate(email: &EmailPreview) -> PrefilterResult {
    let sender = email.sender.to_lowercase();
    let subject = email.subject.to_lowercase();

    let sender_match = SENDER_HINTS.iter().any(|h| sender.contains(h))
        || PROCESSOR_DOMAINS.iter().any(|d| sender.contains(d));
    let subject_match = SUBJECT_KEYWORDS.iter().any(|k| subject.contains(k));

    // Pass if either signal fires. Subject is the stronger signal; sender alone
    // (a billing@ address) is enough to warrant a look, since many receipts
    // have unhelpful subjects.
    let passed = sender_match || subject_match;

    let snippet = if passed {
        redact_snippet(email.body)
    } else {
        String::new()
    };

    PrefilterResult { passed, snippet }
}

/// Build the minimal snippet: the window around the first money-like token,
/// bounded to SNIPPET_MAX. Falls back to a bounded head of the body.
fn redact_snippet(body: &str) -> String {
    let bytes = body.as_bytes();
    if let Some(pos) = find_money_index(body) {
        let start = pos.saturating_sub(120);
        let end = (pos + 280).min(bytes.len());
        // snap to char boundaries
        let start = floor_char_boundary(body, start);
        let end = floor_char_boundary(body, end);
        return body[start..end].trim().to_string();
    }
    let end = floor_char_boundary(body, SNIPPET_MAX.min(bytes.len()));
    body[..end].trim().to_string()
}

/// Index of the first '$', '€', '£', or the word-ish "USD"/"EUR" occurrence.
fn find_money_index(body: &str) -> Option<usize> {
    let symbols = ['$', '€', '£'];
    if let Some(i) = body.find(|c| symbols.contains(&c)) {
        return Some(i);
    }
    let lower = body.to_lowercase();
    ["usd", "eur", "gbp", "inr"]
        .iter()
        .filter_map(|code| lower.find(code))
        .min()
}

fn floor_char_boundary(s: &str, mut i: usize) -> usize {
    if i >= s.len() {
        return s.len();
    }
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn billing_sender_passes() {
        let e = EmailPreview {
            sender: "billing@spotify.com",
            subject: "Thanks!",
            body: "Your card was charged $11.99 for Spotify Premium.",
        };
        let r = evaluate(&e);
        assert!(r.passed);
        assert!(r.snippet.contains("11.99"));
    }

    #[test]
    fn renewal_subject_passes() {
        let e = EmailPreview {
            sender: "hello@adobe.com",
            subject: "Your subscription renewal",
            body: "Adobe Creative Cloud renews soon at $54.99/mo.",
        };
        assert!(evaluate(&e).passed);
    }

    #[test]
    fn ordinary_mail_is_filtered_out() {
        let e = EmailPreview {
            sender: "friend@gmail.com",
            subject: "lunch tomorrow?",
            body: "wanna grab food around noon",
        };
        let r = evaluate(&e);
        assert!(!r.passed);
        assert!(r.snippet.is_empty());
    }

    #[test]
    fn snippet_is_bounded() {
        let long = "x".repeat(5000);
        let e = EmailPreview {
            sender: "receipts@store.com",
            subject: "receipt",
            body: &long,
        };
        let r = evaluate(&e);
        assert!(r.passed);
        assert!(r.snippet.len() <= 400);
    }

    #[test]
    fn snippet_centers_on_amount() {
        let body = format!("{}You were charged $9.99 this month.{}", "a".repeat(300), "b".repeat(300));
        let e = EmailPreview { sender: "billing@x.com", subject: "receipt", body: &body };
        let r = evaluate(&e);
        assert!(r.snippet.contains("9.99"));
        assert!(r.snippet.len() <= 400);
    }
}
