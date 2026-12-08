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
        // KEY=value / KEY: value where the name says it is secret (.env files, configs),
        // also on a diff's added or removed line (review STO-18). The name in upper case,
        // as an environment variable is: in any case, a declaration in code (`tokens:
        // bool,`) read as a secret whose value was its type (owner's note 8; lower-case
        // `key: value` is secret-field's and the random-token rule's)
        rule(
            "secret-assignment",
            r"(?m)^[ \t]*(?:[+\-][ \t]*)?(?:export[ \t]+)?[A-Z0-9_]*(?:PASSWORD|PASSWD|SECRET|TOKEN|API_?KEY|PRIVATE_KEY|CREDENTIALS?)[A-Z0-9_]*[ \t]*[=:][ \t]*['\x22]?([^\s'\x22#]{4,})",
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

/// Words a rule's match must contain. These two rules start with a case-insensitive
/// `\b` the regex engine cannot search fast; the literal check skips most texts first.
static PREFILTER: LazyLock<HashMap<&'static str, Regex>> = LazyLock::new(|| {
    HashMap::from([
        ("bearer-token", Regex::new(r"(?i)bearer").unwrap()),
        (
            "secret-assignment",
            Regex::new(r"(?i)password|passwd|secret|token|api_?key|private_key|credential")
                .unwrap(),
        ),
    ])
});

/// Whether `rule` can match `text` at all.
fn may_match(rule: &str, text: &str) -> bool {
    PREFILTER.get(rule).is_none_or(|p| p.is_match(text))
}

static HEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-fA-F\-]+$").unwrap());

/// Characters of a token (the reference's `[A-Za-z0-9+_\-]`; "/" splits paths).
fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '_' | '-')
}

/// Long tokens: 32 or more token characters, then up to two "=", not touching other
/// token characters on either side.
pub fn tokens(text: &str) -> Vec<(usize, usize)> {
    // Token characters are ASCII, so bytes give the same offsets as characters, faster
    static TABLE: LazyLock<[bool; 256]> =
        LazyLock::new(|| std::array::from_fn(|b| token_char(b as u8 as char)));
    let bytes = text.as_bytes();
    let is_token = |i: usize| i < bytes.len() && TABLE[bytes[i] as usize];
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if !is_token(i) {
            i += 1;
            continue;
        }
        let start = i;
        while is_token(i) {
            i += 1;
        }
        let end = i;
        if end - start < 32 {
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
        if !may_match(name, text) {
            continue;
        }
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
        // Byte offsets stay right next to multi-byte characters
        let text = format!("é{token}ü");
        assert_eq!(tokens(&text), [(2, 2 + token.len())]);
    }

    #[test]
    fn a_declaration_in_code_is_no_secret_assignment() {
        // owner's note 8: the name was matched in any case, so a parameter `tokens: bool,`
        // read as a TOKEN whose value was its type; a name now looks like an environment
        // variable (upper case, digits, `_`), as in .env files
        for code in [
            "        tokens: bool,\n",
            "    password: String,\n",
            "  token: string;\n",
            "    api_key: Option<String>,\n",
            "fn scan(secret: &str) {}\n",
        ] {
            assert!(
                find(code, false).is_empty(),
                "{code:?}: {:?}",
                find(code, false)
            );
        }
        for line in [
            "API_TOKEN=abc123\n",
            "export DB_PASSWORD=\"hunter22\"\n",
            "SECRET_KEY: s3cr3t\n",
            "-API_KEY=old1\n",
        ] {
            let hits = find(line, false);
            assert_eq!(
                hits.iter().map(|h| h.rule).collect::<Vec<_>>(),
                ["secret-assignment"],
                "{line:?}"
            );
        }
    }

    #[test]
    fn the_prefilters_keep_every_match() {
        let bearer = "Authorization: BEARER abcdefghijklmnopqrstuvwxyz";
        assert_eq!(find(bearer, false)[0].rule, "bearer-token");
        assert_eq!(
            find("export API_KEY=hunter22\n", false)[0].rule,
            "secret-assignment"
        );
        assert_eq!(
            find("DB_CREDENTIALS: abcd", false)[0].rule,
            "secret-assignment"
        );
    }

    #[test]
    fn an_assignment_on_a_diff_line_is_found() {
        // review STO-18: a removed or added line of a rendered diff starts with - or +
        let diff =
            "@@ -1,2 +1 @@\n-API_KEY=s3cretpass7\n+ export SMTP_PASSWORD=hunter22\n DEBUG=1\n";
        let found: Vec<&str> = find(diff, false)
            .iter()
            .map(|s| &diff[s.start..s.end])
            .collect();
        assert_eq!(found, ["s3cretpass7", "hunter22"]);
        // a flag is not a diff line
        assert!(find("--api_key=s3cretpass7\n", false).is_empty());
    }
}

