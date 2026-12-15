//! The indentation rules.

use crate::lexer::{self, is_word, COMMENT, SKIP, STRING};
use crate::KEEP;
use std::ffi::c_int;

/// Editor settings that influence the indent.
pub struct Options {
    pub shiftwidth: c_int,
    pub tabstop: c_int,
    /// `g:pep8_indent_multiline_string`
    pub multiline_string: c_int,
    /// `g:pep8_indent_hang_closing`
    pub hang_closing: bool,
}

/// Bracket pairs, with the maximum number of lines to look back for the opening
/// one.
const BRACKETS: [(u8, u8, usize); 3] = [(b'(', b')', 50), (b'[', b']', 100), (b'{', b'}', 1000)];

/// Includes those of Cython, which do not occur in Python anyway.
const CONTROL_STATEMENTS: [&str; 9] = [
    "class", "def", "if", "while", "with", "for", "except", "cdef", "cpdef",
];
const STOP_STATEMENTS: [&str; 5] = ["break", "continue", "raise", "return", "pass"];

/// How to line up a block that continues another one, e.g. `else`.
struct BlockRule {
    keyword: &'static str,
    /// Statements that this one can belong to.
    starters: &'static [&'static str],
    /// Skip blocks at the level of these statements.
    skip: &'static [&'static str],
    /// Consider all possible starters, not only the nearest.
    multiple: bool,
}

const BLOCK_RULES: [BlockRule; 4] = [
    BlockRule {
        keyword: "elif",
        starters: &["if", "elif"],
        skip: &["else"],
        multiple: false,
    },
    BlockRule {
        keyword: "except",
        starters: &["try", "except"],
        skip: &[],
        multiple: false,
    },
    BlockRule {
        keyword: "finally",
        starters: &["try", "except", "else"],
        skip: &[],
        multiple: false,
    },
    BlockRule {
        keyword: "else",
        starters: &["if", "elif", "for", "try", "except"],
        skip: &[],
        multiple: true,
    },
];

struct Bracket {
    lnum: usize,
    /// Byte index in the line.
    index: usize,
}

/// Computes the indent of one line. Line numbers are 1-based, as in Neovim, and
/// lines outside the buffer read as empty.
pub struct Indenter<'a> {
    lnum: usize,
    options: Options,
    lines: Vec<&'a [u8]>,
    /// Offset of each line in `flags`.
    offsets: Vec<usize>,
    /// Lexer flags for the text up to and including line `lnum`.
    flags: Vec<u8>,
}

impl<'a> Indenter<'a> {
    /// Returns `None` if there is no line `lnum` in `text`.
    pub fn new(text: &'a [u8], lnum: usize, options: Options) -> Option<Self> {
        let lines: Vec<_> = text.split(|&c| c == b'\n').collect();
        if lnum < 1 || lnum > lines.len() {
            return None;
        }
        let mut offsets = Vec::with_capacity(lnum);
        let mut end = 0;
        for line in &lines[..lnum] {
            offsets.push(end);
            end += line.len() + 1;
        }
        let flags = lexer::lex(&text[..end.min(text.len())]);
        Some(Self {
            lnum,
            options,
            lines,
            offsets,
            flags,
        })
    }

    /// The indent in columns. Negative: keep the current one.
    pub fn indent_for_line(&self) -> c_int {
        if self.lnum == 1 {
            return 0;
        }
        self.in_multiline_string()
            .or_else(|| self.like_opening_bracket())
            .or_else(|| self.like_block())
            .unwrap_or_else(|| self.like_previous_line())
    }

    /// Multiline strings: continuous, docstring or starting.
    fn in_multiline_string(&self) -> Option<c_int> {
        let line = self.line(self.lnum);
        let prev_lnum = self.lnum - 1;
        let prev = self.line(prev_lnum);

        let continues = self.flags_at(self.lnum, 0) & STRING != 0 || leading_quotes(line).is_some();
        if self.flags_at(prev_lnum, prev.len().saturating_sub(1)) & STRING == 0 || !continues {
            return None;
        }

        // Indent closing quotes as the line with the opening ones.
        if let Some(quotes) = leading_quotes(trim_start(line)) {
            let opening = (1..self.lnum)
                .rev()
                .find(|&lnum| self.line(lnum).windows(3).any(|w| w == quotes));
            return Some(opening.map_or(KEEP, |lnum| self.indent(lnum)));
        }

        // Previous line is completely a string: keep current indent.
        if (0..prev.len().max(1)).all(|i| self.flags_at(prev_lnum, i) & STRING != 0) {
            return Some(KEEP);
        }

        // Docstring.
        if leading_quotes(trim_start(prev)).is_some() {
            return Some(self.indent(prev_lnum));
        }

        let multiline_string = self.options.multiline_string;
        if prev.ends_with(b"\"\"\"") || prev.ends_with(b"'''") {
            // Opening multiline string, started in previous line.
            let same_indent = self.indent(self.lnum) == self.indent(prev_lnum);
            if same_indent || (!line.is_empty() && is_blank(line)) {
                // <CR> with empty line, or to split up 'foo("""bar' into
                // 'foo("""' and 'bar'.
                return Some(match multiline_string {
                    -2 => self.indent(prev_lnum) + self.options.shiftwidth,
                    n => n,
                });
            }
        }

        // Keep existing indent.
        if !is_blank(line) {
            return Some(KEEP);
        }
        if multiline_string != -2 {
            return Some(multiline_string);
        }
        // -2 is passed on to Neovim, which also keeps the indent.
        Some(self.like_opening_bracket().unwrap_or(-2))
    }

