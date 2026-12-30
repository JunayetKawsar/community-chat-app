//! Session helpers: code names, avatars, cookie parsing.

use getrandom::getrandom;

const ADJECTIVES: &[&str] = &[
    "Swift", "Cool", "Silent", "Brave", "Happy", "Mystic", "Crimson", "Ocean",
    "Golden", "Wild", "Calm", "Neon", "Bright", "Quiet", "Bold", "Rusty",
];
const NOUNS: &[&str] = &[
    "Ninja", "Panda", "Tiger", "Falcon", "Ghost", "Wolf", "Dragon", "Eagle",
    "Knight", "Shadow", "Fox", "Bear", "Lion", "Cobra", "Hawk", "Puma",
];

fn rand_byte() -> u8 {
    let mut buf = [0u8; 1];
    let _ = getrandom(&mut buf);
    buf[0]
}

pub fn gen_code_name() -> String {
    let adj = ADJECTIVES[usize::from(rand_byte()) % ADJECTIVES.len()];
    let noun = NOUNS[usize::from(rand_byte()) % NOUNS.len()];
    let num = 10 + (usize::from(rand_byte()) % 90);
    format!("{}_{}_{}", adj, noun, num)
}

pub fn gen_avatar_seed() -> String {
    let mut buf = [0u8; 16];
    let _ = getrandom(&mut buf);
    hex::encode(buf)
}

pub fn gen_anon_id() -> String {
    let mut buf = [0u8; 16];
    let _ = getrandom(&mut buf);
    hex::encode(buf)
}

/// Pull `anon_id` out of a raw `Cookie:` header value.
pub fn cookie_anon_id(cookie_header: &str) -> Option<String> {
    cookie_header.split(';').find_map(|part| {
        let part = part.trim();
        part.strip_prefix("anon_id=")
            .filter(|v| !v.is_empty())
            .map(|v| v.to_string())
    })
}