/// What `redact` replaced: (rule, line, a masked preview).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    /// Each replacement.
    pub hits: Vec<(String, usize, String)>,
}

impl Report {
    fn add(&mut self, rule: &str, text: &str, start: usize, secret: &str) {
        let line = text[..start.min(text.len())].matches('\n').count() + 1;
        let preview = if secret.chars().count() > 8 {
            secret.chars().take(4).collect::<String>() + "…"
        } else {
            "…".into()
        };
        self.hits.push((rule.to_string(), line, preview));
    }

    /// The report written next to a redacted export; it never repeats a secret.
    pub fn summary(&self) -> String {
        if self.hits.is_empty() {
            return "ccboard --redact: nothing replaced.\n".into();
        }
        let mut counts: Vec<(String, usize)> = Vec::new();
        for (rule, _, _) in &self.hits {
            match counts.iter_mut().find(|(r, _)| r == rule) {
                Some((_, n)) => *n += 1,
                None => counts.push((rule.clone(), 1)),
            }
        }
        counts.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let mut out = vec![
            "ccboard --redact report (secrets are not repeated here)".to_string(),
            String::new(),
        ];
        out.extend(counts.iter().map(|(rule, n)| format!("{n:5}  {rule}")));
        out.extend([
            String::new(),
            "line   rule                 starts with".to_string(),
        ]);
        // line 0: replaced in the log's text before rendering (review STO-4)
        out.extend(self.hits.iter().map(|(rule, line, preview)| {
            let line = if *line == 0 {
                "log".to_string()
            } else {
                line.to_string()
            };
            format!("{line:<6} {rule:<20} {preview}")
        }));
        out.join("\n") + "\n"
    }
}

/// Who and where the export was made, to anonymize.
#[derive(Debug, Clone, Default)]
pub struct Identity {
    /// The home folder.
    pub home: String,
    /// The user name.
    pub user: String,
    /// The host name (first part).
    pub host: String,
}

impl Identity {
    /// This machine's home, user and host.
    pub fn of_this_machine() -> Self {
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_default();
        let user = home.rsplit(['/', '\\']).next().unwrap_or("").to_string();
        let host = std::process::Command::new("hostname")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        let host = host.split('.').next().unwrap_or("").to_string();
        Self { home, user, host }
    }
}

static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}\b").unwrap());

fn alnum_at(text: &str, i: usize, before: bool) -> bool {
    let c = if before {
        text[..i].chars().next_back()
    } else {
        text[i..].chars().next()
    };
    c.is_some_and(|c| c.is_ascii_alphanumeric())
}

/// Replace every match of `pattern` whose neighbours pass `ok` with `with`.
fn replace_checked(
    text: &str,
    pattern: &Regex,
    with: &dyn Fn(&regex::Captures) -> String,
    ok: &dyn Fn(&str, usize, usize) -> bool,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for c in pattern.captures_iter(text) {
        let m = c.get(0).unwrap();
        if !ok(text, m.start(), m.end()) {
            continue;
        }
        out.push_str(&text[last..m.start()]);
        out.push_str(&with(&c));
        last = m.end();
    }
    out.push_str(&text[last..]);
    out
}

/// Secrets replaced by `[REDACTED:<rule>]`, random-looking tokens by
/// `[REDACTED:token?]`, and the home path, user, host and e-mail addresses anonymized.
/// It cannot promise to catch everything: review the export and the report.
pub fn redact(text: &str, who: &Identity, report: &mut Report) -> String {
    anonymize(redact_secrets(text, report), who)
}

