//! Builds the byte regexes from the pattern and its flags.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::fmt;
use std::ops::Range;

use regex::bytes::{Regex, RegexBuilder, RegexSet, RegexSetBuilder};

pub struct Options {
    pub ignore_case: bool,
    /// Take the pattern as plain text, in place of a regex.
    pub fixed_strings: bool,
    /// Match only where what matches is a whole word: where no word
    /// character comes right before it, and none right after it.
    pub word_regexp: bool,
    /// Match only where what matches is the whole line. `word_regexp` then
    /// has nothing to add.
    pub line_regexp: bool,
}

/// Tells whether a line matches what was asked for on the command line, and
/// which parts of it do.
#[derive(Clone, Debug)]
pub struct Matcher {
    /// One for each pattern. A line matches when any of them does.
    regexes: Vec<Regex>,
    /// All of the patterns as one regex, which matches where any of them
    /// does, so that one search of a line tells whether it matches. `None`
    /// with one pattern, and when the patterns cannot be joined.
    joined: Option<Regex>,
    /// All of the patterns as a set, of which one search of a line tells
    /// which of them match it. `None` with one pattern, and when the set
    /// would be too big.
    set: Option<RegexSet>,
    /// How a block of whole lines is searched in place of one line. `None`
    /// when the patterns do not allow it.
    in_blocks: Option<InBlocks>,
}

/// What it takes to look for the patterns in a block of whole lines.
#[derive(Clone, Debug)]
struct InBlocks {
    /// All of the patterns as one regex. Where a pattern matches a line of
    /// the block, this matches at the same place in the block. It can match
    /// in other places as well, such as across the end of a line.
    regex: Regex,
    /// Whether a block is cut off before the first line that has a byte
    /// outside ASCII in it. A regex with `\b` or one of its kin is searched
    /// for many times slower in text that has such a byte, and the one line
    /// would slow down the search of the whole block.
    ascii_only: bool,
    /// Whether no match can have a `\n` in it, as far as the patterns
    /// show. The first match in a block is then on one line, and finding
    /// where it starts takes no longer than finding that there is one.
    one_line: bool,
    /// The text that matches of the patterns with `^` or `$` hold, where
    /// there is more to the pattern than that text. A search of a block is slow where it
    /// is frequent: see `is_slow_in`. `None` when no pattern has such text.
    text: Option<Regex>,
}

impl Matcher {
    pub fn is_match(&self, line: &[u8]) -> bool {
        // The joined regex is the faster of the two, and the more so the
        // more patterns there are.
        match (&self.joined, &self.set) {
            (Some(joined), _) => joined.is_match(line),
            (None, Some(set)) => set.is_match(line),
            (None, None) => self.regexes.iter().any(|regex| regex.is_match(line)),
        }
    }

    /// Whether `lines_without_match` can tell anything. It cannot for some
    /// patterns, and then every line has to be asked about with `is_match`.
    pub fn searches_blocks(&self) -> bool {
        self.in_blocks.is_some()
    }

    /// Whether a search of `block` is likely to take longer than reading
    /// its lines one by one. `lines_without_match` is right about such a
    /// block too, and slow.
    ///
    /// That is so for patterns with `^` or `$` where the text they hold is
    /// frequent. Against one line such a pattern is turned down at the
    /// first byte or the last. In a block the text is looked for, and each
    /// place it is found at is looked into.
    pub fn is_slow_in(&self, block: &[u8]) -> bool {
        let text = self.in_blocks.as_ref().and_then(|in_blocks| in_blocks.text.as_ref());
        text.is_some_and(|text| text_is_frequent(text, block))
    }

    /// How many bytes the lines at the start of `block` come to that do not
    /// match. `block` is whole lines, each with its `\n`, and begins where a
    /// line of the input does. Nothing is said about the line after those
    /// lines: it may match or not, and so may the ones after it.
    pub fn lines_without_match(&self, block: &[u8]) -> usize {
        let Some(InBlocks { regex, ascii_only, one_line, .. }) = &self.in_blocks else {
            return 0;
        };
        // The line that a block is cut off before is not clear, which is
        // what the shorter block says of it.
        let block = if *ascii_only && !block.is_ascii() {
            let first = block.iter().position(|byte| !byte.is_ascii());
            &block[..first.map_or(block.len(), |first| line_start(block, first))]
        } else {
            block
        };
        // No match starts before the leftmost one, so the lines before the
        // line it starts on hold none.
        if *one_line {
            let leftmost = regex.find(block);
            return leftmost.map_or(block.len(), |found| line_start(block, found.start()));
        }
        // A match can go on over many lines here. `shortest_match` stops at
        // the first sign of a match, where `find` would follow the match to
        // its end and then back to its start, however many lines that is.
        // All it says is that there is a match that ends by `end`.
        let Some(end) = regex.shortest_match(block) else {
            return block.len();
        };
        // The lines before the one that the match ends on are clear if they
        // hold no match themselves, which is asked the same way. `is_match`
        // would say the same, and was measured to take up to 18 times as
        // long to say it of lines that hold no match.
        let before = line_start(block, end);
        if before == 0 || regex.shortest_match(&block[..before]).is_none() {
            return before;
        }
        // They do hold one, as can be with a match that goes on over several
        // lines. The leftmost match there is starts on the first line that
        // can match.
        let leftmost = regex.find(&block[..before]);
        leftmost.map_or(before, |found| line_start(block, found.start()))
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
        // The next part for each pattern that can have one. It is looked
        // for again only once the search has moved past its start.
        let next = |regex| (regex, next_part(regex, line, 0));
        let mut next: Vec<(&Regex, Option<Range<usize>>)> = match &self.set {
            // Only a pattern that matches the line has a part in it, and
            // one search of the line tells the set which those are.
            Some(set) if self.regexes.len() >= WORTH_THE_SET => {
                set.matches(line).iter().map(|index| next(&self.regexes[index])).collect()
            }
            _ => self.regexes.iter().map(next).collect(),
        };
        loop {
            for (regex, next) in &mut next {
                if next.as_ref().is_some_and(|part| part.start < at) {
                    *next = next_part(regex, line, at);
                }
            }
            let first = next.iter().filter_map(|(_, part)| part.as_ref());
            let first = first.min_by_key(|part| (part.start, Reverse(part.end)));
            let Some(part) = first.cloned() else {
                return;
            };
            at = part.end;
            parts.push(part);
        }
    }
}

#[cfg(test)]
impl Matcher {
    /// The same matcher without what it takes to search a block, as it is
    /// for the patterns that do not allow that.
    pub fn line_by_line(mut self) -> Matcher {
        self.in_blocks = None;
        self
    }

    /// The same matcher without the joined regex, as it is for patterns
    /// that cannot be joined.
    pub fn without_joined(mut self) -> Matcher {
        self.joined = None;
        self
    }

    /// The same matcher with nothing that takes all the patterns at once,
    /// so that each pattern is searched for on its own.
    pub fn pattern_by_pattern(mut self) -> Matcher {
        self.joined = None;
        self.set = None;
        self
    }
}

/// From how many patterns on the set is asked which of them match a line,
/// before the parts of the line are looked for. Asking it takes about as
/// long as looking for eight patterns that are not on the line, one by one,
/// and no longer for more of them.
const WORTH_THE_SET: usize = 8;

/// How much of the start of a block is looked through to see how frequent
/// a text is there.
const SAMPLE: usize = 1024;

/// How many lines there have to be to each place a text is found for the
/// text to be rare. A search of a block stops at each such place to see
/// whether a match is there, which costs more than reading a line does.
/// With `[a-z]+ text$` a block took as long as its lines read one by one
/// when the text was on one line in eight, and with `^[a-z]+ text` when it
/// was on one line in four.
const LINES_TO_A_TEXT: usize = 8;

/// Whether `text` is found too often at the start of `block` for a search
/// of the block to be faster than reading its lines.
fn text_is_frequent(text: &Regex, block: &[u8]) -> bool {
    let sample = &block[..block.len().min(SAMPLE)];
    // Counted in pieces short enough for the count to fit in a byte, which
    // lets the compiler count many bytes in one step.
    let count = |piece: &[u8]| -> u8 { piece.iter().map(|&byte| u8::from(byte == b'\n')).sum() };
    let lines: usize = sample.chunks(128).map(|piece| usize::from(count(piece))).sum();
    let rare = lines / LINES_TO_A_TEXT;
    text.find_iter(sample).take(rare + 1).count() > rare
}

/// Where the line starts that the byte at `at` is on. For a `\n` that is the
/// line it ends.
fn line_start(block: &[u8], at: usize) -> usize {
    let newline = block[..at].iter().rposition(|&byte| byte == b'\n');
    newline.map_or(0, |newline| newline + 1)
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
    let mut sources = Vec::with_capacity(arguments.len());
    // What each pattern is put between before it is built, if anything.
    let around = match (options.line_regexp, options.word_regexp) {
        (true, _) => Some(WHOLE_LINE),
        (false, true) => Some(WHOLE_WORD),
        (false, false) => None,
    };
    // The patterns as they were written, where that is not what they were
    // built from.
    let mut written = Vec::new();
    for (argument_index, argument) in arguments.iter().enumerate() {
        let patterns: Vec<&[u8]> = argument.split(|&byte| byte == b'\n').collect();
        for (line_index, pattern) in patterns.iter().enumerate() {
            let mistaken = |mistake: Mistake| Error {
                pattern: String::from_utf8_lossy(pattern).into_owned(),
                argument: (arguments.len() > 1).then_some(argument_index + 1),
                line: (patterns.len() > 1).then_some(line_index + 1),
                place: mistake.place,
                reason: mistake.reason,
            };
            let (mut regex, mut source) = build_one(pattern, options).map_err(mistaken)?;
            if let Some(around) = around {
                let (whole_regex, whole) = build_whole(&source, around, options).map_err(mistaken)?;
                regex = whole_regex;
                written.push(std::mem::replace(&mut source, Cow::Owned(whole)));
            }
            regexes.push(regex);
            sources.push(source);
        }
    }
    let (joined, set) = if regexes.len() > 1 {
        (build_joined(&sources, options, false), build_set(&sources, options))
    } else {
        (None, None)
    };
    let written = if around.is_some() { &written } else { &sources };
    let in_blocks = build_for_blocks(&regexes, &sources, written, joined.as_ref(), options);
    Ok(Matcher { regexes, joined, set, in_blocks })
}

