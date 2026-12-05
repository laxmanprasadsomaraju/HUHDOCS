//! Document lifecycle state machine. The backend is the only authority on transitions.
//!
//! draft ─► awaiting_approval ─► approved ─► sent ─► viewed ─► partially_signed ─► completed
//!   │              │                │         │        │              │
//!   └──────────────┴──► (rejected → draft)    └────────┴──► declined / expired / voided
pub const STATES: &[&str] = &["draft","awaiting_approval","approved","sent","viewed","partially_signed","completed","declined","expired","voided"];

pub fn allowed(from: &str, to: &str) -> bool {
    matches!((from, to),
        ("draft", "awaiting_approval") | ("draft", "sent") | ("draft", "voided") |
        ("awaiting_approval", "approved") | ("awaiting_approval", "draft") | ("awaiting_approval", "voided") |
        ("approved", "sent") | ("approved", "draft") | ("approved", "voided") |
        ("sent", "viewed") | ("sent", "partially_signed") | ("sent", "completed") | ("sent", "declined") | ("sent", "expired") | ("sent", "voided") |
        ("viewed", "partially_signed") | ("viewed", "completed") | ("viewed", "declined") | ("viewed", "expired") | ("viewed", "voided") |
        ("partially_signed", "partially_signed") | ("partially_signed", "completed") | ("partially_signed", "declined") | ("partially_signed", "expired") | ("partially_signed", "voided") |
        ("declined", "draft") | ("expired", "draft")
    )
}

/// Content may be edited only before the document is frozen for signature.
pub fn editable(status: &str) -> bool { matches!(status, "draft") }
pub fn is_terminal(status: &str) -> bool { matches!(status, "completed" | "voided") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn happy_path() { for w in ["draft","awaiting_approval","approved","sent","viewed","partially_signed","completed"].windows(2) { assert!(allowed(w[0], w[1]), "{:?}", w); } }
    #[test] fn completed_is_final() { for s in STATES { assert!(!allowed("completed", s), "completed->{s}"); } }
    #[test] fn voided_is_final() { for s in STATES { assert!(!allowed("voided", s)); } }
    #[test] fn cannot_skip_to_completed_from_draft() { assert!(!allowed("draft", "completed")); assert!(!allowed("approved", "completed")); }
    #[test] fn cannot_unsend() { assert!(!allowed("sent", "draft")); assert!(!allowed("viewed", "draft")); }
    #[test] fn declined_can_be_revised() { assert!(allowed("declined", "draft")); assert!(allowed("expired", "draft")); }
    #[test] fn editable_only_draft() { assert!(editable("draft")); for s in &STATES[1..] { assert!(!editable(s)); } }
    #[test] fn unknown_state() { assert!(!allowed("draft", "bogus")); assert!(!allowed("bogus", "draft")); }
    #[test] fn exhaustive_count() { let n = STATES.iter().flat_map(|a| STATES.iter().map(move |b| (a, b))).filter(|(a, b)| allowed(a, b)).count(); assert_eq!(n, 27); }
}
