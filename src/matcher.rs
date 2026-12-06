//! Builds the byte regexes from the pattern and its flags.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::fmt;
use std::ops::Range;

use regex::bytes::{Regex, RegexBuilder};

pub struct Options {
    pub ignore_case: bool,
    /// Take the pattern as plain text, in place of a regex.
    pub fixed_strings: bool,
}

/// Tells whether a line matches what was asked for on the command line, and
/// which parts of it do.
#[derive(Debug)]
pub struct Matcher {
    /// One for each pattern. A line matches when any of them does.
    regexes: Vec<Regex>,
}

impl Matcher {
    pub fn is_match(&self, line: &[u8]) -> bool {
        self.regexes.iter().any(|regex| regex.is_match(line))
    }

    /// Puts the parts of `line` that match into `parts`, from left to right,
    /// in place of what it held. No part is empty and no two overlap: each
    /// is looked for from the end of the one before it. A line that matches
    /// only where nothing is matched, as every line does for `x*` or the
    /// empty pattern, has no parts.
    ///
    /// With several patterns the next part is the one that starts first,
    /// and of the ones that start there, the longest. Within one pattern it
    /// is the match the `regex` crate gives.
    pub fn find_parts(&self, line: &[u8], parts: &mut Vec<Range<usize>>) {
        parts.clear();
        let mut at = 0;
        if let [regex] = &self.regexes[..] {
            while let Some(part) = next_part(regex, line, at) {
                at = part.end;
                parts.push(part);
            }
            return;
        }
        // The next part for each pattern. It is looked for again only once
        // the search has moved past its start, so a pattern that is not on
        // the line is tried once, however many parts the others have.
        let next = |regex| next_part(regex, line, 0);
        let mut next: Vec<Option<Range<usize>>> = self.regexes.iter().map(next).collect();
        loop {
            for (regex, next) in self.regexes.iter().zip(&mut next) {
                if next.as_ref().is_some_and(|part| part.start < at) {
                    *next = next_part(regex, line, at);
                }
            }
            let first = next.iter().flatten();
            let first = first.min_by_key(|part| (part.start, Reverse(part.end)));
            let Some(part) = first.cloned() else {
                return;
            };
            at = part.end;
            parts.push(part);
        }
    }
}

/// The first part of `line` from `at` on that `regex` matches and that is
/// not empty.
fn next_part(regex: &Regex, line: &[u8], mut at: usize) -> Option<Range<usize>> {
    while at <= line.len() {
        let found = regex.find_at(line, at)?;
        if !found.is_empty() {
            return Some(found.range());
        }
        // An empty match is passed by. One byte on is the least that gets
        // the search past it.
        at = found.end() + 1;
    }
    None
}

/// Why a pattern could not be built.
#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    /// The pattern that is wrong. Bytes that are not valid UTF-8 are shown
    /// as U+FFFD.
    pub pattern: String,
    /// Which of the pattern arguments holds it, counted from 1, when several
    /// were given.
    pub argument: Option<usize>,
    /// Which line of its argument it is, counted from 1, when the argument
    /// holds several patterns.
    pub line: Option<usize>,
    /// Where in the pattern the mistake is, when that is known.
    pub place: Option<Place>,
    /// What is wrong, as one line.
    pub reason: String,
}

/// A place in a pattern, counted in characters from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// From the first of these characters to the second.
    Characters(usize, usize),
    /// After the last character, where something is missing.
    End,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Place::Characters(first, last) if first == last => write!(f, "character {first}"),
            Place::Characters(first, last) => write!(f, "characters {first}-{last}"),
            Place::End => f.write_str("the end"),
        }
    }
}

/// What is wrong with one pattern, and where.
struct Mistake {
    place: Option<Place>,
    reason: String,
}

/// Builds the matcher. `arguments` holds the bytes of each pattern argument
/// on the command line. As in grep, each line of an argument is a pattern of
/// its own, so an argument with no newline is one pattern.
pub fn build(arguments: &[&[u8]], options: &Options) -> Result<Matcher, Error> {
    let mut regexes = Vec::with_capacity(arguments.len());
    for (argument_index, argument) in arguments.iter().enumerate() {
        let patterns: Vec<&[u8]> = argument.split(|&byte| byte == b'\n').collect();
        for (line_index, pattern) in patterns.iter().enumerate() {
            let regex = build_one(pattern, options).map_err(|mistake| Error {
                pattern: String::from_utf8_lossy(pattern).into_owned(),
                argument: (arguments.len() > 1).then_some(argument_index + 1),
                line: (patterns.len() > 1).then_some(line_index + 1),
                place: mistake.place,
                reason: mistake.reason,
            })?;
            regexes.push(regex);
        }
    }
    Ok(Matcher { regexes })
}

/// Builds the regex for one pattern, which holds no newline.
fn build_one(pattern: &[u8], options: &Options) -> Result<Regex, Mistake> {
    // Plain text is searched for as the regex that matches exactly that text,
    // so the flags and the search treat both kinds of pattern alike.
    let pattern = if options.fixed_strings {
        Cow::Owned(literal(pattern))
    } else {
        match std::str::from_utf8(pattern) {
            Ok(pattern) => Cow::Borrowed(pattern),
            Err(err) => {
                let valid = String::from_utf8_lossy(&pattern[..err.valid_up_to()]);
                let first_invalid = valid.chars().count() + 1;
                return Err(Mistake {
                    place: Some(Place::Characters(first_invalid, first_invalid)),
                    reason: "not valid UTF-8".to_string(),
                });
            }
        }
    };
    RegexBuilder::new(&pattern)
        .case_insensitive(options.ignore_case)
        .build()
        .map_err(|err| mistake(&pattern, &err))
}

/// The regex that matches exactly `text`. A regex is a `str`, so a byte that
/// is not valid UTF-8 is written as an escape that stands for that byte.
fn literal(mut text: &[u8]) -> String {
    let mut escaped = String::new();
    loop {
        let err = match std::str::from_utf8(text) {
            Ok(valid) => {
                escaped.push_str(&regex::escape(valid));
                return escaped;
            }
            Err(err) => err,
        };
        let (valid, rest) = text.split_at(err.valid_up_to());
        escaped.push_str(&regex::escape(&String::from_utf8_lossy(valid)));
        let (invalid, rest) = rest.split_at(err.error_len().unwrap_or(rest.len()));
        for byte in invalid {
            escaped.push_str(&format!("(?-u:\\x{byte:02X})"));
        }
        text = rest;
    }
}