/// Builds the one regex that matches where any of the patterns does, from
/// the text each was built from. With `multi_line`, `^` and `$` match at
/// the start and the end of each line of what is searched.
///
/// Some patterns cannot be joined, and are done without this. The regex
/// can be too big. Two patterns can name a group the same. And a comment,
/// which a pattern can end in after setting the flag `x`, takes in the `)`
/// that closes its group.
fn build_joined(sources: &[Cow<str>], options: &Options, multi_line: bool) -> Option<Regex> {
    let source = match sources {
        [source] => source.to_string(),
        // Joined as `(?:a)|(?:b)`. In its group a pattern keeps its flags
        // to itself.
        _ => {
            let groups: Vec<String> = sources.iter().map(|s| format!("(?:{s})")).collect();
            groups.join("|")
        }
    };
    RegexBuilder::new(&source)
        .case_insensitive(options.ignore_case)
        .multi_line(multi_line)
        .build()
        .ok()
}

/// Builds the set of all the patterns, from the text each was built from.
/// Each pattern is taken on its own, so only its size can stand in the way.
fn build_set(sources: &[Cow<str>], options: &Options) -> Option<RegexSet> {
    RegexSetBuilder::new(sources.iter().map(AsRef::as_ref))
        .case_insensitive(options.ignore_case)
        .build()
        .ok()
}

/// Builds the regex for one pattern, which holds no newline. The text it
/// was built from comes with it.
fn build_one<'p>(pattern: &'p [u8], options: &Options) -> Result<(Regex, Cow<'p, str>), Mistake> {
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
    let regex = RegexBuilder::new(&pattern)
        .case_insensitive(options.ignore_case)
        .build()
        .map_err(|err| mistake(&pattern, &err))?;
    Ok((regex, pattern))
}

/// Builds the regex that matches where the regex `source` matches with
/// `before` holding where the match starts and `after` where it ends, as
/// they do for a whole word or a whole line. The text it was built from
/// comes with it. `source` is a regex that can be built.
fn build_whole(
    source: &str,
    (before, after): (&str, &str),
    options: &Options,
) -> Result<(Regex, String), Mistake> {
    let build = |source: &str| {
        // In its group the pattern keeps its flags and its `|` to itself.
        let whole = format!("{before}(?:{source}){after}");
        let regex = RegexBuilder::new(&whole).case_insensitive(options.ignore_case).build();
        regex.map(|regex| (regex, whole))
    };
    build(source)
        .or_else(|err| match err {
            // The `)` was not read as the end of the group. That is so
            // after a comment, which a pattern can end in after setting
            // the flag `x`. A comment ends at a newline, and where there is
            // a comment a newline stands for nothing.
            regex::Error::Syntax(_) => build(&format!("{source}\n")),
            err => Err(err),
        })
        .map_err(|err| mistake(source, &err))
}

/// What holds on either side of a whole word: no word character comes
/// right before, and none right after.
///
/// `\b{start-half}` is the first of the two, but for one thing: it holds
/// nowhere after a byte that is not valid UTF-8. Such a byte is no word
/// character, and `\b{start}`, the start of a word, holds after one. That
/// leaves out a match that comes after such a byte and starts with
/// something that is not a word character itself. The end is the same the
/// other way round.
///
/// `\b` would not do. It asks for a word character on one of its sides, so
/// `\b@home\b` matches in `me@home` and not in `at @home`, where grep has
/// it the other way round.
const WHOLE_WORD: (&str, &str) =
    (r"(?:\b{start-half}|\b{start})", r"(?:\b{end-half}|\b{end})");

/// What holds on either side of a whole line.
const WHOLE_LINE: (&str, &str) = ("^", "$");

/// Builds what looks for all the patterns in a block of lines, if they
/// allow it. `regexes` are the patterns as they were built, `sources` the
/// text each was built from, `written` each as it was written, and `joined`
/// the one regex for all of them if there is one.
fn build_for_blocks(
    regexes: &[Regex],
    sources: &[Cow<str>],
    written: &[Cow<str>],
    joined: Option<&Regex>,
    options: &Options,
) -> Option<InBlocks> {
    let mut marks = Marks::default();
    if options.line_regexp {
        // Each pattern is between a `^` and a `$`, which is what bears on
        // a block. Plain text is read here too: it is written as a regex,
        // with a backslash before what would not stand for itself.
        written.iter().for_each(|source| marks.read(&format!("^{source}$")));
    } else if !options.fixed_strings {
        // Plain text has no anchors, and no character in it stands for
        // anything but itself.
        written.iter().for_each(|source| marks.read(source));
    }
    // The ends of a whole word are kin of `\b`.
    marks.word_boundary |= options.word_regexp && !options.line_regexp;
    if marks.input_anchor || (marks.line_anchor && marks.own_flags) || marks.bare_anchor {
        return None;
    }
    let ascii_only = marks.word_boundary;
    let one_line = !marks.may_hold_newline;
    // A text regex that cannot be built is done without, and so is what it
    // would have told.
    let text = if marks.texts.is_empty() {
        None
    } else {
        let texts: Vec<String> = marks.texts.iter().map(|text| regex::escape(text)).collect();
        RegexBuilder::new(&texts.join("|"))
            .case_insensitive(options.ignore_case)
            .build()
            .ok()
    };
    // With no anchor, what matches a line matches at the same place in a
    // block, so the regex there is for a line will do.
    let regex = if !marks.line_anchor {
        match regexes {
            [regex] => regex.clone(),
            _ => joined?.clone(),
        }
    } else {
        // With `multi_line`, `^` and `$` match at the start and the end of
        // each line of a block, which is where they match when the line is
        // all there is.
        build_joined(sources, options, true)?
    };
    Some(InBlocks { regex, ascii_only, one_line, text })
}

/// What the text of the regexes shows that bears on searching a block of
/// lines for them. The text is gone through by its characters and not
/// parsed, so a mark can be set where a parser would not set it, as for a
/// `^` in a class. None is left unset where it should be set.
///
/// All that sets a line apart from the same line in the middle of a block
/// is what is on either side of it. Only an anchor can tell: the `\n` there
/// is not a word character, so `\b` and its kin hold in the same places.
#[derive(Debug, Default, PartialEq, Eq)]
struct Marks {
    /// `^` or `$`. With `multi_line` they are the start and the end of a
    /// line of the block.
    line_anchor: bool,
    /// `\A` or `\z`, which nothing turns into the ends of a line.
    input_anchor: bool,
    /// A group that may set the flag `m` or `R` itself. `-m` makes `^` and
    /// `$` the ends of the block whatever the builder was told. With `R`
    /// and `multi_line`, `$` no longer matches between `\r` and `\n`, where
    /// a line that ends in `\r` has its end.
    own_flags: bool,
    /// `\b`, `\B`, `\<` or `\>`.
    word_boundary: bool,
    /// `^` or `$` in a regex with no text that every match has to hold, as
    /// in `^$` and `^[0-9]+`. A block could be searched for it, and it would
    /// take longer: against one line the regex crate turns such a regex
    /// down at the first byte of the line or at the last, and in a block it
    /// has every byte to go through, with no text to look for first. On
    /// lines of 70 bytes that was measured at up to twice the time.
    bare_anchor: bool,
    /// For each regex with `^` or `$` that is more than its text, that
    /// text. Where it is frequent, a block takes longer than its lines.
    texts: Vec<String>,
    /// Something that can match a `\n`: an escape other than the few that
    /// cannot, a class of the characters not in it, a class by name, the
    /// flag `s`, or a control character that a range can start at. Only
    /// how fast a search is hangs on this.
    may_hold_newline: bool,
}

impl Marks {
    /// Adds the marks of one regex.
    fn read(&mut self, source: &str) {
        // Whether a `^` or `$` is more likely an anchor than not.
        let mut anchored = false;
        let mut previous = None;
        let mut chars = source.chars();
        while let Some(c) = chars.next() {
            match c {
                // The character after a backslash is taken with it, so that
                // the `A` of `\\A` is not read as an anchor.
                '\\' => match chars.next() {
                    Some('A' | 'z') => self.input_anchor = true,
                    Some('b' | 'B' | '<' | '>') => self.word_boundary = true,
                    // A digit, a word character, or the character itself.
                    Some('d' | 'w') => {}
                    Some(escaped) if escaped.is_ascii_punctuation() => {}
                    _ => self.may_hold_newline = true,
                },
                '^' | '$' => {
                    self.line_anchor = true;
                    // `[^` starts a class of the characters not in it.
                    anchored |= previous != Some('[');
                    self.may_hold_newline |= previous == Some('[');
                }
                // `[:` starts a class by name, as in `[[:space:]]`.
                ':' => self.may_hold_newline |= previous == Some('['),
                // The flags of a group come between `(?` and the next `)`
                // or `:`. With the flag `x` there can be spaces before the
                // `?`.
                '(' => {
                    if let Some(group) = chars.as_str().trim_start().strip_prefix('?') {
                        let flags = group.split([')', ':']).next().unwrap_or_default();
                        let turned_off = flags.split_once('-').map_or("", |(_, off)| off);
                        self.own_flags |= flags.contains('R') || turned_off.contains('m');
                        self.may_hold_newline |= flags.contains('s');
                    }
                }
                _ => self.may_hold_newline |= c < '\n',
            }
            previous = Some(c);
        }
        if anchored {
            match fixed_text(source) {
                Text::None => self.bare_anchor = true,
                Text::AtAnchor => {}
                Text::Elsewhere(text) => self.texts.push(text),
            }
        }
    }
}

