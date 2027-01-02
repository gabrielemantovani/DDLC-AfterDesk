//! Private mode: what is taken out of a request before it leaves the computer, and what the
//! service is told not to do with the rest.
//!
//! The text itself can't be encrypted for the model, which has to read it to answer. On the
//! way there it is encrypted by HTTPS.

use serde_json::{Value, json};

/// The one model the user allows although its provider may train on free messages. Private
/// details are hidden from it all the same.
const ALLOWED: &str = "prime-intellect/intellect-4:free";

/// Prepares `payload` for `url`.
pub fn protect(url: &str, payload: &mut Value) {
    if url.starts_with("https://openrouter.ai/") {
        if payload["model"] != ALLOWED {
            payload["provider"]["data_collection"] = json!("deny");
        }
    } else if url.starts_with("https://api.openai.com/") {
        payload["store"] = false.into();
    }
    for key in ["input", "messages"] {
        if let Some(messages) = payload.get_mut(key).and_then(Value::as_array_mut) {
            messages.iter_mut().for_each(|message| hide_in(&mut message["content"]));
        }
    }
}

/// Hides private details in a message's content: text, or a list of parts. Pictures and
/// sound are left alone.
fn hide_in(content: &mut Value) {
    match content {
        Value::String(text) => *text = hide_private(text),
        Value::Array(parts) => {
            for part in parts {
                if let Some(text) = part.get_mut("text") {
                    hide_in(text);
                }
            }
        }
        _ => {}
    }
}

/// Replaces e-mail addresses, keys and passwords-like codes, card, account and phone numbers.
pub fn hide_private(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let at_start = !out.ends_with(|c: char| c.is_alphanumeric());
        if at_start && let Some((length, label)) = private_number(rest) {
            out.push_str(label);
            rest = &rest[length..];
            continue;
        }
        let in_word = |c: char| c.is_ascii_alphanumeric() || "@._%+-/=".contains(c);
        let length = rest.find(|c| !in_word(c)).unwrap_or(rest.len());
        if at_start && length > 0 {
            let word = &rest[..length];
            // A full stop belongs to the sentence.
            let core = word.trim_end_matches(['.', '-']);
            match private_word(core) {
                Some(label) => out.push_str(label),
                None => out.push_str(core),
            }
            out.push_str(&word[core.len()..]);
            rest = &rest[length..];
        } else {
            out.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    out
}

fn private_word(word: &str) -> Option<&'static str> {
    if let Some((name, host)) = word.split_once('@') {
        return (!name.is_empty() && host.contains('.')).then_some("[e-mail]");
    }
    const KEYS: [&str; 8] = ["sk-", "AIza", "gsk_", "ghp_", "github_pat_", "hf_", "AKIA", "eyJ"];
    let known = word.len() >= 16 && KEYS.iter().any(|start| word.starts_with(start));
    // Nothing anybody says is this long and mixes all three; links keep their slashes.
    let has = |test: fn(&char) -> bool| word.chars().any(|c| test(&c));
    let random = word.len() >= 24
        && !word.contains('/')
        && has(char::is_ascii_digit)
        && has(char::is_ascii_lowercase)
        && has(char::is_ascii_uppercase);
    (known || random).then_some("[key]")
}

/// A card, account or phone number at the start of `text`: its length and what to put there.
fn private_number(text: &str) -> Option<(usize, &'static str)> {
    let first = text.chars().next()?;
    let (mut code, mut length) = (String::new(), 0);
    let mut spaced = false;
    for (i, c) in text.char_indices() {
        let part = c.is_ascii_digit() || (c == '+' && i == 0);
        let letter = c.is_ascii_uppercase() && first.is_ascii_uppercase();
        if part || letter {
            code.push(c);
            length = i + c.len_utf8();
            spaced = false;
        } else if matches!(c, ' ' | '-') && !spaced && i > 0 {
            spaced = true; // one separator between groups
        } else {
            break;
        }
    }
    // The next word isn't part of it.
    if text[length..].starts_with(|c: char| c.is_alphanumeric()) {
        return None;
    }
    let digits = code.bytes().filter(u8::is_ascii_digit).count();
    if first == '+' {
        return (9..=15).contains(&digits).then_some((length, "[phone number]"));
    }
    if first.is_ascii_digit() {
        return ((13..=19).contains(&digits) && passes_luhn(&code)).then_some((length, "[card number]"));
    }
    let bytes = code.as_bytes();
    let account = (15..=34).contains(&bytes.len())
        && bytes[..2].iter().all(u8::is_ascii_uppercase)
        && bytes[2..4].iter().all(u8::is_ascii_digit)
        && digits >= 10;
    account.then_some((length, "[account number]"))
}

/// The check digit every payment card has.
fn passes_luhn(number: &str) -> bool {
    let sum: u32 = number
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let digit = u32::from(b - b'0');
            let doubled = digit * 2;
            if i % 2 == 0 { digit } else { doubled / 10 + doubled % 10 }
        })
        .sum();
    sum % 10 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_details_are_hidden() {
        for (text, hidden) in [
            ("Write to anna.b@example.com.", "Write to [e-mail]."),
            ("my card is 4111 1111 1111 1111, ok?", "my card is [card number], ok?"),
            ("4111111111111111", "[card number]"),
            ("IBAN IT60 X054 2811 1010 0000 0123 456 thanks", "IBAN [account number] thanks"),
            ("call +39 333 123 4567 later", "call [phone number] later"),
            ("key: sk-or-v1-0123456789abcdef0123", "key: [key]"),
            ("aB3dE5gH7jK9mN1pQ3sT5vW7", "[key]"),
        ] {
            assert_eq!(hide_private(text), hidden);
        }
    }

    #[test]
    fn everything_else_stays() {
        for text in [
            "[2026-12-22 15:36:00] Alex: \"Ciao, come stai? È tardi... 1984 was good.\"",
            "1234 5678 9012 3456 isn't a card",
            "I'm 21, born on 12-03-2004, and 1+1=2 @ home",
            "https://example.com/some/Very/Long/Path/With/Numbers/12345678",
            "{\"sayings\": [\"W-What?!\"], \"remember\": []}",
            "HELLO 2026 EVERYONE",
            "",
        ] {
            assert_eq!(hide_private(text), text);
        }
    }

    #[test]
    fn requests_ask_for_privacy_and_keep_pictures() {
        let picture = "data:image/jpeg;base64,4111111111111111";
        let mut payload = json!({ "input": [
            { "role": "system", "content": "a@b.it" },
            { "role": "user", "content": [
                { "type": "input_text", "text": "a@b.it" },
                { "type": "input_image", "image_url": picture },
            ] },
        ] });
        protect("https://openrouter.ai/api/v1/responses", &mut payload);
        assert_eq!(payload["provider"]["data_collection"], "deny");
        assert_eq!(payload["input"][0]["content"], "[e-mail]");
        assert_eq!(payload["input"][1]["content"][0]["text"], "[e-mail]");
        assert_eq!(payload["input"][1]["content"][1]["image_url"], picture);

        let mut allowed = json!({ "model": ALLOWED, "input": [{ "content": "a@b.it" }] });
        protect("https://openrouter.ai/api/v1/responses", &mut allowed);
        assert_eq!(allowed, json!({ "model": ALLOWED, "input": [{ "content": "[e-mail]" }] }));

        let mut payload = json!({ "messages": [{ "role": "user", "content": "hi" }] });
        protect("https://api.groq.com/openai/v1/chat/completions", &mut payload);
        assert_eq!(payload, json!({ "messages": [{ "role": "user", "content": "hi" }] }));
    }

}