fn mistake(pattern: &str, err: &regex::Error) -> Mistake {
    if let regex::Error::CompiledTooBig(limit) = err {
        return Mistake {
            place: None,
            reason: format!("the compiled regex is larger than {limit} bytes"),
        };
    }
    // A syntax error is printed as a drawing of several lines: the pattern,
    // under it a line of `^` that marks the mistake, and last the reason,
    // after `error: `.
    let text = err.to_string();
    let drawing: Vec<&str> = text.split('\n').collect();
    let last = drawing.last().copied().unwrap_or_default();
    Mistake {
        place: marked_place(pattern, &drawing),
        reason: last.strip_prefix("error: ").unwrap_or(last).to_string(),
    }
}

/// The place that the line of `^` in the drawing marks. This is how a
/// pattern with no newline is drawn; anything else gets no place.
fn marked_place(pattern: &str, drawing: &[&str]) -> Option<Place> {
    // The pattern is drawn four spaces in, and its marks are right under it,
    // one column to a character.
    let marks = drawing.iter().rev().nth(1)?.strip_prefix("    ")?;
    if !marks.ends_with('^') || marks.bytes().any(|mark| mark != b' ' && mark != b'^') {
        return None;
    }
    // Two places are marked when a part of the pattern clashes with an
    // earlier one, such as a group name used twice. The later is the mistake.
    let before = marks.rfind(' ').map_or(0, |space| space + 1);
    let length = pattern.chars().count();
    Some(if before >= length {
        Place::End
    } else {
        Place::Characters(before + 1, marks.len().min(length))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn options(ignore_case: bool, fixed_strings: bool) -> Options {
        Options {
            ignore_case,
            fixed_strings,
        }
    }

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
            // A flag set inside the pattern wins over the one from outside.
            ("(?i)foo", false, b"a FOO b", true),
            ("(?-i)foo", true, b"a FOO b", false),
            ("f(?i:o)o", false, b"fOo", true),
            ("f(?i:o)o", false, b"FOo", false),
        ];
        for &(pattern, ignore_case, line, expected) in cases {
            let regex = build(&[pattern.as_bytes()], &options(ignore_case, false)).unwrap();
            assert_eq!(
                regex.is_match(line),
                expected,
                "pattern {pattern:?}, ignore_case {ignore_case}, line {line:?}"
            );
        }
    }

    /// Checks `(pattern, line, expected)` cases with no flags set.
    fn check(cases: &[(&str, &[u8], bool)]) {
        check_with(&options(false, false), cases);
    }

    fn check_with(options: &Options, cases: &[(&str, &[u8], bool)]) {
        for &(pattern, line, expected) in cases {
            let regex = build(&[pattern.as_bytes()], options).unwrap();
            assert_eq!(
                regex.is_match(line),
                expected,
                "pattern {pattern:?}, line {:?}",
                String::from_utf8_lossy(line)
            );
        }
    }

    #[test]
    fn wildcard_matches_any_one_character() {
        check(&[
            ("c.t", b"cat", true),
            ("c.t", b"c t", true),
            ("c.t", b"c.t", true),
            ("c.t", b"ct", false),
            ("c.t", b"coat", false),
            ("c..t", b"coat", true),
            (".", b"", false),
            // One character, not one byte.
            ("c.t", "c\u{e9}t".as_bytes(), true),
            ("c..t", "c\u{e9}t".as_bytes(), false),
            // A `\r` that is not part of the line ending is a character too.
            ("c.t", b"c\rt", true),
            // Escaped or in a class, the dot is itself.
            (r"c\.t", b"c.t", true),
            (r"c\.t", b"cat", false),
            ("c[.]t", b"c.t", true),
            ("c[.]t", b"cat", false),
        ]);
    }

    #[test]
    fn repetition_applies_to_the_item_before_it() {
        check(&[
            ("^ca*t$", b"ct", true),
            ("^ca*t$", b"cat", true),
            ("^ca*t$", b"caaat", true),
            ("^ca+t$", b"ct", false),
            ("^ca+t$", b"cat", true),
            ("^ca+t$", b"caaat", true),
            ("^ca?t$", b"ct", true),
            ("^ca?t$", b"cat", true),
            ("^ca?t$", b"caat", false),
            ("^ca{2}t$", b"cat", false),
            ("^ca{2}t$", b"caat", true),
            ("^ca{2}t$", b"caaat", false),
            ("^ca{2,}t$", b"cat", false),
            ("^ca{2,}t$", b"caaaat", true),
            ("^ca{1,2}t$", b"ct", false),
            ("^ca{1,2}t$", b"cat", true),
            ("^ca{1,2}t$", b"caat", true),
            ("^ca{1,2}t$", b"caaat", false),
            ("^ca{0}t$", b"ct", true),
            // The item is one character, a class or a group, not the text
            // before the operator.
            ("^ab+$", b"abb", true),
            ("^ab+$", b"abab", false),
            ("^[ab]+$", b"abba", true),
            ("^(ab)+$", b"abab", true),
            ("^\u{e9}+$", "\u{e9}\u{e9}".as_bytes(), true),
            // Zero repetitions match the empty text, so every line matches.
            ("x*", b"cat", true),
            ("x*", b"", true),
            (".*", b"", true),
            (".+", b"", false),
            // Lazy forms select the same lines.
            ("^ca+?t$", b"caat", true),
            ("^ca*?t$", b"ct", true),
            ("^ca??t$", b"caat", false),
            // Escaped, the operators are themselves.
            (r"a\+b", b"a+b", true),
            (r"a\+b", b"aab", false),
            (r"a\*", b"a*", true),
            (r"a\*", b"a", false),
            (r"a\?", b"a", false),
            (r"a\{2\}", b"a{2}", true),
            (r"a\{2\}", b"aa", false),
            ("a[+*?]", b"a?", true),
        ]);
    }

    #[test]
    fn anchors_tie_a_match_to_the_ends_of_the_line_or_of_a_word() {
        check(&[
            ("^cat", b"cat nap", true),
            ("^cat", b"the cat", false),
            ("cat$", b"the cat", true),
            ("cat$", b"cat nap", false),
            ("^cat$", b"cat", true),
            ("^cat$", b"cat cat", false),
            ("^$", b"", true),
            ("^$", b" ", false),
            ("^", b"", true),
            ("$", b"cat", true),
            (r"\Acat\z", b"cat", true),
            (r"\Acat\z", b"cats", false),
            // The ends are those of the text handed in. The search hands in
            // one line without its line ending, and relies on this.
            ("cat$", b"cat\n", false),
            ("cat$", b"cat\r", false),
            ("^dog", b"cat\ndog", false),
            // Word boundaries.
            (r"\bcat\b", b"a cat.", true),
            (r"\bcat\b", b"cat", true),
            (r"\bcat\b", b"cats", false),
            (r"\bcat\b", b"concat", false),
            (r"\bcat\b", b"cat_nap", false),
            (r"\Bcat", b"concat", true),
            (r"\Bcat", b"cat", false),
            (r"\<cat", b"a cat", true),
            (r"\<cat", b"concat", false),
            (r"cat\>", b"concat", true),
            (r"cat\>", b"cats", false),
            // A letter outside ASCII is part of a word.
            (r"\bcaf\b", "caf\u{e9}".as_bytes(), false),
            // Escaped or in a class, the anchors are themselves.
            (r"\^cat", b"^cat", true),
            (r"\^cat", b"cat", false),
            (r"\$5", b"cost $5", true),
            (r"5\$", b"cost 5", false),
            ("[$^]", b"cat", false),
            ("[$^]", b"a^b", true),
        ]);
    }

    #[test]
    fn character_class_matches_one_character_of_a_set() {
        check(&[
            ("c[ao]t", b"cat", true),
            ("c[ao]t", b"cot", true),
            ("c[ao]t", b"cut", false),
            ("c[ao]t", b"caot", false),
            ("c[^ao]t", b"cut", true),
            ("c[^ao]t", b"cat", false),
            // A negated class still needs a character to match.
            ("c[^ao]t", b"ct", false),
            ("c[a-o]t", b"cat", true),
            ("c[a-o]t", b"cit", true),
            ("c[a-o]t", b"cut", false),
            ("c[a-o]t", b"cAt", false),
            ("^[a-z0-9_]+$", b"snake_case_2", true),
            ("^[a-z0-9_]+$", b"kebab-case", false),
            // Perl classes, and their negations.
            (r"^\d+$", b"2026", true),
            (r"^\d+$", b"20x6", false),
            (r"^\D+$", b"cat", true),
            (r"^\D+$", b"c4t", false),
            (r"^\w+$", b"snake_case_2", true),
            (r"^\w+$", b"two words", false),
            (r"\W", b"two words", true),
            (r"\W", b"word", false),
            (r"a\sb", b"a b", true),
            (r"a\sb", b"a\tb", true),
            (r"a\sb", b"a_b", false),
            (r"^\S+$", b"word", true),
            (r"^\S+$", b"two words", false),
            (r"^[\d.]+$", b"3.14", true),
            (r"^[\d.]+$", b"3,14", false),
            (r"^[^\d\s]+$", b"cat", true),
            (r"^[^\d\s]+$", b"c4t", false),
            // POSIX classes, which go inside brackets.
            ("^[[:alpha:]]+$", b"cat", true),
            ("^[[:alpha:]]+$", b"c4t", false),
            ("^[[:digit:]]+$", b"2026", true),
            ("^[[:alnum:]]+$", b"c4t", true),
            ("^[[:alnum:]]+$", b"c-t", false),
            ("a[[:space:]]b", b"a b", true),
            ("^[[:upper:]][[:lower:]]+$", b"Cat", true),
            ("^[[:upper:]][[:lower:]]+$", b"cat", false),
            ("^[[:^digit:]]+$", b"cat", true),
            ("^[[:^digit:]]+$", b"c4t", false),
            ("^[[:punct:][:digit:]]+$", b"1,2;3", true),
            // Characters that are special elsewhere, inside a class.
            ("a[.]b", b"a.b", true),
            ("a[.]b", b"axb", false),
            (r"a[\]]b", b"a]b", true),
            ("a[]]b", b"a]b", true),
            ("a[x-]b", b"a-b", true),
            ("a[-x]b", b"a-b", true),
            (r"a[\\]b", br"a\b", true),
            ("a[x^]b", b"a^b", true),
            (r"a\[b\]", b"a[b]", true),
            (r"a\[b\]", b"ab", false),
            // Outside ASCII: the Perl classes follow Unicode, the POSIX ones
            // and ASCII ranges do not.
            ("c[\u{e8}\u{e9}]t", "c\u{e9}t".as_bytes(), true),
            ("c[\u{e0}-\u{ff}]t", "c\u{e9}t".as_bytes(), true),
            ("c[^a]t", "c\u{e9}t".as_bytes(), true),
            (r"^\w+$", "caf\u{e9}".as_bytes(), true),
            ("^[[:alpha:]]+$", "caf\u{e9}".as_bytes(), false),
            ("^[a-z]+$", "caf\u{e9}".as_bytes(), false),
            (r"\d", "\u{663}".as_bytes(), true),
            ("[0-9]", "\u{663}".as_bytes(), false),
            ("[[:digit:]]", "\u{663}".as_bytes(), false),
            (r"\s", "a\u{a0}b".as_bytes(), true),
            (r"^\p{Greek}+$", "\u{3bb}\u{3cc}\u{3b3}\u{3bf}\u{3c2}".as_bytes(), true),
            (r"^\p{Greek}+$", b"logos", false),
            (r"^\p{Lu}", b"Cat", true),
            (r"^\P{Lu}", b"Cat", false),
        ]);
    }

    #[test]
    fn alternation_matches_any_one_of_its_branches() {
        check(&[
            ("cat|dog", b"one cat", true),
            ("cat|dog", b"two dogs", true),
            ("cat|dog", b"red fish", false),
            ("cat|dog|fish", b"red fish", true),
            ("cat|dog|fish", b"blue bird", false),
            // A branch is everything up to the `|`, anchors included.
            ("^cat|dog$", b"catalog", true),
            ("^cat|dog$", b"hotdog", true),
            ("^cat|dog$", b"a cat and a dog too", false),
            ("ab|cd", b"ab", true),
            ("ab|cd", b"cd", true),
            ("ab|cd", b"ad", false),
            ("ab|cd", b"acbd", false),
            // Branches can hold anything a pattern can.
            (r"^\d+$|^[a-z]+$", b"2026", true),
            (r"^\d+$|^[a-z]+$", b"cat", true),
            (r"^\d+$|^[a-z]+$", b"c4t", false),
            // An empty branch matches the empty text, so every line matches.
            ("cat|", b"dog", true),
            ("|cat", b"", true),
            // Escaped or in a class, the bar is itself.
            (r"a\|b", b"a|b", true),
            (r"a\|b", b"a", false),
            ("a[|]b", b"a|b", true),
            ("a[|]b", b"ab", false),
        ]);
    }

    #[test]
    fn group_makes_one_item_of_what_is_inside_it() {
        check(&[
            // For alternation.
            ("gr(a|e)y", b"gray", true),
            ("gr(a|e)y", b"grey", true),
            ("gr(a|e)y", b"groy", false),
            ("gr(a|e)y", b"gr", false),
            ("^(cat|dog)$", b"cat", true),
            ("^(cat|dog)$", b"catalog", false),
            ("^(cat|dog)$", b"hotdog", false),
            ("^(cat|dog)s?$", b"dogs", true),
            ("^(cat|dog)s?$", b"catdog", false),
            // For repetition.
            ("^(ab)+$", b"ab", true),
            ("^(ab)+$", b"ababab", true),
            ("^(ab)+$", b"abb", false),
            ("^(ab)*c$", b"c", true),
            ("^(ab)?c$", b"abc", true),
            ("^(ab)?c$", b"ababc", false),
            ("^(ha){2,3}$", b"ha", false),
            ("^(ha){2,3}$", b"haha", true),
            ("^(ha){2,3}$", b"hahahaha", false),
            ("^colo(u)?r$", b"color", true),
            ("^colo(u)?r$", b"colour", true),
            // Nested.
            ("^((a|b)c)+$", b"acbc", true),
            ("^((a|b)c)+$", b"acb", false),
            (r"^(\d+(\.\d+)?)$", b"3.14", true),
            (r"^(\d+(\.\d+)?)$", b"3", true),
            (r"^(\d+(\.\d+)?)$", b"3.", false),
            // Non-capturing and named groups select the same lines.
            ("^(?:ab)+$", b"abab", true),
            ("^(?:ab)+$", b"abb", false),
            ("^(?P<pair>ab)+$", b"abab", true),
            ("^(?<pair>ab)+$", b"abab", true),
            ("^(?<pair>ab)+$", b"aba", false),
            // An empty group matches the empty text.
            ("a()b", b"ab", true),
            ("()", b"", true),
            // A group can set a flag for what is inside it only.
            ("(?i:cat)s", b"CATs", true),
            ("(?i:cat)s", b"CATS", false),
            // Escaped or in a class, the brackets are themselves.
            (r"\(ab\)", b"(ab)", true),
            (r"\(ab\)", b"ab", false),
            ("[(]ab[)]", b"(ab)", true),
            ("[(]ab[)]", b"ab", false),
        ]);
    }

    #[test]
    fn wildcard_and_classes_match_only_valid_utf8() {
        check(&[
            ("a.b", b"a\xffb", false),
            ("a[^x]b", b"a\xffb", false),
            (r"a\Wb", b"a\xffb", false),
            ("^.*$", b"a\xffb", false),
            ("a.*b", b"a\xffb", false),
            // A truncated sequence is not a character either.
            ("a.b", b"a\xe2\x82b", false),
            // `(?-u:...)` goes by bytes, and so does match these.
            ("a(?-u:.)b", b"a\xffb", true),
            ("a(?-u:[^x])b", b"a\xffb", true),
            (r"a(?-u:\W)b", b"a\xffb", true),
            (r"a(?-u:\xff)b", b"a\xffb", true),
            ("(?-u)^.*$", b"a\xffb", true),
            // It matches one byte, not one character.
            ("^c(?-u:.)t$", "c\u{e9}t".as_bytes(), false),
            ("^c(?-u:..)t$", "c\u{e9}t".as_bytes(), true),
            // Without it, `\xff` is the character U+00FF and not the byte.
            (r"\xff", b"a\xffb", false),
            (r"\xff", "\u{ff}".as_bytes(), true),
            // A match that does not have to cross the byte is still found.
            ("fish", b"\xff one fish \xfe", true),
            ("^.*fish", b"one fish \xff", true),
            ("f.sh", b"\xff one fish \xfe", true),
            ("fish$", b"one fish \xff", false),
            (r"fish\b", b"one fish\xff", true),
        ]);
    }

    /// Where and why `pattern` is turned down, with `""` for no place.
    fn turned_down(pattern: &[u8]) -> (String, String) {
        let err = build(&[pattern], &options(false, false)).unwrap_err();
        let place = err.place.map(|place| place.to_string());
        (place.unwrap_or_default(), err.reason)
    }

    #[test]
    fn invalid_pattern_gives_a_place_and_a_one_line_reason() {
        // (pattern, place, reason)
        let cases = [
            ("a(", "character 2", "unclosed group"),
            ("[abc", "character 1", "unclosed character class"),
            ("a{2", "characters 2-3", "unclosed counted repetition"),
            (r"\1", "characters 1-2", "backreferences are not supported"),
            ("fo(o", "character 3", "unclosed group"),
            ("fo)o", "character 3", "unopened group"),
            ("ab(cd|ef", "character 3", "unclosed group"),
            ("[a-", "character 1", "unclosed character class"),
            ("*foo", "character 1", "repetition operator missing expression"),
            ("+foo", "character 1", "repetition operator missing expression"),
            ("a|*", "character 3", "repetition operator missing expression"),
            ("a{,2}", "character 3", "repetition quantifier expects a valid decimal"),
            (
                "a{2,1}",
                "characters 2-6",
                "invalid repetition count range, the start must be <= the end",
            ),
            (
                "[z-a]",
                "characters 2-4",
                "invalid character class range, the start must be <= the end",
            ),
            (r"a\q", "characters 2-3", "unrecognized escape sequence"),
            (
                "a\\",
                "character 2",
                "incomplete escape sequence, reached end of pattern prematurely",
            ),
            (r"\p{Foo}", "characters 1-7", "Unicode property not found"),
            ("(?z)a", "character 3", "unrecognized flag"),
            // Syntax that grep or Perl has and the `regex` crate does not.
            (r"(a)\1", "characters 4-5", "backreferences are not supported"),
            (
                "a(?=b)",
                "characters 2-4",
                "look-around, including look-ahead and look-behind, is not supported",
            ),
            (
                "(?<!a)b",
                "characters 1-4",
                "look-around, including look-ahead and look-behind, is not supported",
            ),
            // Only the first mistake is reported.
            ("a(b[c", "character 4", "unclosed character class"),
            ("a)b(", "character 2", "unopened group"),
        ];
        for (pattern, place, reason) in cases {
            let expected = (place.to_string(), reason.to_string());
            assert_eq!(turned_down(pattern.as_bytes()), expected, "pattern {pattern:?}");
        }
    }

    #[test]
    fn place_is_counted_in_characters_of_the_pattern() {
        // (pattern, place, reason)
        let cases = [
            // A character outside ASCII is one character, and so is a tab.
            ("\u{e9}(", "character 2", "unclosed group"),
            ("\u{1F600}\u{301}(", "character 3", "unclosed group"),
            ("a\tb(", "character 4", "unclosed group"),
            ("a\r(", "character 3", "unclosed group"),
            ("   (", "character 4", "unclosed group"),
            ("^^(", "character 3", "unclosed group"),
            // Where something is missing after the last character.
            ("(?i", "the end", "expected flag but got end of regex"),
            (
                r"\u12",
                "the end",
                "incomplete escape sequence, reached end of pattern prematurely",
            ),
            // Where two places clash, the later one.
            ("(?P<n>a)(?P<n>b)", "character 13", "duplicate capture group name"),
            ("(?i-i)a", "character 5", "duplicate flag"),
        ];
        for (pattern, place, reason) in cases {
            let expected = (place.to_string(), reason.to_string());
            assert_eq!(turned_down(pattern.as_bytes()), expected, "pattern {pattern:?}");
        }
    }

    #[test]
    fn pattern_too_big_to_compile_has_no_place() {
        let expected = (
            String::new(),
            "the compiled regex is larger than 10485760 bytes".to_string(),
        );
        assert_eq!(turned_down(b"a{1000}{1000}{1000}"), expected);
    }

    #[test]
    fn newline_separates_patterns_and_a_line_matches_when_any_of_them_does() {
        check(&[
            ("apple\ncherry", b"apple pie", true),
            ("apple\ncherry", b"a cherry", true),
            ("apple\ncherry", b"banana", false),
            ("apple\nbanana\ncherry", b"banana", true),
            // The two characters `\n` are an escape inside one pattern.
            (r"apple\ncherry", b"apple", false),
            (r"apple\ncherry", b"cherry", false),
            // Each pattern is a regex of its own, with its own anchors,
            // alternation, flags, group names and comments.
            ("^a\ny$", b"apple", true),
            ("^a\ny$", b"cherry", true),
            ("^a\ny$", b"banana", false),
            ("x|y\nz", b"z", true),
            ("x|y\nz", b"y", true),
            ("(?i)apple\ncherry", b"APPLE", true),
            ("(?i)apple\ncherry", b"CHERRY", false),
            ("(?P<n>a)\n(?P<n>b)", b"b", true),
            ("(?x)a # or\nb", b"b", true),
            ("(?x)a # or\nb", b"or", false),
            // An empty line is the empty pattern, which matches every line.
            ("apple\n", b"banana", true),
            ("\napple", b"banana", true),
            ("apple\n\ncherry", b"banana", true),
            ("\n", b"", true),
            // A `\r` before the newline is part of its pattern.
            ("apple\r\ncherry", b"apple", false),
            ("apple\r\ncherry", b"apple\r", true),
            ("apple\r\ncherry", b"cherry", true),
        ]);
    }

    #[test]
    fn newline_separates_plain_text_patterns_too() {
        check_with(
            &options(false, true),
            &[
                ("a.c\nb*", b"a.c", true),
                ("a.c\nb*", b"b*", true),
                ("a.c\nb*", b"abc", false),
                ("a.c\nb*", b"bbb", false),
                ("a.c\nb*", b"a.c b*", true),
                ("a(\n[b", b"[b", true),
                ("a.c\n", b"banana", true),
                ("\n", b"", true),
            ],
        );
        check_with(
            &options(true, true),
            &[
                ("A.C\nb*", b"a.c", true),
                ("A.C\nb*", b"B*", true),
                ("A.C\nb*", b"abc", false),
            ],
        );
        let matcher = build(&[b"\xff\nfish"], &options(false, true)).unwrap();
        assert!(matcher.is_match(b"a\xffb"));
        assert!(matcher.is_match(b"one fish"));
        assert!(!matcher.is_match(b"two birds"));
    }

    #[test]
    fn invalid_pattern_among_several_is_named_with_its_line() {
        // (patterns, line, pattern, place, reason)
        let cases: &[(&[u8], usize, &str, &str, &str)] = &[
            (b"foo\nba(r\nbaz", 2, "ba(r", "character 3", "unclosed group"),
            (b"a\nb\n(", 3, "(", "character 1", "unclosed group"),
            (b"a(\n", 1, "a(", "character 2", "unclosed group"),
            (b"\n\n[abc", 3, "[abc", "character 1", "unclosed character class"),
            (b"a\r\nb{2", 2, "b{2", "characters 2-3", "unclosed counted repetition"),
            // Lines that look like the marks under a pattern.
            (b"a\n    ^^\n(", 3, "(", "character 1", "unclosed group"),
            // The first pattern that is wrong.
            (b"ok\na(\nb)", 2, "a(", "character 2", "unclosed group"),
            // A group in another pattern cannot be referred to, nor closed.
            (b"(a)\n\\1", 2, r"\1", "characters 1-2", "backreferences are not supported"),
            (b"(a\nb)", 1, "(a", "character 1", "unclosed group"),
            // An escape cannot reach over the end of its pattern.
            (
                b"a\\\nb",
                1,
                "a\\",
                "character 2",
                "incomplete escape sequence, reached end of pattern prematurely",
            ),
            (b"ok\n(?i", 2, "(?i", "the end", "expected flag but got end of regex"),
            (
                b"ok\na{1000}{1000}{1000}",
                2,
                "a{1000}{1000}{1000}",
                "",
                "the compiled regex is larger than 10485760 bytes",
            ),
            (b"ok\nfi\xffsh", 2, "fi\u{fffd}sh", "character 3", "not valid UTF-8"),
        ];
        for &(patterns, line, pattern, place, reason) in cases {
            let err = build(&[patterns], &options(false, false)).unwrap_err();
            let found_place = err.place.map(|place| place.to_string());
            assert_eq!(
                (err.line, err.pattern.as_str(), found_place.as_deref(), err.reason.as_str()),
                (Some(line), pattern, Some(place).filter(|place| !place.is_empty()), reason),
                "patterns {:?}",
                String::from_utf8_lossy(patterns)
            );
        }
    }

    #[test]
    fn several_arguments_are_several_patterns_like_the_lines_of_one() {
        let regexes = options(false, false);
        let plain = options(false, true);
        // (arguments, options, line, expected)
        let cases: &[(&[&[u8]], &Options, &[u8], bool)] = &[
            (&[b"apple", b"cherry"], &regexes, b"an apple", true),
            (&[b"apple", b"cherry"], &regexes, b"a cherry", true),
            (&[b"apple", b"cherry"], &regexes, b"banana", false),
            (&[b"^a", b"y$\nnan"], &regexes, b"cherry", true),
            (&[b"^a", b"y$\nnan"], &regexes, b"banana", true),
            (&[b"^a", b"y$\nnan"], &regexes, b"grape", false),
            (&[b"(?i)apple", b"cherry"], &regexes, b"APPLE", true),
            (&[b"(?i)apple", b"cherry"], &regexes, b"CHERRY", false),
            (&[b"apple", b""], &regexes, b"banana", true),
            (&[b"a.c", b"b*"], &plain, b"a.c", true),
            (&[b"a.c", b"b*"], &plain, b"b*", true),
            (&[b"a.c", b"b*"], &plain, b"abc", false),
            (&[b"a(", b"\xff"], &plain, b"\xff", true),
        ];
        for &(arguments, options, line, expected) in cases {
            let matcher = build(arguments, options).unwrap();
            assert_eq!(
                matcher.is_match(line),
                expected,
                "arguments {arguments:?}, line {line:?}"
            );
        }
    }

    #[test]
    fn invalid_pattern_among_several_arguments_is_named_with_its_argument() {
        // (arguments, argument, line, pattern, place)
        let cases: &[(&[&[u8]], usize, Option<usize>, &str, Place)] = &[
            (&[b"a(", b"b"], 1, None, "a(", Place::Characters(2, 2)),
            (&[b"a", b"bc("], 2, None, "bc(", Place::Characters(3, 3)),
            (&[b"a", b"b", b"c", b"(?i"], 4, None, "(?i", Place::End),
            (&[b"a\nb(", b"c"], 1, Some(2), "b(", Place::Characters(2, 2)),
            (&[b"a", b"ok\n\n[b"], 2, Some(3), "[b", Place::Characters(1, 1)),
            // The first one that is wrong.
            (&[b"a", b"b(", b"c("], 2, None, "b(", Place::Characters(2, 2)),
            // A group in another argument cannot be referred to.
            (&[b"(a)", br"\1"], 2, None, r"\1", Place::Characters(1, 2)),
            (&[b"a", b"fi\xffsh"], 2, None, "fi\u{fffd}sh", Place::Characters(3, 3)),
        ];
        for &(arguments, argument, line, pattern, place) in cases {
            let err = build(arguments, &options(false, false)).unwrap_err();
            assert_eq!(
                (err.argument, err.line, err.pattern.as_str(), err.place),
                (Some(argument), line, pattern, Some(place)),
                "arguments {arguments:?}"
            );
        }
    }

    #[test]
    fn invalid_pattern_on_its_own_is_named_without_an_argument_or_a_line() {
        let err = build(&[b"fo(o"], &options(false, false)).unwrap_err();
        let expected = Error {
            pattern: "fo(o".to_string(),
            argument: None,
            line: None,
            place: Some(Place::Characters(3, 3)),
            reason: "unclosed group".to_string(),
        };
        assert_eq!(err, expected);
    }

    #[test]
    fn regex_that_is_not_valid_utf8_is_turned_down_at_the_first_such_byte() {
        // (pattern, place)
        let cases: [(&[u8], &str); 4] = [
            (b"fi\xffsh", "character 3"),
            (b"\xff", "character 1"),
            (b"\xc3\xa9\xc3\xa9\xe9t\xe9", "character 3"),
            (b"a(\xff", "character 3"),
        ];
        for (pattern, place) in cases {
            let expected = (place.to_string(), "not valid UTF-8".to_string());
            assert_eq!(turned_down(pattern), expected, "pattern {pattern:?}");
        }
    }

    #[test]
    fn place_reads_as_part_of_a_sentence() {
        assert_eq!(Place::Characters(3, 3).to_string(), "character 3");
        assert_eq!(Place::Characters(2, 6).to_string(), "characters 2-6");
        assert_eq!(Place::End.to_string(), "the end");
    }

    /// The parts of `line` that the patterns in `arguments` match.
    fn parts<'l>(arguments: &[&str], options: &Options, line: &'l [u8]) -> Vec<&'l [u8]> {
        let arguments: Vec<&[u8]> = arguments.iter().map(|argument| argument.as_bytes()).collect();
        let matcher = build(&arguments, options).unwrap();
        // What is in it before must not be kept.
        let mut found = vec![0..1, 7..9];
        matcher.find_parts(line, &mut found);
        found.into_iter().map(|part| &line[part]).collect()
    }

    /// The parts of `line` that one regex matches.
    fn parts_of<'l>(pattern: &str, line: &'l [u8]) -> Vec<&'l [u8]> {
        parts(&[pattern], &options(false, false), line)
    }

    const NO_PARTS: [&[u8]; 0] = [];

    #[test]
    fn parts_are_the_matches_from_left_to_right() {
        assert_eq!(parts_of("fish", b"one fish, two fish"), [b"fish", b"fish"]);
        assert_eq!(parts_of("[0-9]+", b"a1 b22 c333"), [&b"1"[..], b"22", b"333"]);
        assert_eq!(parts_of("fish", b"fish"), [b"fish"]);
        assert_eq!(parts_of("fish", b"fishfish"), [b"fish", b"fish"]);
        assert_eq!(parts_of(".*", b"the whole line"), [b"the whole line"]);
        assert_eq!(parts_of("fish", b"two birds"), NO_PARTS);
        assert_eq!(parts_of("fish", b""), NO_PARTS);
    }

    #[test]
    fn parts_do_not_overlap() {
        assert_eq!(parts_of("aa", b"aaaaa"), [b"aa", b"aa"]);
        assert_eq!(parts_of("aba", b"ababa"), [b"aba"]);
        assert_eq!(parts_of("a.", b"aaab"), [b"aa", b"ab"]);
    }

    #[test]
    fn empty_match_is_no_part() {
        assert_eq!(parts_of("", b"fish"), NO_PARTS);
        assert_eq!(parts_of("", b""), NO_PARTS);
        assert_eq!(parts_of("x*", b"fish"), NO_PARTS);
        assert_eq!(parts_of("^", b"fish"), NO_PARTS);
        assert_eq!(parts_of("$", b"fish"), NO_PARTS);
        assert_eq!(parts_of(r"\b", b"one fish"), NO_PARTS);
        // The parts that are not empty are still found, also right after an
        // empty match and at the end of the line.
        assert_eq!(parts_of("x*", b"axxbx"), [&b"xx"[..], b"x"]);
        assert_eq!(parts_of("i*", b"fish"), [b"i"]);
        assert_eq!(parts_of("^|sh", b"fish"), [b"sh"]);
        assert_eq!(parts_of("h*$", b"fish"), [b"h"]);
        // Passing an empty match by one byte lands inside a character here.
        assert_eq!(parts_of("x*", "\u{e9}t\u{e9}".as_bytes()), NO_PARTS);
        assert_eq!(parts_of("t*", "\u{e9}t\u{e9}".as_bytes()), [b"t"]);
        assert_eq!(parts_of("\u{e9}*", "a\u{e9}\u{e9}b".as_bytes()), ["\u{e9}\u{e9}".as_bytes()]);
    }

    #[test]
    fn anchors_hold_for_the_line_and_not_for_where_the_last_part_ended() {
        assert_eq!(parts_of("^a", b"aaa"), [b"a"]);
        assert_eq!(parts_of("a$", b"aaa"), [b"a"]);
        assert_eq!(parts_of("^fish ", b"fish fish fish"), [b"fish "]);
        assert_eq!(parts_of(r"\bfish", b"fish catfish fish"), [b"fish", b"fish"]);
        assert_eq!(parts_of(r"\Bfish", b"fish catfish fish"), [b"fish"]);
    }

    #[test]
    fn part_is_the_match_the_regex_crate_gives() {
        // The first branch that matches, where grep takes the longest.
        assert_eq!(parts_of("a|ab", b"abab"), [b"a", b"a"]);
        assert_eq!(parts_of("ab|a", b"abab"), [b"ab", b"ab"]);
        // Greedy unless made lazy.
        assert_eq!(parts_of("a+", b"aaa baa"), [&b"aaa"[..], b"aa"]);
        assert_eq!(parts_of("a+?", b"aaa"), [b"a", b"a", b"a"]);
        assert_eq!(parts_of("<.*>", b"<a> <b>"), [b"<a> <b>"]);
        assert_eq!(parts_of("<.*?>", b"<a> <b>"), [b"<a>", b"<b>"]);
        // The whole match, whatever groups it has.
        assert_eq!(parts_of("f(i)(?P<s>s)h", b"a fish"), [b"fish"]);
    }

    #[test]
    fn parts_go_by_the_flags() {
        let ignoring_case = options(true, false);
        let found = parts(&["fish"], &ignoring_case, b"Fish FISH fish");
        assert_eq!(found, [b"Fish", b"FISH", b"fish"]);
        let plain = options(false, true);
        assert_eq!(parts(&["a.b"], &plain, b"a.b axb a.b"), [b"a.b", b"a.b"]);
        assert_eq!(parts(&["*"], &plain, b"2 * 3 * 4"), [b"*", b"*"]);
        assert_eq!(parts(&[""], &plain, b"fish"), NO_PARTS);
    }

    #[test]
    fn parts_are_bytes_of_the_line_also_where_it_is_not_valid_utf8() {
        assert_eq!(parts_of("fish", b"\xff fish \xfe fish\xff"), [b"fish", b"fish"]);
        assert_eq!(parts_of(".+", b"ab\xffcd"), [b"ab", b"cd"]);
        assert_eq!(parts_of(".", "\u{e9}a".as_bytes()), ["\u{e9}".as_bytes(), b"a"]);
        assert_eq!(parts_of(r"(?-u:[^ ])+", b"a\xff b"), [&b"a\xff"[..], b"b"]);
    }

    #[test]
    fn with_several_patterns_the_part_that_starts_first_comes_next() {
        let regex = options(false, false);
        let line = b"red fish, blue cat";
        assert_eq!(parts(&["cat", "fish"], &regex, line), [&b"fish"[..], b"cat"]);
        assert_eq!(parts(&["fish", "cat"], &regex, line), [&b"fish"[..], b"cat"]);
        assert_eq!(parts(&["cat\nfish"], &regex, line), [&b"fish"[..], b"cat"]);
        assert_eq!(parts(&["fish", "red fish"], &regex, line), [b"red fish"]);
        assert_eq!(parts(&["dog", "fish", "bird"], &regex, line), [b"fish"]);
        assert_eq!(parts(&["dog", "bird"], &regex, line), NO_PARTS);
    }

    #[test]
    fn with_several_patterns_the_longest_of_the_parts_that_start_together_wins() {
        let regex = options(false, false);
        for patterns in [["a", "ab"], ["ab", "a"]] {
            assert_eq!(parts(&patterns, &regex, b"abab a"), [&b"ab"[..], b"ab", b"a"]);
        }
        for patterns in [["fish", "fi"], ["fi", "fish"]] {
            assert_eq!(parts(&patterns, &regex, b"fish fin"), [&b"fish"[..], b"fi"]);
        }
        // Each pattern still gives the match the `regex` crate gives for it.
        assert_eq!(parts(&["a|abc", "ab"], &regex, b"abc"), [b"ab"]);
    }

    #[test]
    fn with_several_patterns_a_part_that_another_overlaps_is_looked_for_again() {
        let regex = options(false, false);
        assert_eq!(parts(&["ab", "bc"], &regex, b"abcbc"), [b"ab", b"bc"]);
        assert_eq!(parts(&["bc", "ab"], &regex, b"abcbc"), [b"ab", b"bc"]);
        assert_eq!(parts(&["aba", "b"], &regex, b"ababab"), [&b"aba"[..], b"b", b"b"]);
        assert_eq!(parts(&["abc", "bcd", "cde"], &regex, b"abcdefg"), [b"abc"]);
    }

    #[test]
    fn with_several_patterns_an_empty_match_of_one_does_not_hide_the_others() {
        let regex = options(false, false);
        assert_eq!(parts(&["", "fish"], &regex, b"a fish"), [b"fish"]);
        assert_eq!(parts(&["x*", "sh", "^"], &regex, b"fish x"), [&b"sh"[..], b"x"]);
        assert_eq!(parts(&["", "^", "$"], &regex, b"a fish"), NO_PARTS);
    }

    #[test]
    fn fixed_strings_takes_every_character_as_itself() {
        check_with(
            &options(false, true),
            &[
                ("a.b", b"a.b", true),
                ("a.b", b"axb", false),
                ("foo(", b"foo(bar)", true),
                ("foo(", b"foo", false),
                ("*", b"a*b", true),
                ("*", b"ab", false),
                ("a*", b"a", false),
                ("a+", b"a+", true),
                ("a+", b"aa", false),
                ("a?", b"a", false),
                ("a{2}", b"a{2}", true),
                ("a{2}", b"aa", false),
                ("^cat", b"^cat", true),
                ("^cat", b"cat", false),
                ("cat$", b"cat$", true),
                ("cat$", b"cat", false),
                ("[ab]", b"[ab]", true),
                ("[ab]", b"a", false),
                ("[a", b"x[a", true),
                ("a|b", b"a|b", true),
                ("a|b", b"a", false),
                ("(ab)", b"(ab)", true),
                ("(ab)", b"ab", false),
                (r"\d", br"\d", true),
                (r"\d", b"7", false),
                (r"a\.b", br"a\.b", true),
                (r"a\.b", b"a.b", false),
                (r"a\", br"a\b", true),
                ("(?i)cat", b"(?i)cat", true),
                ("(?i)cat", b"CAT", false),
                ("a - b # c", b"a - b # c", true),
                ("a - b # c", b"a-b#c", false),
                // The text can be anywhere on the line.
                ("a.b", b"xa.by", true),
                // The empty text is on every line.
                ("", b"cat", true),
                ("", b"", true),
                // Outside ASCII, and next to bytes that are not valid UTF-8.
                ("\u{e9}.", "caf\u{e9}.".as_bytes(), true),
                ("\u{e9}.", "caf\u{e9}s".as_bytes(), false),
                ("f.sh", b"\xff f.sh \xfe", true),
                ("f.sh", b"\xff fish \xfe", false),
            ],
        );
    }

    #[test]
    fn fixed_strings_takes_an_invalid_regex_too() {
        let patterns = [
            "fo(o",
            "fo)o",
            "[a-",
            "*foo",
            "a{2",
            "a\\",
            r"(a)\1",
            "a(?=b)",
            "a{1000}{1000}{1000}",
        ];
        for pattern in patterns {
            let regex = build(&[pattern.as_bytes()], &options(false, true)).unwrap();
            assert!(regex.is_match(pattern.as_bytes()), "pattern {pattern:?}");
        }
    }

    #[test]
    fn fixed_strings_takes_bytes_that_are_not_valid_utf8() {
        // (pattern, ignore_case, line, expected)
        let cases: &[(&[u8], bool, &[u8], bool)] = &[
            (b"\xff", false, b"a\xffb", true),
            (b"\xff", false, b"ab", false),
            // The byte, not the character U+00FF.
            (b"\xff", false, "\u{ff}".as_bytes(), false),
            (b"caf\xe9.", false, b"un caf\xe9.", true),
            (b"caf\xe9.", false, b"un caf\xe9s", false),
            (b"caf\xe9.", false, "un caf\u{e9}.".as_bytes(), false),
            (b"\xfe*\xff", false, b"a\xfe*\xffb", true),
            (b"\xfe*\xff", false, b"a\xfe\xffb", false),
            // A sequence that is cut off, here the start of U+20AC.
            (b"\xe2\x82", false, b"a\xe2\x82b", true),
            (b"\xe2\x82", false, b"a\xe2b", false),
            (b"\xe2\x82", false, "\u{20ac}".as_bytes(), true),
            // Valid text around the bytes still follows the flags.
            (b"CAF\xe9.", true, b"un caf\xe9.", true),
            (b"CAF\xe9.", false, b"un caf\xe9.", false),
            (b"\xff \xc3\x89t\xc3\xa9", true, b"\xff \xc3\xa9T\xc3\x89", true),
            // Bytes outside ASCII that are not UTF-8 have no other case.
            (b"\xc9t\xe9", true, b"\xe9t\xc9", false),
        ];
        for &(pattern, ignore_case, line, expected) in cases {
            let regex = build(&[pattern], &options(ignore_case, true)).unwrap();
            assert_eq!(
                regex.is_match(line),
                expected,
                "pattern {pattern:?}, ignore_case {ignore_case}, line {line:?}"
            );
        }
    }

    #[test]
    fn fixed_strings_goes_with_ignore_case() {
        check_with(
            &options(true, true),
            &[
                ("a.B", b"A.b", true),
                ("a.B", b"AxB", false),
                ("FOO(", b"a foo(", true),
                ("FOO(", b"a foo", false),
                ("[A-Z]", b"[a-z]", true),
                ("[A-Z]", b"q", false),
                ("\u{c9}*", "\u{e9}*".as_bytes(), true),
                ("\u{c9}*", "\u{e9}".as_bytes(), false),
            ],
        );
    }
}