/// The text that a regex with `^` or `$` is looked for by in a block.
#[derive(Debug, PartialEq, Eq)]
enum Text {
    /// There is none of three characters or more.
    None,
    /// The regex is that text with `^` before it or `$` after it, and
    /// nothing else. A search of a block looks for the text and has
    /// only the anchor to check where it finds it. That was measured at
    /// most a tenth slower than reading the lines, however frequent the
    /// text, and up to twice as fast.
    AtAnchor,
    /// There is more to the regex, and it has to be matched at each place
    /// the text is found.
    Elsewhere(String),
}

/// Finds the text of a regex: three characters or more in a row that stand
/// for themselves and that every match has to hold, as far as its
/// characters show. That is text the regex crate can look for before
/// anything else. It is the text the regex starts with if it starts with
/// text, after a `^` or not, and else the longest, of the text before the
/// first `.*` or `.+` if there is some. Only how fast a search is hangs on this, so it may be
/// wrong either way.
fn fixed_text(source: &str) -> Text {
    // A branch or a group that can be left out need not hold the text.
    let left_out = ["|", ")?", ")*", "){"];
    if left_out.iter().any(|sign| source.contains(sign)) {
        return Text::None;
    }
    // Each run of such characters, with where it starts and ends.
    let mut runs: Vec<(usize, usize, String)> = Vec::new();
    let mut run: Option<(usize, String)> = None;
    // Where the first `.*` or `.+` is.
    let mut any_text = source.len();
    let mut in_class = false;
    let mut chars = source.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let stands_for = match c {
            // `\<` and `\>` are the ends of a word.
            '\\' => chars.next().map(|(_, escaped)| escaped).filter(|escaped| {
                escaped.is_ascii_punctuation() && !matches!(escaped, '<' | '>')
            }),
            '[' | ']' => {
                in_class = c == '[';
                None
            }
            // A count as in `a{2}`, or a name as in `\p{Greek}`.
            '{' => {
                chars.by_ref().find(|&(_, c)| c == '}');
                None
            }
            _ => Some(c).filter(|c| !".+*?()^$#}".contains(*c)),
        };
        let can_be_left_out = matches!(chars.peek(), Some((_, '?' | '*' | '{')));
        if c == '.' && !in_class && matches!(chars.peek(), Some((_, '*' | '+'))) {
            any_text = any_text.min(at);
        }
        match stands_for {
            Some(c) if !in_class && !can_be_left_out => {
                run.get_or_insert((at, String::new())).1.push(c);
            }
            _ => runs.extend(run.take().map(|(start, text)| (start, at, text))),
        }
    }
    runs.extend(run.take().map(|(start, text)| (start, source.len(), text)));
    runs.retain(|(_, _, text)| text.chars().count() >= 3);
    // The regex crate was measured to go by text that comes before a `.*`
    // where there is some, also where the text after it is the rarer one.
    if runs.iter().any(|&(_, end, _)| end <= any_text) {
        runs.retain(|&(_, end, _)| end <= any_text);
    }
    let Some((start, end, first)) = runs.first() else {
        return Text::None;
    };
    let before = &source[..*start];
    let after = &source[*end..];
    if matches!((before, after), ("^", "") | ("", "$")) {
        return Text::AtAnchor;
    }
    if matches!(before, "" | "^") {
        return Text::Elsewhere(first.clone());
    }
    // The first of the longest ones.
    let longest = runs.iter().rev().max_by_key(|(_, _, run)| run.chars().count());
    longest.map_or(Text::None, |(_, _, run)| Text::Elsewhere(run.clone()))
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
            word_regexp: false,
            line_regexp: false,
        }
    }

    const fn whole_words(ignore_case: bool, fixed_strings: bool) -> Options {
        Options {
            ignore_case,
            fixed_strings,
            word_regexp: true,
            line_regexp: false,
        }
    }

    const fn whole_lines(ignore_case: bool, fixed_strings: bool) -> Options {
        Options {
            ignore_case,
            fixed_strings,
            word_regexp: false,
            line_regexp: true,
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
    fn several_patterns_are_looked_for_all_at_once_where_they_allow_it() {
        // The patterns, whether they are joined, and whether there is a set.
        let cases: &[(&[&str], bool, bool)] = &[
            (&["fish"], false, false),
            (&["fish", "cat"], true, true),
            (&["fish\ncat"], true, true),
            (&["^fish", "cat$", "\\bdog", ""], true, true),
            (&["(?i)fish", "(?x) c a t"], true, true),
            // Two groups of one name.
            (&["(?P<pet>cat)", "(?P<pet>dog)"], false, true),
            // A comment that takes in the rest of the joined regex.
            (&["(?x)fish # of the sea", "cat"], false, true),
            // Each one is under the size a regex can have, and the three
            // together are not.
            (&["a{1000}{130}", "b{1000}{130}", "c{1000}{130}"], false, false),
        ];
        for &(patterns, joined, set) in cases {
            for ignore_case in [false, true] {
                let arguments: Vec<&[u8]> = patterns.iter().map(|p| p.as_bytes()).collect();
                let matcher = build(&arguments, &options(ignore_case, false)).unwrap();
                assert_eq!(matcher.joined.is_some(), joined, "{patterns:?}");
                assert_eq!(matcher.set.is_some(), set, "{patterns:?}");
            }
        }
    }

    #[test]
    fn patterns_that_cannot_be_looked_for_at_once_still_match() {
        let regex = options(false, false);
        let cases: [&[&str]; 3] = [
            &["(?P<pet>cat)", "(?P<pet>dog)", "(?P<pet>fi)sh"],
            &["(?x)dog # of the sea", "(?x) c a t # too", "fi # sh"],
            &["a{1000}{130}", "cat", "b{1000}{130}", "dog", "c{1000}{130}"],
        ];
        for patterns in cases {
            let arguments: Vec<&[u8]> = patterns.iter().map(|p| p.as_bytes()).collect();
            let matcher = build(&arguments, &regex).unwrap();
            assert!(matcher.joined.is_none(), "{patterns:?}");
            for line in [&b"a cat"[..], b"hotdog", b"dog, cat"] {
                assert!(matcher.is_match(line), "{patterns:?}");
            }
            for line in [&b""[..], b"a bird", b"c a t", b"fi"] {
                assert!(!matcher.is_match(line), "{patterns:?}");
            }
            assert_eq!(parts(patterns, &regex, b"dog, cat"), [b"dog", b"cat"], "{patterns:?}");
        }
    }

    /// What `matcher` says of each line of `input`: whether it matches, and
    /// its parts.
    fn said_of_each_line(matcher: &Matcher, input: &[u8]) -> Vec<(bool, Vec<Range<usize>>)> {
        let mut parts = Vec::new();
        let lines = input.split(|&byte| byte == b'\n');
        let said = lines.map(|line| {
            matcher.find_parts(line, &mut parts);
            (matcher.is_match(line), parts.clone())
        });
        said.collect()
    }

    // The joined regex and the set are only faster ways to the same answer.
    #[test]
    fn looking_for_several_patterns_at_once_finds_what_each_alone_finds() {
        let lists: [&[&str]; 21] = [
            &["a", "ab"],
            &["ab", "a"],
            &["abc", "bc", "c"],
            &["", "a"],
            &["x*", "b", "^"],
            &["^a", "b$"],
            &["^", "$"],
            &["\\bab\\b", "c+"],
            &["a|abc", "ab"],
            &["(?i)A", "b"],
            &["(?P<n>a)b", "(?P<n>c)"],
            &["(?x)a b # c", "c c"],
            &["a.c", "b.", ".b"],
            &["[ab]+", "b[bc]"],
            &["é", "a\\b"],
            &["a b", " ", "b a"],
            // From here on there are enough patterns for the set to be
            // asked which of them are on a line.
            &["aa", "ab", "ac", "ba", "bb", "bc", "ca", "cb", "cc"],
            &["a", "b", "c", "ab", "bc", "abc", "^c", "a$", " "],
            &["", "a+", "b+", "c+", "ab", "ba", "x", "y", "\\b"],
            &["x", "y", "z", "xx", "yy", "zz", "x+", "é+b", "ca"],
            &["(?P<n>a)", "(?P<n>ab)", "c", "x", "y", "z", "xx", "yy", "zz"],
        ];
        let characters: [&[u8]; 9] =
            [b"a", b"b", b"c", b"A", b"B", b" ", "é".as_bytes(), b".", b"\xff"];
        let inputs: Vec<Vec<u8>> = (1..4).map(|seed| sample(seed, &characters)).collect();
        for patterns in lists {
            let arguments: Vec<&[u8]> = patterns.iter().map(|p| p.as_bytes()).collect();
            for (ignore_case, fixed_strings) in [(false, false), (true, false), (true, true)] {
                let options = options(ignore_case, fixed_strings);
                let matcher = build(&arguments, &options).unwrap();
                let without_joined = matcher.clone().without_joined();
                let one_by_one = matcher.clone().pattern_by_pattern();
                for input in &inputs {
                    let expected = said_of_each_line(&one_by_one, input);
                    let case = format!("{patterns:?}, -i {ignore_case}, -F {fixed_strings}");
                    assert_eq!(said_of_each_line(&matcher, input), expected, "{case}");
                    assert_eq!(said_of_each_line(&without_joined, input), expected, "{case}");
                }
            }
        }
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

    /// How many bytes the lines at the start of `block` come to that the
    /// patterns do not match, as `lines_without_match` has it.
    fn clear(patterns: &[&str], block: &[u8]) -> usize {
        let patterns: Vec<&[u8]> = patterns.iter().map(|pattern| pattern.as_bytes()).collect();
        let matcher = build(&patterns, &options(false, false)).unwrap();
        assert!(matcher.searches_blocks(), "patterns {patterns:?}");
        matcher.lines_without_match(block)
    }

    #[test]
    fn block_is_clear_up_to_the_first_line_that_matches() {
        // (patterns, block, the lines that are clear)
        let cases: &[(&[&str], &[u8], &[u8])] = &[
            (&["fish"], b"a\nb\nfish\nc\n", b"a\nb\n"),
            (&["fish"], b"a\nb\nc fish d\nfish\n", b"a\nb\n"),
            (&["fish"], b"fish\na\n", b""),
            (&["fish"], b"a\nb\n", b"a\nb\n"),
            (&["fish"], b"", b""),
            // The empty pattern matches the first line, whatever is on it.
            (&[""], b"a\nb\n", b""),
            (&[""], b"\n", b""),
            // An anchor holds for each line of the block.
            (&["^fish"], b"a fish\nfish\n", b"a fish\n"),
            (&["fish$"], b"fish a\na fish\n", b"fish a\n"),
            (&["^fish$"], b"fish a\na fish\nfish\n", b"fish a\na fish\n"),
            (&["^fish"], b"a fish\na fish\n", b"a fish\na fish\n"),
            (&[r"\bb"], b"ab\nb\n", b"ab\n"),
            (&[r"a\b"], b"ab\na\n", b"ab\n"),
            // The first line that any of the patterns matches.
            (&["x", "fish"], b"a\nfish\nx\n", b"a\n"),
            (&["fish", "x"], b"a\nfish\nx\n", b"a\n"),
            (&["x", "y"], b"a\nb\n", b"a\nb\n"),
            (&["^fish", "bird$"], b"a fish\na bird\nfish\n", b"a fish\n"),
        ];
        for &(patterns, block, expected) in cases {
            let clear = clear(patterns, block);
            assert_eq!(&block[..clear], expected, "patterns {patterns:?}, block {block:?}");
        }
    }

    #[test]
    fn line_that_only_a_match_across_lines_ends_on_is_not_called_clear() {
        // `a\s+b` matches `a\nb` in the block and no line of it. The block
        // is clear up to the line that such a match ends on, and that line
        // is left for `is_match` to turn down.
        let block = b"x\na\nb\nx\n";
        assert_eq!(clear(&[r"a\s+b"], block), b"x\na\n".len());
        // From the line after it on, the rest is clear.
        assert_eq!(clear(&[r"a\s+b"], b"x\n"), 2);
        // Where a match across lines starts does not count either: the
        // `a` of the second line is not on a line that matches.
        let block = b"x\na\nab\nx\nb\n";
        assert_eq!(clear(&["(?s)a.*b"], block), b"x\na\n".len());
    }

    #[test]
    fn line_that_matches_is_not_called_clear_for_a_longer_match_around_it() {
        // The regex crate reports the match of the first branch here, which
        // ends two lines after the line that the second branch matches.
        let block = b"x\na\nb\na\nx\n";
        assert_eq!(clear(&[r"a\nb\na|b"], block), b"x\na\n".len());
    }

    /// Text of many short lines out of a few characters, so that short
    /// patterns match some lines and not others. The same `seed` gives the
    /// same text. Every line ends in `\n`.
    fn sample(seed: u64, characters: &[&[u8]]) -> Vec<u8> {
        let mut state = seed;
        let mut next = |below: usize| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) as usize % below
        };
        let mut text = Vec::new();
        for _ in 0..400 {
            for _ in 0..next(6) {
                text.extend_from_slice(characters[next(characters.len())]);
            }
            text.push(b'\n');
        }
        text
    }

    /// The numbers of the lines of `input` that match, counted from 0, when
    /// each line is asked about.
    fn lines_that_match(matcher: &Matcher, input: &[u8]) -> Vec<usize> {
        let lines = input.split_inclusive(|&byte| byte == b'\n').enumerate();
        let matching = lines.filter(|(_, line)| matcher.is_match(&line[..line.len() - 1]));
        matching.map(|(number, _)| number).collect()
    }

    /// The same when the lines that `lines_without_match` calls clear are
    /// passed over, and only the line after them is asked about.
    fn lines_that_match_after_passing_over(matcher: &Matcher, input: &[u8]) -> Vec<usize> {
        let mut matching = Vec::new();
        let mut number = 0;
        let mut rest = input;
        while !rest.is_empty() {
            let clear = matcher.lines_without_match(rest);
            assert!(clear == 0 || rest[clear - 1] == b'\n', "clear lines are whole lines");
            number += rest[..clear].iter().filter(|&&byte| byte == b'\n').count();
            rest = &rest[clear..];
            if let Some(newline) = rest.iter().position(|&byte| byte == b'\n') {
                if matcher.is_match(&rest[..newline]) {
                    matching.push(number);
                }
                number += 1;
                rest = &rest[newline + 1..];
            }
        }
        matching
    }

    #[test]
    fn no_line_that_matches_is_among_the_lines_called_clear() {
        // Each is one set of patterns. Between them they have every kind of
        // thing that could tell a line in a block from a line on its own.
        let regexes: &[&[&str]] = &[
            &["ab"],
            &["a"],
            &[""],
            &["zzz"],
            // Anchors, with text for the block to be searched for.
            &["^aba"],
            &["aba$"],
            &["^aba$"],
            &["^aba.*b$"],
            &["^a b"],
            &["a b$"],
            &["(?m)^aba"],
            &["(?m)aba$"],
            &[r"\Aaba"],
            &[r"aba\z"],
            &[r"\Aaba$"],
            &["(?-m)^aba"],
            &["(?-m:^aba)"],
            &["(?-m:aba$)"],
            &["(?i-m)^ABA"],
            &["(?s-m:aba$)"],
            &["(?R)aba$"],
            &["(?Rm)aba$"],
            &["(?Rm)^aba"],
            &[r"(?R)aba\r$"],
            &[r"(?R)^aba\r?$"],
            &[r"aba\r$"],
            &["(?x)( ?-m:^aba)"],
            &["(?x)(  ?i-m:aba$)"],
            &["(?x) ^ a b a # at the start"],
            &["(?x)(?i) A B A $"],
            &[r"^\Baba"],
            &[r"aba\B$"],
            // Anchors with none, which no block is searched for.
            &["^$"],
            &["^"],
            &["$"],
            &["a$|^b"],
            &[r"^\s"],
            &["^[^a]*$"],
            // What can match a `\n`, and so across the end of a line.
            &[r"a\s+b"],
            &[r"\s"],
            &[r"aba\s$"],
            &[r"^aba\s"],
            &[r"\n"],
            &[r"a\nb"],
            &[r"a\nb\na|b"],
            &[r"aba\n\n"],
            &[r"\x0A"],
            &["[^a]+b"],
            &["b[^a]*"],
            &["aba[^a]*$"],
            &["^[^a]*aba"],
            &[r"\W+"],
            &[r"\W"],
            &[r"\D\D\D"],
            &["(?s)a.*b"],
            &["(?s)a.b"],
            &["(?s).+"],
            &["(?s)^aba.$"],
            &["(?s)^.aba$"],
            &["(?s-m)^aba.$"],
            &[r"\P{Greek}{4}"],
            // Word boundaries, next to ASCII and next to other characters.
            &[r"\bab\b"],
            &[r"\Bb"],
            &[r"a\B"],
            &[r"\b"],
            &[r"\B"],
            &[r"^\Bab "],
            &[r" ab\B$"],
            &[r"\<a"],
            &[r"b\>"],
            &[r"\b{start}b"],
            &[r"a\b{end}"],
            &[r"\b{start-half}a"],
            &[r"b\b{end-half}"],
            &[r"(?-u:\b)a"],
            &[r"(?-u:\B)b"],
            &["\u{e9}\\b"],
            &["\\b\u{e9}"],
            &["\\B\u{e9}"],
            &["ab\u{e9}$"],
            &["^\u{e9}ab"],
            // Bytes that are not valid UTF-8.
            &[r"(?-u:\xFF)"],
            &[r"ab(?-u:\xFF)$"],
            &[r"^(?-u:[^a])ab "],
            &[r"\b(?-u:\xFF)"],
            &["."],
            &["^aba.$"],
            // Several patterns.
            &["ab", "^bab"],
            &["zzz", "aba$"],
            &["aba$", "zzz"],
            &["^aba", "bab$", " "],
            &[r"\Aa", "b"],
            &["b", "(?-m)aba$"],
            &["(?x)a # b", "b"],
            &["(?x)a b # c", "^ b a b $"],
            &["a#b", "b"],
            &["(?P<n>a)b", "(?P<n>b)a"],
            &["(?i)A", "B"],
            &["(?i)^ABA", "BAB$"],
            &["(?s)a.b", "a.b"],
            &["a|", "b"],
            &["(?U)a+", "b+?"],
        ];
        let letters = sample(1, &[b"a", b"b"]);
        let words = sample(2, &[b"a", b"b", b" "]);
        let mixed: &[&[u8]] = &[b"a", b"b", b" ", b"\r", b"\t", "\u{e9}".as_bytes(), b"\xff", b"."];
        let mixed = sample(3, mixed);
        let by_hand: &[u8] =
            b"\n\naba\r\n\r\nb\na\n\n\xffab \nab\xff\naba\n\xc3\xa9ab\nab\xc3\xa9\n\n";
        for patterns in regexes {
            for ignore_case in [false, true] {
                let bytes: Vec<&[u8]> = patterns.iter().map(|pattern| pattern.as_bytes()).collect();
                let matcher = build(&bytes, &options(ignore_case, false)).unwrap();
                for input in [&letters[..], &words[..], &mixed[..], by_hand] {
                    assert_eq!(
                        lines_that_match_after_passing_over(&matcher, input),
                        lines_that_match(&matcher, input),
                        "patterns {patterns:?}, ignore_case {ignore_case}"
                    );
                }
            }
        }
    }

    #[test]
    fn no_line_that_matches_plain_text_is_among_the_lines_called_clear() {
        let texts: &[&[&str]] = &[
            &["ab"],
            &["^"],
            &["$"],
            &["."],
            &[r"\b"],
            &[r"\A"],
            &["a", "#", "(?x"],
            &["\u{e9}", " "],
            &["b ", " a"],
        ];
        let mixed: &[&[u8]] = &[b"a", b"b", b" ", b"^", b"$", b"\\", b"A", b"#", b"."];
        let mixed = sample(4, mixed);
        for patterns in texts {
            for ignore_case in [false, true] {
                let bytes: Vec<&[u8]> = patterns.iter().map(|pattern| pattern.as_bytes()).collect();
                let matcher = build(&bytes, &options(ignore_case, true)).unwrap();
                assert!(matcher.searches_blocks(), "patterns {patterns:?}");
                assert_eq!(
                    lines_that_match_after_passing_over(&matcher, &mixed),
                    lines_that_match(&matcher, &mixed),
                    "patterns {patterns:?}, ignore_case {ignore_case}"
                );
            }
        }
    }

    #[test]
    fn patterns_that_can_tell_where_the_input_ends_are_not_searched_for_in_blocks() {
        // (patterns, whether a block is searched for them)
        let cases: &[(&[&str], bool)] = &[
            (&["foo"], true),
            (&["^foo$"], true),
            (&["(?i)^foo"], true),
            (&["(?m)^foo"], true),
            (&["(?s)^foo."], true),
            (&["[^f]oo"], true),
            (&[""], true),
            (&[r"\bfoo\b"], true),
            (&[r"foo(?-u:\xFF)$"], true),
            // `\A` and `\z` are the ends of the input and of nothing else.
            (&[r"\Afoo"], false),
            (&[r"foo\z"], false),
            (&[r"a|(b\z)"], false),
            // After a backslash that is escaped, `A` and `z` are letters.
            (&[r"\\Afoo"], true),
            (&[r"foo\\z"], true),
            (&[r"\\\Afoo"], false),
            // Without the flag `m`, `^` and `$` are the ends of the input.
            (&["(?-m)^foo"], false),
            (&["(?-m:^)foo"], false),
            (&["(?i-sm)foo$"], false),
            (&["(?x)( ?-m:^foo)"], false),
            // With no `^` or `$` the flag changes nothing.
            (&["(?-m)foo"], true),
            // The flag `R` moves the end of a line that ends in `\r\n`.
            (&["(?R)foo$"], false),
            (&["(?R)foo"], true),
            // Other flags leave the anchors alone.
            (&["(?-u:^foo)"], true),
            (&["(?s-i:foo$)"], true),
            // One pattern that is not searched for in blocks is enough.
            (&["foo", r"\Abar"], false),
            (&[r"\Abar", "foo"], false),
            (&["foo", "bar"], true),
            (&["^foo", "bar$"], true),
            // A comment takes in the rest of a regex, so a pattern that
            // ends in one cannot be joined with others.
            (&["(?x)foo # bar", "baz"], false),
            (&["baz", "(?x)foo # bar"], false),
            (&["foo # bar", "(?x)baz"], true),
            (&["(?x)foo # bar"], true),
            // Two groups of one name cannot be in one regex.
            (&["(?P<a>foo)", "(?P<a>bar)"], false),
            (&["(?P<a>foo)", "(?P<b>bar)"], true),
        ];
        for &(patterns, expected) in cases {
            let bytes: Vec<&[u8]> = patterns.iter().map(|pattern| pattern.as_bytes()).collect();
            let matcher = build(&bytes, &options(false, false)).unwrap();
            assert_eq!(matcher.searches_blocks(), expected, "patterns {patterns:?}");
        }
    }

    #[test]
    fn anchored_patterns_are_searched_for_in_blocks_only_with_text_to_look_for() {
        // (pattern, whether a block is searched for it)
        let cases = [
            // Text of three characters or more that every match holds.
            ("^foo", true),
            ("foo$", true),
            ("^foo$", true),
            (r"^\s*foo", true),
            ("^.*foo", true),
            (r"^\[foo\]", true),
            (r"^a\.b", true),
            ("^foo+", true),
            ("^f o", true),
            ("^caf\u{e9}", true),
            ("^foo[0-9]+$", true),
            (r"^\d+ foo$", true),
            // None, or less.
            ("^", false),
            ("$", false),
            ("^$", false),
            (r"^\s*$", false),
            ("^[A-Z]", false),
            (r"^\d{4}-\d\d", false),
            (r"\s+$", false),
            ("^fo", false),
            ("^f.o", false),
            ("^fo+o", false),
            ("^.", false),
            // Text that a match can do without.
            ("^foo?", false),
            ("^fo*o", false),
            ("^fo{0,2}o", false),
            ("^(foo)?", false),
            ("^(foo)*$", false),
            ("^(foo){2}", false),
            ("^foo|^bar", false),
            ("^(foo|b)", false),
            // Characters of a class, a count or a name are not text.
            ("^[foo]", false),
            ("^[foo]bar", true),
            ("^a{100}", false),
            (r"^\p{Greek}", false),
            (r"^\x{1F600}", false),
            // A letter after a backslash is not one that stands for itself.
            (r"^\w\d\s", false),
            (r"^\bfo", false),
            (r"^\bfoo", true),
            // Without an anchor there is nothing to weigh.
            ("[0-9]+", true),
            (".", true),
            ("[^a]", true),
            ("[^a]*,[^b]", true),
            (r"\^", true),
            (r"\$", true),
        ];
        for (pattern, expected) in cases {
            let matcher = build(&[pattern.as_bytes()], &options(false, false)).unwrap();
            assert_eq!(matcher.searches_blocks(), expected, "pattern {pattern:?}");
        }
        // One anchored pattern with no text keeps the others out of blocks
        // too: against a line it is still turned down at once.
        let matcher = build(&[b"foo", b"^$"], &options(false, false)).unwrap();
        assert!(!matcher.searches_blocks());
        // Plain text has no anchors.
        let matcher = build(&[b"^", b"$"], &options(false, true)).unwrap();
        assert!(matcher.searches_blocks());
    }

    #[test]
    fn text_of_an_anchored_regex_is_what_it_starts_with_or_its_longest() {
        let elsewhere = |text: &str| Text::Elsewhere(text.to_string());
        let cases = [
            // Text and one anchor, and nothing else.
            ("^foo", Text::AtAnchor),
            ("foo$", Text::AtAnchor),
            ("^foo bar", Text::AtAnchor),
            (r"^\[foo\]", Text::AtAnchor),
            (r"a\.b$", Text::AtAnchor),
            ("^caf\u{e9}", Text::AtAnchor),
            // The text that the regex starts with.
            ("^foo$", elsewhere("foo")),
            ("^foo[0-9]+$", elsewhere("foo")),
            ("^foo.*barbaz", elsewhere("foo")),
            ("foo [a-z]+ barbaz$", elsewhere("foo ")),
            ("^foo+", elsewhere("foo")),
            (r"foo\>$", elsewhere("foo")),
            // The longest, and of two as long the first.
            ("^[a-z]+ the", elsewhere(" the")),
            ("[a-z]+ the$", elsewhere(" the")),
            (r"^\d+ foo$", elsewhere(" foo")),
            (r"^\s*foo", elsewhere("foo")),
            (r"^\bfoo", elsewhere("foo")),
            ("^[foo]bar", elsewhere("bar")),
            ("^[a-z]+ ab [a-z]+ abcd", elsewhere(" abcd")),
            ("^[a-z]+ abc [a-z]+ abc$", elsewhere(" abc ")),
            (r"^[a-z]+ a\.b\$", elsewhere(" a.b$")),
            // Of the text before the first `.*` or `.+`, if there is some.
            ("^[a-z]+ the.*barbaz", elsewhere(" the")),
            ("^[a-z]+ the.+barbaz$", elsewhere(" the")),
            ("^[a-z]+ th.*ing$", elsewhere(" th")),
            ("^.*barbaz", elsewhere("barbaz")),
            ("^.* the .*barbaz", elsewhere("barbaz")),
            ("^[.*]foo [a-z]+ barbaz", elsewhere(" barbaz")),
            // None of three characters, or none that every match holds.
            ("^", Text::None),
            ("^$", Text::None),
            ("^fo", Text::None),
            ("^f.o", Text::None),
            ("^foo?", Text::None),
            ("^fo{0,2}o", Text::None),
            ("^[foo]", Text::None),
            ("^a{100}", Text::None),
            (r"^\w\d\s", Text::None),
            (r"^fo\<o", Text::None),
            ("^foo|^bar", Text::None),
            ("^(foo)?", Text::None),
            ("^(foo)*$", Text::None),
            ("^(foo){2}", Text::None),
        ];
        for (source, expected) in cases {
            assert_eq!(fixed_text(source), expected, "regex {source:?}");
        }
    }

    /// `lines` lines, of which every one of the first `with_text` ends in
    /// ` the`. No line is longer than ten bytes.
    fn lines_with_text(lines: usize, with_text: usize) -> Vec<u8> {
        let line = |number| if number < with_text { &b"x the\n"[..] } else { b"x y z\n" };
        (0..lines).flat_map(line).copied().collect()
    }

    #[test]
    fn block_is_slow_for_an_anchored_pattern_where_its_text_is_frequent() {
        let regex = options(false, false);
        let slow_in = |patterns: &[&str], options: &Options, block: &[u8]| {
            let arguments: Vec<&[u8]> = patterns.iter().map(|p| p.as_bytes()).collect();
            build(&arguments, options).unwrap().is_slow_in(block)
        };
        let frequent = lines_with_text(40, 40);
        // More to the pattern than its text and an anchor.
        let more = ["^[a-z]+ the", "[a-z]+ the$", "^x the$", "^[a-z]+ the.*zzz", "^x the[a-z]*"];
        for pattern in more {
            assert!(slow_in(&[pattern], &regex, &frequent), "pattern {pattern:?}");
            assert!(!slow_in(&[pattern], &regex, &lines_with_text(40, 0)), "pattern {pattern:?}");
        }
        // One such pattern among several is enough.
        assert!(slow_in(&["zzz", "^[a-z]+ the"], &regex, &frequent));
        assert!(slow_in(&["^x the", "^[a-z]+ the"], &regex, &frequent));
        // The text goes by the flags.
        assert!(slow_in(&["^[a-z]+ THE"], &options(true, false), &frequent));
        assert!(!slow_in(&["^[a-z]+ THE"], &regex, &frequent));
        // Nothing but text and an anchor, no anchor, and plain text.
        let no_more: [&[&str]; 5] =
            [&["^x the"], &["the$"], &["x the"], &["[a-z]+ the"], &["^x the", "zzz"]];
        for patterns in no_more {
            assert!(!slow_in(patterns, &regex, &frequent), "patterns {patterns:?}");
        }
        assert!(!slow_in(&["^[a-z]+ the"], &options(false, true), &frequent));
        // A pattern that no block is searched for.
        assert!(!slow_in(&["^[a-z]+ t"], &regex, &frequent));
        assert!(!slow_in(&[r"\A[a-z]+ the"], &regex, &frequent));
    }

    #[test]
    fn text_is_frequent_from_more_than_one_place_in_eight_lines() {
        let matcher = build(&[b"^[a-z]+ the"], &options(false, false)).unwrap();
        // (lines, how many of them hold the text, whether that is frequent)
        let cases = [
            (16, 0, false),
            (16, 2, false),
            (16, 3, true),
            (40, 5, false),
            (40, 6, true),
            (8, 1, false),
            (8, 2, true),
            (7, 0, false),
            (7, 1, true),
            (1, 1, true),
            (0, 0, false),
        ];
        for (lines, with_text, frequent) in cases {
            let block = lines_with_text(lines, with_text);
            assert_eq!(matcher.is_slow_in(&block), frequent, "{with_text} of {lines} lines");
        }
        // Only the start of a block is looked at: 1024 bytes.
        let mut block = lines_with_text(200, 0);
        assert!(block.len() > 1024);
        block.extend(lines_with_text(40, 40));
        assert!(!matcher.is_slow_in(&block));
        // Each place counts, also on one line.
        let mut block = lines_with_text(16, 0);
        block.extend_from_slice(b"x the the the\n");
        assert!(matcher.is_slow_in(&block));
        // A line that is longer than what is looked at.
        let long = [&b"x the "[..], &[b'y'; 2000], b"\n"].concat();
        assert!(matcher.is_slow_in(&long));
        assert!(!matcher.is_slow_in(&[&[b'y'; 2000][..], b" the\n"].concat()));
    }

    #[test]
    fn match_is_known_to_stay_on_one_line_where_nothing_can_match_a_newline() {
        let one_line = |pattern: &str, options: &Options| {
            let matcher = build(&[pattern.as_bytes()], options).unwrap();
            matcher.in_blocks.as_ref().unwrap().one_line
        };
        let regex = options(false, false);
        let stays = [
            "foo",
            "",
            "^foo$",
            "a.c",
            "[a-z]+x",
            r"\d+\w",
            r"\bfoo\b",
            r"a\.b\[c\]",
            "(?i)foo",
            "(?x) f o o",
            "fo(o|a)*",
            "caf\u{e9}",
            r"\\s",
        ];
        for pattern in stays {
            assert!(one_line(pattern, &regex), "pattern {pattern:?}");
        }
        let may_not = [
            r"a\sb",
            r"foo\s+$",
            r"a\nb",
            "[^a]b",
            "[a-z&&[^b]]x",
            "(?s)a.b",
            "(?is:a.b)c",
            r"\D",
            r"\W+",
            r"\pL",
            r"\x41",
            r"[\x00-\x20]",
            "[[:space:]]x",
            "a\tb",
            "[\u{1}-z]",
        ];
        for pattern in may_not {
            assert!(!one_line(pattern, &regex), "pattern {pattern:?}");
        }
        // Plain text has no newline in it.
        assert!(one_line(r"a\sb", &options(false, true)));
        assert!(one_line("a\tb", &options(false, true)));
        // One pattern that can is enough.
        let matcher = build(&[b"foo", br"a\sb"], &regex).unwrap();
        assert!(!matcher.in_blocks.as_ref().unwrap().one_line);
    }

    #[test]
    fn matcher_that_does_not_search_blocks_calls_no_line_clear() {
        let matcher = build(&[br"\Afoo"], &options(false, false)).unwrap();
        assert!(!matcher.searches_blocks());
        assert_eq!(matcher.lines_without_match(b"a\nb\n"), 0);
    }

    #[test]
    fn block_is_cut_off_before_a_line_outside_ascii_for_a_word_boundary() {
        // Nothing matches, and the line with `\u{e9}` is still not clear.
        let block = "a\nb\nd\u{e9}j\u{e0}\nc\n".as_bytes();
        assert_eq!(clear(&[r"\bx\b"], block), b"a\nb\n".len());
        assert_eq!(clear(&[r"x\B"], block), b"a\nb\n".len());
        assert_eq!(clear(&[r"\<x"], block), b"a\nb\n".len());
        assert_eq!(clear(&["y", r"x\>"], block), b"a\nb\n".len());
        assert_eq!(clear(&[r"\bx\b"], "\u{e9}\na\n".as_bytes()), 0);
        assert_eq!(clear(&[r"\bx\b"], b"\xff\na\n"), 0);
        // A match before that line is found as in any block.
        assert_eq!(clear(&[r"\bb\b"], block), b"a\n".len());
        // Without a word boundary the whole block is searched.
        assert_eq!(clear(&["x"], block), block.len());
        assert_eq!(clear(&[r"\\bx"], block), block.len());
    }

    #[test]
    fn whole_word_matches_only_with_no_word_character_on_either_side() {
        // (pattern, line, whether it matches)
        let cases: &[(&str, &[u8], bool)] = &[
            ("foo", b"foo", true),
            ("foo", b"a foo b", true),
            ("foo", b"foobar", false),
            ("foo", b"barfoo", false),
            // A letter, a digit and an underscore are word characters, of
            // any script. Nothing else is.
            ("foo", b"foo1", false),
            ("foo", b"1foo", false),
            ("foo", b"foo_bar", false),
            ("foo", b"foo-bar", true),
            ("foo", b"foo.bar", true),
            ("foo", b"(foo)", true),
            ("foo", b"\tfoo\r", true),
            ("foo", "foo\u{e9}".as_bytes(), false),
            ("foo", "\u{43b}foo".as_bytes(), false),
            ("caf\u{e9}", "un caf\u{e9}, deux caf\u{e9}s".as_bytes(), true),
            ("caf\u{e9}", "deux caf\u{e9}s".as_bytes(), false),
            ("caf", "un caf\u{e9}".as_bytes(), false),
            // A byte that is not valid UTF-8 is no character at all.
            ("foo", b"foo\xff", true),
            ("foo", b"\xe9foo", true),
            ("foo", b"Foo", false),
            // A match further on will do where the first one will not.
            ("foo", b"foobar foo", true),
            ("aa", b"aaa aa", true),
            ("aa", b"aaa aaaa", false),
            // So will another match at the same place.
            ("foo.*", b"foobar baz", true),
            ("fo+", b"fooo", true),
            ("fo+", b"foox", false),
            ("foo|foobar", b"foobar", true),
            ("f.*o", b"foo bar", true),
            // The `|` of the pattern is inside the word.
            ("foo|bar", b"foobar", false),
            ("foo|bar", b"foo-bar", true),
            ("foo|bar", b"xfoo bar", true),
            ("foo|bar", b"xfoo barx", false),
            // Where the match starts or ends with something that is not a
            // word character, that is the character the other side counts
            // for. `\b` has this the other way round.
            ("@home", b"at @home", true),
            ("@home", b"@home", true),
            ("@home", b"me@home", false),
            ("foo ", b"foo bar", false),
            ("foo ", b"foo  bar", true),
            (r"\(foo\)", b"x(foo)x", false),
            (r"\(foo\)", b"x (foo) x", true),
            // Anchors and word boundaries in the pattern still hold.
            ("^foo", b"foo bar", true),
            ("^foo", b"bar foo", false),
            ("^foo", b"foobar", false),
            ("foo$", b"bar foo", true),
            ("foo$", b"barfoo", false),
            ("^foo$", b"foo", true),
            (r"\bfoo\b", b"a foo b", true),
            (r"foo\B", b"foobar", false),
            // Flags set in the pattern stay in it.
            ("(?i)FOO", b"a foo b", true),
            ("(?i)FOO", b"a foox b", false),
            ("(?x) f o o", b"a foo b", true),
            ("(?x) f o o", b"a foox b", false),
            // An empty match is a whole word where it stands between two
            // characters that are not word characters, or at an end.
            ("", b"", true),
            ("", b"foo", false),
            ("", b"a b", false),
            ("", b"a  b", true),
            ("", b"(a)", true),
            ("x*", b"a b", false),
            ("x*", b"a, b", true),
            ("x*", b"a x b", true),
        ];
        for &(pattern, line, expected) in cases {
            let matcher = build(&[pattern.as_bytes()], &whole_words(false, false)).unwrap();
            assert_eq!(matcher.is_match(line), expected, "{pattern:?} on {}", line.escape_ascii());
        }
    }

    #[test]
    fn whole_word_goes_by_the_other_flags() {
        // (pattern, ignore_case, fixed_strings, line, whether it matches)
        let cases: &[(&str, bool, bool, &[u8], bool)] = &[
            ("FOO", true, false, b"a foo b", true),
            ("FOO", true, false, b"a foox b", false),
            ("FOO", false, false, b"a foo b", false),
            // Plain text, where a dot is a dot.
            ("a.b", false, true, b"x a.b x", true),
            ("a.b", false, true, b"x axb x", false),
            ("a.b", false, true, b"xa.b", false),
            ("a.b", false, true, b"a.bx", false),
            ("foo(", false, true, b"foo()", true),
            ("foo(", false, true, b"foo(x)", false),
            ("foo|bar", false, true, b"x foo|bar x", true),
            ("foo|bar", false, true, b"foo", false),
            ("A.B", true, true, b"x a.b x", true),
            ("", false, true, b"a  b", true),
            ("", false, true, b"a b", false),
        ];
        for &(pattern, ignore_case, fixed_strings, line, expected) in cases {
            let options = whole_words(ignore_case, fixed_strings);
            let matcher = build(&[pattern.as_bytes()], &options).unwrap();
            assert_eq!(matcher.is_match(line), expected, "{pattern:?} on {}", line.escape_ascii());
        }
        // Plain text that is not valid UTF-8.
        let matcher = build(&[b"caf\xe9"], &whole_words(false, true)).unwrap();
        assert!(matcher.is_match(b"un caf\xe9 noir"));
        assert!(!matcher.is_match(b"un caf\xe9s"));
    }

    #[test]
    fn whole_word_holds_for_each_of_several_patterns() {
        let lines: &[(&[u8], bool)] = &[
            (b"ab", true),
            (b"abc", true),
            (b"abcd", false),
            (b"x abc, y", true),
            (b"xab abcx", false),
            (b"dog", false),
            (b"hot-dog", true),
        ];
        // As lines of one argument, as several arguments, and enough of
        // them for the set to be asked.
        let few: &[&[u8]] = &[b"ab\nabc", b"^hot-dog$"];
        let many: &[&[u8]] = &[b"ab", b"abc", b"hot-dog", b"1", b"2", b"3", b"4", b"5", b"6"];
        for arguments in [few, many] {
            let matcher = build(arguments, &whole_words(false, false)).unwrap();
            assert!(matcher.joined.is_some() && matcher.set.is_some());
            let ways = [
                matcher.clone(),
                matcher.clone().without_joined(),
                matcher.clone().pattern_by_pattern(),
                matcher.line_by_line(),
            ];
            for matcher in &ways {
                for &(line, expected) in lines {
                    assert_eq!(matcher.is_match(line), expected, "{}", line.escape_ascii());
                }
            }
        }
    }

    #[test]
    fn parts_of_a_line_are_whole_words_too() {
        let whole = whole_words(false, false);
        assert_eq!(parts(&["foo"], &whole, b"foo foobar foo, xfoo"), [&b"foo"[..], b"foo"]);
        assert_eq!(parts(&["fo+"], &whole, b"foo fooo foox"), [&b"foo"[..], b"fooo"]);
        assert_eq!(parts(&["foo.*"], &whole, b"xfoo foo bar"), [&b"foo bar"[..]]);
        assert_eq!(parts(&["a*."], &whole, b"a-.a-b"), [&b"a-"[..], b"a", b"b"]);
        assert_eq!(parts(&["ab", "abc"], &whole, b"abc ab abcd"), [&b"abc"[..], b"ab"]);
        assert_eq!(parts(&[""], &whole, b"a  b"), [&b""[..]; 0]);
        let plain = whole_words(false, true);
        assert_eq!(parts(&["a.b"], &plain, b"a.b axb xa.b a.b"), [&b"a.b"[..], b"a.b"]);
    }

    // The `)` that closes the group a pattern is put in would be part of
    // the comment.
    #[test]
    fn whole_word_takes_a_pattern_that_ends_in_a_comment() {
        let lines: &[(&[u8], bool)] = &[(b"a foo b", true), (b"a foox b", false), (b"#", false)];
        let alone: &[&[u8]] = &[b"(?x) foo # a word"];
        let among_others: &[&[u8]] = &[b"zzz", b"(?x) foo # a word", b"yyy"];
        for arguments in [alone, among_others] {
            let matcher = build(arguments, &whole_words(false, false)).unwrap();
            for &(line, expected) in lines {
                assert_eq!(matcher.is_match(line), expected, "{}", line.escape_ascii());
            }
        }
        // A `#` that starts no comment is a character of the pattern.
        let matcher = build(&[b"foo #1"], &whole_words(false, false)).unwrap();
        assert!(matcher.is_match(b"a foo #1 b"));
        assert!(!matcher.is_match(b"a foo b"));
    }

    #[test]
    fn invalid_pattern_is_named_the_same_with_whole_words() {
        for arguments in [&[&b"fo(o"[..]][..], &[b"foo", b"a\nfo(o"]] {
            let plain = build(arguments, &options(false, false)).unwrap_err();
            let whole = build(arguments, &whole_words(false, false)).unwrap_err();
            assert_eq!(whole, plain);
            assert_eq!(whole.place, Some(Place::Characters(3, 3)));
        }
    }

    #[test]
    fn no_line_that_matches_a_whole_word_is_among_the_lines_called_clear() {
        // (patterns, whether they are plain text)
        let cases: &[(&[&str], bool)] = &[
            (&["ab"], false),
            (&["a"], false),
            (&["b+"], false),
            (&["a b"], false),
            (&["ab", "ba"], false),
            (&["^aba"], false),
            (&["^aba", "aba$", "bab"], false),
            (&["^aba$"], false),
            (&["a.*b"], false),
            (&[r"a\s+b"], false),
            (&["(?s)a.*b"], false),
            (&[r"\bab"], false),
            (&["ab", "a b"], true),
            (&["^", "a"], true),
        ];
        let text = sample(5, &[b"a", b"b", b" "]);
        let mixed: &[&[u8]] = &[b"a", b"b", b" ", b"\r", "\u{e9}".as_bytes(), b"-", b"^"];
        let mixed = sample(6, mixed);
        for &(patterns, fixed_strings) in cases {
            for ignore_case in [false, true] {
                let bytes: Vec<&[u8]> = patterns.iter().map(|pattern| pattern.as_bytes()).collect();
                let matcher = build(&bytes, &whole_words(ignore_case, fixed_strings)).unwrap();
                assert!(matcher.searches_blocks(), "patterns {patterns:?}");
                for input in [&text, &mixed] {
                    assert_eq!(
                        lines_that_match_after_passing_over(&matcher, input),
                        lines_that_match(&matcher, input),
                        "patterns {patterns:?}, ignore_case {ignore_case}"
                    );
                }
            }
        }
    }

    // The ends of a whole word are slow in text outside ASCII as `\b` is.
    #[test]
    fn block_is_cut_off_before_a_line_outside_ascii_for_whole_words() {
        let block = "a\nb\nd\u{e9}j\u{e0}\nc\n".as_bytes();
        for fixed_strings in [false, true] {
            let whole = whole_words(false, fixed_strings);
            let matcher = build(&[b"x"], &whole).unwrap();
            assert_eq!(matcher.lines_without_match(block), b"a\nb\n".len());
            let matcher = build(&[b"b"], &whole).unwrap();
            assert_eq!(matcher.lines_without_match(block), b"a\n".len());
            let matcher = build(&[b"x"], &options(false, fixed_strings)).unwrap();
            assert_eq!(matcher.lines_without_match(block), block.len());
        }
    }

    // A pattern with an anchor and no text keeps a search out of blocks with
    // whole words as without.
    #[test]
    fn whole_word_leaves_which_patterns_are_searched_for_in_blocks_as_it_is() {
        let cases = [("foo", true), ("^foo", true), ("^$", false), (r"\Afoo", false)];
        for (pattern, expected) in cases {
            let matcher = build(&[pattern.as_bytes()], &whole_words(false, false)).unwrap();
            assert_eq!(matcher.searches_blocks(), expected, "pattern {pattern:?}");
        }
    }

    #[test]
    fn whole_line_matches_only_when_the_pattern_matches_all_of_the_line() {
        // (pattern, line, whether it matches)
        let cases: &[(&str, &[u8], bool)] = &[
            ("foo", b"foo", true),
            ("foo", b"foobar", false),
            ("foo", b"barfoo", false),
            ("foo", b"foo foo", false),
            ("foo", b" foo", false),
            ("foo", b"foo ", false),
            ("foo", b"Foo", false),
            ("foo", b"", false),
            // A `\r` before the `\n` is part of the line.
            ("foo", b"foo\r", false),
            ("foo.", b"foo\r", true),
            // The pattern with nothing in it matches the line with nothing
            // in it.
            ("", b"", true),
            ("", b"a", false),
            ("a*", b"", true),
            ("a*", b"aaa", true),
            ("a*", b"aab", false),
            (".*", b"anything at all", true),
            // Any way the pattern can match will do, not only the first.
            ("a|ab", b"ab", true),
            ("ab|a", b"ab", true),
            ("fo+?", b"fooo", true),
            // The `|` of the pattern is inside the line.
            ("foo|bar", b"foo", true),
            ("foo|bar", b"bar", true),
            ("foo|bar", b"foobar", false),
            ("foo|bar", b"foo bar", false),
            ("a.b", b"axb", true),
            ("a.b", b"axbx", false),
            // Anchors and flags in the pattern still hold.
            ("^foo$", b"foo", true),
            ("^foo", b"foo bar", false),
            (r"\bfoo\b", b"foo", true),
            (r"foo\B", b"foo", false),
            ("(?i)FOO", b"foo", true),
            ("(?i)FOO", b"foox", false),
            ("(?x) f o o", b"foo", true),
            ("(?m)foo", b"foo", true),
            ("(?m)foo", b"foox", false),
            // A character outside ASCII is one character, and a byte that
            // is not valid UTF-8 is none.
            ("caf.", "caf\u{e9}".as_bytes(), true),
            ("a.b", b"a\xffb", false),
            ("a(?-u:.)b", b"a\xffb", true),
        ];
        for &(pattern, line, expected) in cases {
            let matcher = build(&[pattern.as_bytes()], &whole_lines(false, false)).unwrap();
            assert_eq!(matcher.is_match(line), expected, "{pattern:?} on {}", line.escape_ascii());
        }
    }

    #[test]
    fn whole_line_goes_by_the_other_flags() {
        // (pattern, ignore_case, fixed_strings, line, whether it matches)
        let cases: &[(&str, bool, bool, &[u8], bool)] = &[
            ("FOO", true, false, b"foo", true),
            ("FOO", true, false, b"foox", false),
            ("FOO", false, false, b"foo", false),
            // Plain text, where a dot is a dot.
            ("a.b", false, true, b"a.b", true),
            ("a.b", false, true, b"axb", false),
            ("a.b", false, true, b"a.b ", false),
            ("foo|bar", false, true, b"foo|bar", true),
            ("foo|bar", false, true, b"foo", false),
            ("^foo$", false, true, b"^foo$", true),
            ("^foo$", false, true, b"foo", false),
            ("A.B", true, true, b"a.b", true),
            ("", false, true, b"", true),
            ("", false, true, b" ", false),
        ];
        for &(pattern, ignore_case, fixed_strings, line, expected) in cases {
            let options = whole_lines(ignore_case, fixed_strings);
            let matcher = build(&[pattern.as_bytes()], &options).unwrap();
            assert_eq!(matcher.is_match(line), expected, "{pattern:?} on {}", line.escape_ascii());
        }
        // Plain text that is not valid UTF-8.
        let matcher = build(&[b"caf\xe9"], &whole_lines(false, true)).unwrap();
        assert!(matcher.is_match(b"caf\xe9"));
        assert!(!matcher.is_match(b"caf\xe9s"));
    }

    // A whole line has nothing on either side of it for a whole word to go
    // by.
    #[test]
    fn whole_word_adds_nothing_to_whole_line() {
        let both = Options { word_regexp: true, ..whole_lines(false, false) };
        // (pattern, line)
        let cases: &[(&str, &[u8])] = &[
            ("foo", b"foo"),
            ("foo", b"foo bar"),
            ("foo bar", b"foo bar"),
            ("@home", b"@home"),
            (r"\(foo\)", b"(foo)"),
            ("fo", b"foo"),
            ("", b""),
            ("", b"a  b"),
            ("x*", b", "),
        ];
        for &(pattern, line) in cases {
            let with_both = build(&[pattern.as_bytes()], &both).unwrap();
            let line_alone = build(&[pattern.as_bytes()], &whole_lines(false, false)).unwrap();
            assert_eq!(
                with_both.is_match(line),
                line_alone.is_match(line),
                "{pattern:?} on {}",
                line.escape_ascii()
            );
        }
        // A block is not cut off for it either.
        let block = "a\nd\u{e9}j\u{e0}\nc\n".as_bytes();
        let matcher = build(&[b"xyz"], &both).unwrap();
        assert_eq!(matcher.lines_without_match(block), block.len());
    }

    #[test]
    fn whole_line_holds_for_each_of_several_patterns() {
        let lines: &[(&[u8], bool)] = &[
            (b"ab", true),
            (b"abc", true),
            (b"abcd", false),
            (b"ab abc", false),
            (b"hot-dog", true),
            (b"a hot-dog", false),
            (b"", false),
        ];
        // As lines of one argument, as several arguments, and enough of
        // them for the set to be asked.
        let few: &[&[u8]] = &[b"ab\nabc", b"hot-dog"];
        let many: &[&[u8]] = &[b"ab", b"abc", b"hot-dog", b"1", b"2", b"3", b"4", b"5", b"6"];
        for arguments in [few, many] {
            let matcher = build(arguments, &whole_lines(false, false)).unwrap();
            assert!(matcher.joined.is_some() && matcher.set.is_some());
            let ways = [
                matcher.clone(),
                matcher.clone().without_joined(),
                matcher.clone().pattern_by_pattern(),
                matcher.line_by_line(),
            ];
            for matcher in &ways {
                for &(line, expected) in lines {
                    assert_eq!(matcher.is_match(line), expected, "{}", line.escape_ascii());
                }
            }
        }
    }

    #[test]
    fn part_of_a_whole_line_is_the_line() {
        let whole = whole_lines(false, false);
        assert_eq!(parts(&["foo.*"], &whole, b"foo bar foo"), [&b"foo bar foo"[..]]);
        assert_eq!(parts(&["foo"], &whole, b"foo bar foo"), [&b""[..]; 0]);
        assert_eq!(parts(&["a|ab"], &whole, b"ab"), [&b"ab"[..]]);
        assert_eq!(parts(&["ab", "abc"], &whole, b"abc"), [&b"abc"[..]]);
        // A line with nothing in it matches, and has no part.
        assert_eq!(parts(&[""], &whole, b""), [&b""[..]; 0]);
        let plain = whole_lines(false, true);
        assert_eq!(parts(&["a.b"], &plain, b"a.b"), [&b"a.b"[..]]);
        assert_eq!(parts(&["a.b"], &plain, b"a.b a.b"), [&b""[..]; 0]);
    }

    #[test]
    fn whole_line_takes_a_pattern_that_ends_in_a_comment() {
        let lines: &[(&[u8], bool)] = &[(b"foo", true), (b"foo #", false), (b"a foo", false)];
        let alone: &[&[u8]] = &[b"(?x) foo # a line"];
        let among_others: &[&[u8]] = &[b"zzz", b"(?x) foo # a line", b"yyy"];
        for arguments in [alone, among_others] {
            let matcher = build(arguments, &whole_lines(false, false)).unwrap();
            for &(line, expected) in lines {
                assert_eq!(matcher.is_match(line), expected, "{}", line.escape_ascii());
            }
        }
    }

    #[test]
    fn invalid_pattern_is_named_the_same_with_whole_lines() {
        for arguments in [&[&b"fo(o"[..]][..], &[b"foo", b"a\nfo(o"]] {
            let plain = build(arguments, &options(false, false)).unwrap_err();
            let whole = build(arguments, &whole_lines(false, false)).unwrap_err();
            assert_eq!(whole, plain);
            assert_eq!(whole.place, Some(Place::Characters(3, 3)));
        }
    }

    // A pattern that has to match a whole line is one between `^` and `$`:
    // it is searched for in blocks where it has text to look for.
    #[test]
    fn no_line_that_matches_whole_is_among_the_lines_called_clear() {
        // (patterns, whether they are plain text, whether a block is
        // searched for them)
        let cases: &[(&[&str], bool, bool)] = &[
            (&["aba"], false, true),
            (&["ab a"], false, true),
            (&["aba", "bab"], false, true),
            (&["^aba$"], false, true),
            (&[r"aba\s*b"], false, true),
            (&["[^a]+aba"], false, true),
            (&["(?s)aba.*"], false, true),
            (&["b.*aba"], false, true),
            (&["aba"], true, true),
            (&["ab a", "b^b"], true, true),
            // No text of three characters that every match holds.
            (&["ab"], false, false),
            (&[""], false, false),
            (&["a*"], false, false),
            (&["aba|bab"], false, false),
            (&["aba", "b"], false, false),
            (&["ab"], true, false),
            // What tells the end of the input from the end of a line.
            (&[r"aba\z"], false, false),
            (&["(?-m)aba"], false, false),
        ];
        let text = sample(7, &[b"a", b"b", b" "]);
        let mixed: &[&[u8]] = &[b"a", b"b", b" ", b"\r", "\u{e9}".as_bytes(), b"^"];
        let mixed = sample(8, mixed);
        for &(patterns, fixed_strings, searched) in cases {
            for ignore_case in [false, true] {
                let bytes: Vec<&[u8]> = patterns.iter().map(|pattern| pattern.as_bytes()).collect();
                let matcher = build(&bytes, &whole_lines(ignore_case, fixed_strings)).unwrap();
                assert_eq!(matcher.searches_blocks(), searched, "patterns {patterns:?}");
                for input in [&text, &mixed] {
                    assert_eq!(
                        lines_that_match_after_passing_over(&matcher, input),
                        lines_that_match(&matcher, input),
                        "patterns {patterns:?}, ignore_case {ignore_case}"
                    );
                }
            }
        }
        // Some lines of the text do match, or the test would say little.
        let matcher = build(&[b"aba"], &whole_lines(false, false)).unwrap();
        assert!(!lines_that_match(&matcher, &text).is_empty());
    }
}