    /// Line up with an open parenthesis/bracket/brace.
    fn like_opening_bracket(&self) -> Option<c_int> {
        let shiftwidth = self.options.shiftwidth;
        let open = self.find_opening_bracket(self.lnum)?;
        let text = self.line(open.lnum);
        let line = self.line(self.lnum);
        let base = self.indent(open.lnum);

        let nothing_after_bracket = (open.index + 1..text.len())
            .all(|i| is_space(text[i]) || self.flags_at(open.lnum, i) & COMMENT != 0);
        let starts_with_closing = matches!(trim_start(line).first(), Some(b')' | b']' | b'}'));

        let indent = if !nothing_after_bracket {
            // Indent to match the position of the opening bracket.
            open.index as c_int + 1
        } else if starts_with_closing && !self.options.hang_closing {
            base
        } else {
            // Special case for parenthesis.
            if text[open.index] == b'(' && !ends_with_closing_paren(line) {
                return Some(base + shiftwidth);
            }
            base + shiftwidth
        };

        // If this line is the continuation of a control statement indent further
        // to distinguish the continuation line from the next logical line, but
        // only if not inside brackets itself (Flake's E127).
        if indent == base + shiftwidth
            && starts_with_keyword(text, &CONTROL_STATEMENTS)
            && self.find_opening_bracket(open.lnum).is_none()
        {
            return Some(indent + shiftwidth);
        }
        Some(indent)
    }

    /// Match the indent of the block that this line continues.
    fn like_block(&self) -> Option<c_int> {
        let line = self.line(self.lnum);
        let rule = BLOCK_RULES
            .iter()
            .find(|rule| starts_with_keyword(line, &[rule.keyword]))?;
        let indents = self.find_block_starts(rule);
        let current = self.indent(self.lnum);
        Some(match indents.first() {
            None => KEEP,
            // One of multiple valid indents, e.g. for 'else' with both try and
            // if: keep it.
            Some(_) if rule.multiple && indents.contains(&current) => current,
            Some(&nearest) => nearest,
        })
    }

    /// Possible indents for a line that `rule` applies to, nearest first.
    fn find_block_starts(&self, rule: &BlockRule) -> Vec<c_int> {
        let mut indents = Vec::new();
        let mut last_indent = self.indent(self.lnum) + 1;
        for lnum in (1..self.lnum).rev() {
            if last_indent <= 0 {
                break;
            }
            let indent = self.indent(lnum);
            if indent >= last_indent {
                continue;
            }
            let line = self.line(lnum);
            if starts_with_keyword(line, rule.skip) {
                last_indent = indent;
            } else if starts_with_keyword(line, rule.starters) {
                indents.push(indent);
                if !rule.multiple {
                    break;
                }
                last_indent = indent;
            }
        }
        indents
    }

    fn like_previous_line(&self) -> c_int {
        let shiftwidth = self.options.shiftwidth;
        let Some(prev_lnum) = self.prev_nonblank(self.lnum - 1) else {
            // No previous line, keep current indent.
            return KEEP;
        };
        let prev = self.line(prev_lnum);
        let start = self.find_statement_start(prev_lnum);
        let statement = self.line(start);
        let base = self.indent(start);
        let current = self.indent(self.lnum);

        // Does the previous line end in a colon, not counting comments etc.?
        let last = (1..prev.len())
            .rev()
            .find(|&i| !is_space(prev[i]) && self.flags_at(prev_lnum, i) & SKIP == 0);
        if last.is_some_and(|i| prev[i] == b':') {
            return base + shiftwidth;
        }

        // Explicit continuation.
        if prev.ends_with(b"\\") && self.flags_at(prev_lnum, prev.len() - 1) & COMMENT == 0 {
            // Indent control statements further to distinguish the continuation
            // line from the next logical line.
            let levels = if starts_with_keyword(statement, &CONTROL_STATEMENTS) {
                2
            } else {
                1
            };
            return base + shiftwidth * levels;
        }

        let empty = is_blank(self.line(self.lnum));

        // Current and previous line are empty, next is not: indent like next.
        if empty && is_blank(self.line(self.lnum - 1)) && !is_blank(self.line(self.lnum + 1)) {
            return self.indent(self.lnum + 1);
        }

        // Dedent after a statement that ends the block, if the user hasn't
        // already.
        if starts_with_keyword(statement, &STOP_STATEMENTS) {
            if empty || current > base - shiftwidth {
                return base - shiftwidth;
            }
            return KEEP;
        }

        // Trust the user if the line is dedented to a valid indent.
        if (current != 0 || !empty) && current < base && current % shiftwidth == 0 {
            return KEEP;
        }

        // In all other cases, line up with the start of the previous statement.
        base
    }

