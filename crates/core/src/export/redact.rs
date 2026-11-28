//! Secret rules (port of the reference's `export/redact.py`): known secret formats,
//! secret-looking assignments, and long random-looking tokens. The secrets watcher
//! uses [`find`] to name what it saw; exports use the same tables to redact.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

/// (name, pattern, group to replace; 0 = the whole match).
pub static SECRET_RULES: LazyLock<Vec<(&'static str, Regex, usize)>> = LazyLock::new(|| {
    let rule =
        |name, pattern: &str, group| (name, Regex::new(pattern).expect("a valid pattern"), group);
    vec![
        rule(
            "private-key",
            r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?-----END [A-Z0-9 ]*PRIVATE KEY-----",
            0,
        ),
        rule("anthropic-key", r"\bsk-ant-[A-Za-z0-9_\-]{20,}", 0),
        rule(
            "openai-key",
            r"\bsk-(?:proj-|svcacct-)?[A-Za-z0-9_\-]{32,}",
            0,
        ),
        rule(
            "github-token",
            r"\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{40,})",
            0,
        ),
        rule("aws-access-key", r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b", 0),
        rule("slack-token", r"\bxox[abposr]-[A-Za-z0-9\-]{10,}", 0),
        rule("google-api-key", r"\bAIza[0-9A-Za-z_\-]{35}", 0),
        rule(
            "stripe-key",
            r"\b(?:sk|rk|pk)_(?:live|test)_[0-9A-Za-z]{16,}",
            0,
        ),
        rule(
            "jwt",
            r"\beyJ[A-Za-z0-9_\-]{8,}\.eyJ[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}",
            0,
        ),
        rule(
            "bearer-token",
            r"(?i)\b(?:authorization:\s*)?bearer\s+([A-Za-z0-9._~+/\-]{16,}=*)",
            1,
        ),
        rule(
            "url-password",
            r"\b[a-z][a-z0-9+.\-]*://[^\s/:@'\x22<>]+:([^\s/@'\x22<>]+)@",
            1,
        ),
        // KEY=value / KEY: value where the name says it is secret (.env files, configs)
        rule(
            "secret-assignment",
            r"(?im)^[ \t]*(?:export[ \t]+)?[A-Z0-9_]*(?:PASSWORD|PASSWD|SECRET|TOKEN|API_?KEY|PRIVATE_KEY|CREDENTIALS?)[A-Z0-9_]*[ \t]*[=:][ \t]*['\x22]?([^\s'\x22#]{4,})",
            1,
        ),
        // "password": "value" in JSON / dict output (also HTML-escaped quotes)
        rule(
            "secret-field",
            r#"(?i)(?:"|&quot;|')[a-z0-9_\-]*(?:password|passwd|secret|token|api_?key)[a-z0-9_\-]*(?:"|&quot;|')\s*:\s*(?:\\?"|&quot;|')([^"'&\\\s]{4,})"#,
            1,
        ),
    ]
});

static HEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-fA-F\-]+$").unwrap());

/// Characters of a token (the reference's `[A-Za-z0-9+_\-]`; "/" splits paths).
fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '_' | '-')
}

/// Long tokens: 32 or more token characters, then up to two "=", not touching other
/// token characters on either side.
pub fn tokens(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !token_char(c) {
            continue;
        }
        let mut end = start + c.len_utf8();
        while let Some(&(i, c)) = chars.peek().filter(|(_, c)| token_char(*c)) {
            end = i + c.len_utf8();
            chars.next();
        }
        if text[start..end].len() < 32 {
            continue;
        }
        let pads = text[end..]
            .bytes()
            .take(2)
            .take_while(|b| *b == b'=')
            .count();
        let mut k = pads;
        while k > 0 && text[end + k..].chars().next().is_some_and(token_char) {
            k -= 1;
        }
        out.push((start, end + k));
    }
    out
}

fn entropy(s: &str) -> f64 {
    let mut counts: HashMap<char, usize> = HashMap::new();
    for c in s.chars() {
        *counts.entry(c).or_default() += 1;
    }
    let n = s.chars().count() as f64;
    -counts
        .values()
        .map(|c| *c as f64 / n * (*c as f64 / n).log2())
        .sum::<f64>()
}

/// A long token that is probably a credential, not a hash, id, path or word: letters of
/// both cases and digits, high entropy, and not plain hex.
pub fn looks_random(token: &str) -> bool {
    let core = token.trim_end_matches('=');
    if core.len() < 32 || HEX.is_match(core) {
        return false;
    }
    if core.chars().filter(|c| matches!(c, '-' | '_')).count() > 3 {
        return false; // dash-separated words: paths, slugs, encoded folder names
    }
    let has = |f: fn(&char) -> bool| core.chars().any(|c| f(&c));
    has(char::is_ascii_lowercase)
        && has(char::is_ascii_uppercase)
        && has(char::is_ascii_digit)
        && entropy(core) >= 4.3
}

/// Where a secret is in a text, by rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretSpan {
    /// The rule that matched.
    pub rule: &'static str,
    /// Byte offset of the start.
    pub start: usize,
    /// Byte offset of the end.
    pub end: usize,
}

/// Where the secrets in `text` are. With `random_tokens`, also long random-looking
/// tokens (the `random-token` rule).
pub fn find(text: &str, random_tokens: bool) -> Vec<SecretSpan> {
    let mut out = Vec::new();
    for (name, pattern, group) in SECRET_RULES.iter() {
        for m in pattern.captures_iter(text) {
            if let Some(g) = m.get(*group) {
                out.push(SecretSpan {
                    rule: name,
                    start: g.start(),
                    end: g.end(),
                });
            }
        }
    }
    if random_tokens {
        let taken: Vec<(usize, usize)> = out.iter().map(|s| (s.start, s.end)).collect();
        for (a, b) in tokens(text) {
            let overlaps = taken
                .iter()
                .any(|(x, y)| (*x <= a && a < *y) || (*x < b && b <= *y));
            if looks_random(&text[a..b]) && !overlaps {
                out.push(SecretSpan {
                    rule: "random-token",
                    start: a,
                    end: b,
                });
            }
        }
    }
    out.sort_by_key(|s| s.start);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_rules_and_spans() {
        let gh = format!("ghp_{}", "Fake".repeat(9));
        let aws = format!("AKIA{}", "FAKE".repeat(4));
        let text = format!("x={gh} and {aws}");
        let spans: Vec<(&str, &str)> = find(&text, true)
            .iter()
            .map(|s| (s.rule, &text[s.start..s.end]))
            .collect();
        assert_eq!(
            spans,
            [
                ("github-token", gh.as_str()),
                ("aws-access-key", aws.as_str())
            ]
        );
        assert!(find("3f2a9c1d0e commit", true).is_empty());
    }

    #[test]
    fn random_tokens_but_not_hashes_or_paths() {
        let token = "aB3dE5fG7hJ9kL1mN3pQ5rS7tU9vW1xY3zA";
        assert_eq!(
            find(&format!("key {token} end"), true)[0].rule,
            "random-token"
        );
        assert!(find(&format!("key {token} end"), false).is_empty());
        assert!(find("0123456789abcdef0123456789abcdef01234567", true).is_empty());
        assert!(find("-Users-dev-Desktop-some-long-project-folder-name-x", true).is_empty());
        assert_eq!(tokens(&format!("{token}==")), [(0, token.len() + 2)]);
    }
}
