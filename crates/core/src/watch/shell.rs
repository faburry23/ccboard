//! A shell-line tokenizer that behaves like Python's `shlex.shlex(posix=True,
//! punctuation_chars=True, whitespace_split=True)`, which the reference risk watcher
//! used: words split on whitespace, runs of `();<>|&` as their own tokens, quotes and
//! backslashes as in POSIX, and `#` outside a word or quotes starting a comment.

const PUNCTUATION: &str = "();<>|&";

/// The tokens of a shell line, or `None` when a quote or escape is left open.
pub fn tokenize(line: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        let Some(&c) = chars.peek() else {
            return Some(out);
        };
        if c == '#' {
            return Some(out); // a comment to the end of the line
        }
        if PUNCTUATION.contains(c) {
            let mut token = String::new();
            while let Some(p) = chars.next_if(|c| PUNCTUATION.contains(*c)) {
                token.push(p);
            }
            out.push(token);
            continue;
        }
        match word(&mut chars)? {
            Word::Token(t) => out.push(t),
            Word::TokenThenComment(t) => {
                if let Some(t) = t {
                    out.push(t);
                }
                return Some(out);
            }
        }
    }
}

enum Word {
    Token(String),
    /// A `#` ended the word: the rest of the line is a comment.
    TokenThenComment(Option<String>),
}

fn word(chars: &mut std::iter::Peekable<std::str::Chars>) -> Option<Word> {
    let mut token = String::new();
    let mut quoted = false;
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() || PUNCTUATION.contains(c) {
            break;
        }
        chars.next();
        match c {
            '#' => {
                return Some(Word::TokenThenComment(
                    (!token.is_empty() || quoted).then_some(token),
                ));
            }
            '\'' => {
                quoted = true;
                loop {
                    match chars.next()? {
                        '\'' => break,
                        q => token.push(q),
                    }
                }
            }
            '"' => {
                quoted = true;
                double_quoted(chars, &mut token)?;
            }
            '\\' => token.push(chars.next()?),
            other => token.push(other),
        }
    }
    Some(Word::Token(token))
}

fn double_quoted(
    chars: &mut std::iter::Peekable<std::str::Chars>,
    token: &mut String,
) -> Option<()> {
    loop {
        match chars.next()? {
            '"' => return Some(()),
            '\\' => {
                let next = chars.next()?;
                if next != '"' && next != '\\' {
                    token.push('\\'); // only a quote or a backslash is escaped inside "..."
                }
                token.push(next);
            }
            q => token.push(q),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(line: &str) -> Vec<String> {
        tokenize(line).unwrap()
    }

    #[test]
    fn like_python_shlex() {
        assert_eq!(
            t("echo done > /dev/null 2>&1"),
            ["echo", "done", ">", "/dev/null", "2", ">&", "1"]
        );
        assert_eq!(t("a&&b|c;d"), ["a", "&&", "b", "|", "c", ";", "d"]);
        assert_eq!(
            t(r#"echo "rm -rf /" 'x y' a"b c"d"#),
            ["echo", "rm -rf /", "x y", "ab cd"]
        );
        assert_eq!(t(r#"echo "a\$b\"c" \x"#), ["echo", r#"a\$b"c"#, "x"]);
        assert_eq!(t("ls # rm -rf /"), ["ls"]);
        assert_eq!(t("echo ''"), ["echo", ""]);
        assert_eq!(tokenize("echo \"open"), None);
    }
}
