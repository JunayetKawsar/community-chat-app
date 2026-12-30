//! Shared, pure helpers for the chat app.
//! Kept free of I/O so they can be unit-tested in CI.

/// Validate a code name: non-empty, ≤20 chars, no PII.
pub fn validate_code_name(name: &str) -> Result<(), &'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("code name is empty");
    }
    if trimmed.chars().count() > 20 {
        return Err("code name too long (max 20 chars)");
    }
    if contains_pii(trimmed) {
        return Err("code name contains PII");
    }
    Ok(())
}

/// Detect phone numbers, e-mails and social handles in free text.
pub fn contains_pii(text: &str) -> bool {
    let lower = text.to_lowercase();

    // BD phone: needs 10+ digits and a BD prefix to avoid matching "42".
    let digits: String = lower.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 10 && (lower.contains("01") || lower.contains("880")) {
        return true;
    }

    if lower.contains('@') {
        return true;
    }

    for pat in [
        "facebook",
        "instagram",
        "telegram",
        "whatsapp",
        "snapchat",
        "discord",
        "t.me",
        "ig ",
        "fb ",
    ] {
        if lower.contains(pat) {
            return true;
        }
    }

    false
}

/// Per-message lifetime in seconds (30 minutes).
pub fn message_expiry_seconds() -> i64 {
    1800
}

/// Allowed community keys.
pub fn validate_community(c: &str) -> bool {
    matches!(
        c,
        "gamers" | "anime" | "students" | "doctors" | "teachers" | "general"
    )
}

/// Message body rules: non-empty, ≤500 bytes.
pub fn validate_message_text(text: &str) -> bool {
    !text.is_empty() && text.len() <= 500
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_generated_style_names() {
        assert!(validate_code_name("Mystic_Wolf_42").is_ok());
        assert!(validate_code_name("Cool_Tiger_10").is_ok());
        // Numeric suffix alone is not PII.
        assert!(validate_code_name("Neon_Fox_99").is_ok());
    }

    #[test]
    fn rejects_pii_in_names() {
        assert!(validate_code_name("has@email.com").is_err());
        assert!(validate_code_name("01812345678").is_err());
        assert!(validate_code_name("my_fb_handle").is_err());
    }

    #[test]
    fn rejects_empty_and_overlong_names() {
        assert!(validate_code_name("").is_err());
        assert!(validate_code_name("   ").is_err());
        assert!(validate_code_name("ThisNameIsWayTooLongOver20Chars").is_err());
    }

    #[test]
    fn communities_are_whitelisted() {
        for c in ["gamers", "anime", "students", "doctors", "teachers", "general"] {
            assert!(validate_community(c), "{} should be valid", c);
        }
        assert!(!validate_community("unknown"));
        assert!(!validate_community(""));
        assert!(!validate_community("Gamers"));
    }

    #[test]
    fn message_length_rules() {
        assert!(validate_message_text("hello"));
        assert!(!validate_message_text(""));
        assert!(validate_message_text(&"a".repeat(500)));
        assert!(!validate_message_text(&"a".repeat(501)));
    }

    #[test]
    fn ttl_is_thirty_minutes() {
        assert_eq!(message_expiry_seconds(), 1800);
    }

    #[test]
    fn pii_patterns() {
        assert!(contains_pii("Call me 01812345678"));
        assert!(contains_pii("mail me at foo@bar.com"));
        assert!(contains_pii("my instagram: @user"));
        assert!(!contains_pii("hello there"));
        assert!(!contains_pii("I play Valorant at night"));
    }
}
