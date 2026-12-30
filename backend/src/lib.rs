//! Shared library for community_chat_backend
//! Pure functions that can be unit-tested without a running server.

/// Validate that a code name is acceptable (no PII, sane length).
pub fn validate_code_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("code name is empty");
    }
    if name.len() > 20 {
        return Err("code name too long (max 20 chars)");
    }
    if contains_pii(name) {
        return Err("code name contains PII");
    }
    Ok(())
}

/// Check if text contains personally identifiable information patterns.
pub fn contains_pii(text: &str) -> bool {
    let lower = text.to_lowercase();

    // BD phone (01XXXXXXXXX or 8801XXXXXXXXX)
    if lower.contains("01") || lower.contains("8801") {
        let digits: String = lower.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.len() >= 10 {
            return true;
        }
    }
    // email
    if lower.contains('@') {
        return true;
    }
    // social handles
    for pat in [
        "facebook", "instagram", "telegram", "whatsapp", "snapchat", "discord",
        "t.me", "ig ", "fb ",
    ] {
        if lower.contains(pat) {
            return true;
        }
    }
    false
}

/// Compute message expiry (30-minute TTL).
pub fn message_expiry_seconds() -> i64 {
    1800
}

/// Validate a community key.
pub fn validate_community(c: &str) -> bool {
    matches!(c, "gamers" | "anime" | "students" | "doctors" | "teachers" | "general")
}

/// Validate message text length.
pub fn validate_message_text(text: &str) -> bool {
    !text.is_empty() && text.len() <= 500
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_code_names() {
        assert!(validate_code_name("Mystic_Wolf_42").is_ok());
        assert!(validate_code_name("Cool_Tiger_10").is_ok());
    }

    #[test]
    fn rejects_pii_in_code_name() {
        assert!(validate_code_name("has@email.com").is_err());
        assert!(validate_code_name("01812345678").is_err());
        assert!(validate_code_name("my_fb_handle").is_err());
    }

    #[test]
    fn rejects_empty_and_long() {
        assert!(validate_code_name("").is_err());
        assert!(validate_code_name("ThisNameIsWayTooLongOver20Chars").is_err());
    }

    #[test]
    fn community_validation() {
        assert!(validate_community("gamers"));
        assert!(validate_community("anime"));
        assert!(!validate_community("unknown"));
        assert!(!validate_community(""));
    }

    #[test]
    fn message_text_rules() {
        assert!(validate_message_text("hello"));
        assert!(!validate_message_text(""));
        assert!(!validate_message_text(&"a".repeat(501)));
        assert!(validate_message_text(&"a".repeat(500)));
    }

    #[test]
    fn ttl_is_30_minutes() {
        assert_eq!(message_expiry_seconds(), 1800);
    }

    #[test]
    fn pii_detection() {
        assert!(contains_pii("Call me 01812345678"));
        assert!(contains_pii("email me at foo@bar.com"));
        assert!(contains_pii("my instagram: @user"));
        assert!(!contains_pii("hello there"));
    }
}
