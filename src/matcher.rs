//! Builds the byte regex from the pattern and its flags.

use regex::bytes::{Regex, RegexBuilder};

pub struct Options {
    pub ignore_case: bool,
}

/// Builds the regex. The error is the reason as one line, without the pattern.
pub fn build(pattern: &str, options: &Options) -> Result<Regex, String> {
    RegexBuilder::new(pattern)
        .case_insensitive(options.ignore_case)
        .build()
        .map_err(|err| reason(&err))
}

fn reason(err: &regex::Error) -> String {
    if let regex::Error::CompiledTooBig(limit) = err {
        return format!("the compiled regex is larger than {limit} bytes");
    }
    // A syntax error is printed as several lines that draw the pattern with a
    // marker under the mistake. The reason is the last line, after `error: `.
    let text = err.to_string();
    let last = text.lines().last().unwrap_or_default();
    last.strip_prefix("error: ").unwrap_or(last).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_change_what_matches() {
        // (pattern, ignore_case, line, expected)
        let cases: &[(&str, bool, &[u8], bool)] = &[
            ("foo", false, b"a foo b", true),
            ("foo", false, b"a FOO b", false),
            ("foo", true, b"a FOO b", true),
            ("FOO", true, b"a foo b", true),
            ("f.o", true, b"FxO", true),
            ("[a-c]+$", true, b"xyz ABC", true),
            ("é", true, "É".as_bytes(), true),
            ("foo", true, b"bar", false),
        ];
        for &(pattern, ignore_case, line, expected) in cases {
            let regex = build(pattern, &Options { ignore_case }).unwrap();
            assert_eq!(
                regex.is_match(line),
                expected,
                "pattern {pattern:?}, ignore_case {ignore_case}, line {line:?}"
            );
        }
    }

    #[test]
    fn invalid_pattern_gives_a_one_line_reason() {
        let cases = [
            ("fo(o", "unclosed group"),
            ("fo)o", "unopened group"),
            ("[a-", "unclosed character class"),
            ("*foo", "repetition operator missing expression"),
            ("a\nb\n(", "unclosed group"),
            (
                "(?P<n>a)(?P<n>b)",
                "duplicate capture group name",
            ),
            (
                "a{1000}{1000}{1000}",
                "the compiled regex is larger than 10485760 bytes",
            ),
        ];
        for (pattern, expected) in cases {
            let reason = build(pattern, &Options { ignore_case: false }).unwrap_err();
            assert_eq!(reason, expected, "pattern {pattern:?}");
        }
    }
}