    /// Find the first line of the (multi-line) statement that `lnum` is part of.
    fn find_statement_start(&self, mut lnum: usize) -> usize {
        loop {
            if self.line(lnum - 1).ends_with(b"\\") {
                lnum -= 1;
            } else if let Some(open) = self.find_opening_bracket(lnum) {
                lnum = open.lnum;
            } else {
                return lnum;
            }
        }
    }

    /// Find the closest bracket that is still open at the start of line `lnum`.
    fn find_opening_bracket(&self, lnum: usize) -> Option<Bracket> {
        if self.flags_at(lnum, 0) & COMMENT != 0 {
            return None;
        }
        // Number of unmatched closing brackets, for each pair.
        let mut closed = [0usize; BRACKETS.len()];
        let max_distance = BRACKETS.iter().map(|b| b.2).max()?;
        for distance in 1..lnum.min(max_distance + 1) {
            let lnum = lnum - distance;
            let line = self.line(lnum);
            for (index, &c) in line.iter().enumerate().rev() {
                let Some(pair) = BRACKETS
                    .iter()
                    .position(|&(open, close, max)| (c == open || c == close) && distance <= max)
                else {
                    continue;
                };
                if self.flags_at(lnum, index) & SKIP != 0 {
                    continue;
                }
                if c == BRACKETS[pair].1 {
                    closed[pair] += 1;
                } else if closed[pair] > 0 {
                    closed[pair] -= 1;
                } else {
                    return Some(Bracket { lnum, index });
                }
            }
        }
        None
    }

    fn line(&self, lnum: usize) -> &'a [u8] {
        let index = lnum.checked_sub(1);
        index
            .and_then(|i| self.lines.get(i))
            .copied()
            .unwrap_or(b"")
    }

    /// Lexer flags for a byte in a line. The index just past the end is valid,
    /// and tells if the line break is inside a string.
    fn flags_at(&self, lnum: usize, index: usize) -> u8 {
        self.flags[self.offsets[lnum - 1] + index]
    }

    fn prev_nonblank(&self, lnum: usize) -> Option<usize> {
        (1..=lnum).rev().find(|&lnum| !is_blank(self.line(lnum)))
    }

    /// Like Vim's indent().
    fn indent(&self, lnum: usize) -> c_int {
        let mut column = 0;
        for c in self.line(lnum) {
            match c {
                b' ' => column += 1,
                b'\t' => column += self.options.tabstop - column % self.options.tabstop,
                _ => break,
            }
        }
        column
    }
}

fn is_space(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

fn is_blank(line: &[u8]) -> bool {
    line.iter().all(|&c| is_space(c))
}

fn trim_start(line: &[u8]) -> &[u8] {
    let start = line.iter().position(|&c| !is_space(c));
    &line[start.unwrap_or(line.len())..]
}

fn trim_end(line: &[u8]) -> &[u8] {
    let last = line.iter().rposition(|&c| !is_space(c));
    &line[..last.map_or(0, |last| last + 1)]
}

/// The triple quotes that `line` starts with.
fn leading_quotes(line: &[u8]) -> Option<&[u8]> {
    line.get(..3).filter(|q| *q == b"\"\"\"" || *q == b"'''")
}

/// Does the line end with `)` or `):`?
fn ends_with_closing_paren(line: &[u8]) -> bool {
    let line = trim_end(line);
    trim_end(line.strip_suffix(b":").unwrap_or(line)).ends_with(b")")
}

/// Is one of `keywords` the first word in the line?
fn starts_with_keyword(line: &[u8], keywords: &[&str]) -> bool {
    let line = trim_start(line);
    let end = line.iter().position(|&c| !is_word(c));
    let word = &line[..end.unwrap_or(line.len())];
    keywords.iter().any(|keyword| keyword.as_bytes() == word)
}