/// Every string in a JSON value with its secrets replaced, as [`redact_secrets`] does;
/// keys stay. Each replacement is reported with line 0: found in the log, before
/// rendering (review STO-4).
pub fn redact_value(value: &mut serde_json::Value, report: &mut Report) {
    use serde_json::Value;
    match value {
        Value::String(s) => {
            if let Some(clean) = redact_in_log(s, report) {
                *s = clean;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| redact_value(v, report)),
        Value::Object(map) => map.values_mut().for_each(|v| redact_value(v, report)),
        _ => {}
    }
}

/// A text read from the log with its secrets replaced, as [`redact_secrets`] does, or
/// `None` when it holds none; each replacement is reported with line 0 (found in the
/// log, before rendering).
pub fn redact_in_log(text: &str, report: &mut Report) -> Option<String> {
    let mut found = Report::default();
    let clean = redact_secrets(text, &mut found);
    if found.hits.is_empty() {
        return None;
    }
    report
        .hits
        .extend(found.hits.into_iter().map(|(rule, _, p)| (rule, 0, p)));
    Some(clean)
}

/// Secrets replaced by `[REDACTED:<rule>]` and random-looking tokens by
/// `[REDACTED:token?]`; nothing anonymized.
pub fn redact_secrets(text: &str, report: &mut Report) -> String {
    let mut text = text.to_string();
    for (name, pattern, group) in SECRET_RULES.iter() {
        if !may_match(name, &text) {
            continue;
        }
        let source = text.clone();
        text = pattern
            .replace_all(&source, |c: &regex::Captures| {
                let whole = c.get(0).unwrap();
                let Some(secret) = c
                    .get(*group)
                    .filter(|s| !s.as_str().starts_with("[REDACTED"))
                else {
                    return whole.as_str().to_string();
                };
                report.add(name, &source, secret.start(), secret.as_str());
                let (a, b) = (secret.start() - whole.start(), secret.end() - whole.start());
                let w = whole.as_str();
                format!("{}[REDACTED:{name}]{}", &w[..a], &w[b..])
            })
            .into_owned();
    }
    let source = text.clone();
    let mut out = String::new();
    let mut last = 0;
    for (a, b) in tokens(&source) {
        if !looks_random(&source[a..b]) {
            continue;
        }
        report.add("random-token", &source, a, &source[a..b]);
        out.push_str(&source[last..a]);
        out.push_str("[REDACTED:token?]");
        last = b;
    }
    out.push_str(&source[last..]);
    out
}

fn anonymize(mut text: String, who: &Identity) -> String {
    if !who.home.is_empty() && who.home != "/" {
        text = text.replace(&who.home, "~");
        let encoded: String = who
            .home
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        text = text.replace(&format!("{encoded}-"), "-~-"); // Claude Code's folder names
    }
    text = EMAIL.replace_all(&text, "[email]").into_owned();
    if who.host.len() >= 5 {
        let host = Regex::new(&format!(r"\b{}\b", regex::escape(&who.host))).unwrap();
        text = host.replace_all(&text, "[host]").into_owned();
    }
    if who.user.is_empty() {
        return text;
    }
    // short user names ("max", "dev") would scrub ordinary words: only where they are
    // clearly a user name; longer ones anywhere as a whole word
    let u = regex::escape(&who.user);
    let in_path = Regex::new(&format!(r"(?i)(/(?:Users|home)/){u}")).unwrap();
    text = replace_checked(
        &text,
        &in_path,
        &|c| format!("{}[user]", &c[1]),
        &|t, _, end| !alnum_at(t, end, false),
    );
    let at = Regex::new(&format!(r"(?i){u}@")).unwrap();
    text = replace_checked(&text, &at, &|_| "[user]@".into(), &|t, start, _| {
        !alnum_at(t, start, true)
    });
    if who.user.len() >= 5 {
        let word = Regex::new(&format!(r"(?i){u}")).unwrap();
        text = replace_checked(&text, &word, &|_| "[user]".into(), &|t, start, end| {
            !alnum_at(t, start, true) && !alnum_at(t, end, false)
        });
    }
    text
}
