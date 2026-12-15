//! A minimal Python lexer that only tells strings and comments from code.
//!
//! Like in Vim's syntax highlighting, an unterminated single-quoted string runs
//! on to the next matching quote, rather than ending at the end of the line.

/// Part of a `str` literal, from its prefix up to, but not including, the
/// closing quotes. Not set for bytes.
pub const STRING: u8 = 1;
/// Contents of a string/bytes literal, or a comment: brackets and colons here
/// mean nothing.
pub const SKIP: u8 = 2;
/// Part of a comment.
pub const COMMENT: u8 = 4;

/// Nesting limit for f-strings, so that odd input cannot overflow the stack.
const MAX_DEPTH: usize = 50;

#[derive(Clone, Copy, Default)]
struct Prefix {
    bytes: bool,
    format: bool,
}

/// Returns the flags for every byte in `text`, plus one entry for its end, which
/// tells if it is inside a string.
pub fn lex(text: &[u8]) -> Vec<u8> {
    let mut flags = vec![0; text.len() + 1];
    let mut pos = 0;
    while pos < text.len() {
        match text[pos] {
            b'#' => {
                let end = line_end(text, pos);
                flags[pos..end].fill(COMMENT | SKIP);
                pos = end;
            }
            b'"' | b'\'' => pos = lex_string(text, &mut flags, pos, pos, Prefix::default()),
            c if is_word(c) => {
                let quote = word_end(text, pos);
                pos = match string_prefix(text, pos, quote) {
                    Some(prefix) => lex_string(text, &mut flags, pos, quote, prefix),
                    None => quote,
                };
            }
            _ => pos += 1,
        }
    }
    flags
}

/// Flags the string whose prefix is at `start` and opening quote at `quote`.
fn lex_string(text: &[u8], flags: &mut [u8], start: usize, quote: usize, prefix: Prefix) -> usize {
    let string = if prefix.bytes { 0 } else { STRING };
    let body = quote + delimiter(text, quote).len();
    let (body_end, end) = scan_string(text, quote, prefix.format, 0);
    flags[start..body].fill(string);
    // Include the end of the text if the string is unterminated.
    let body_end = if body_end == end { end + 1 } else { body_end };
    flags[body..body_end].fill(string | SKIP);
    end
}

/// Finds where the contents, and the whole literal, end.
fn scan_string(text: &[u8], quote: usize, format: bool, depth: usize) -> (usize, usize) {
    let delim = delimiter(text, quote);
    let mut pos = quote + delim.len();
    while pos < text.len() {
        let rest = &text[pos..];
        if rest.starts_with(delim) {
            return (pos, pos + delim.len());
        }
        pos += match rest[0] {
            // "\{" in an f-string still opens a replacement field.
            b'\\' if format && rest.get(1) == Some(&b'{') => 1,
            b'\\' => 2,
            b'{' if format && rest.get(1) == Some(&b'{') => 2,
            b'{' if format && depth < MAX_DEPTH => scan_field(text, pos, delim, depth + 1) - pos,
            _ => 1,
        };
    }
    (text.len(), text.len())
}

/// Returns the end of the f-string replacement field opening at `open`.
fn scan_field(text: &[u8], open: usize, outer: &[u8], depth: usize) -> usize {
    let mut pos = open + 1;
    let mut brackets = 0usize;
    while pos < text.len() {
        // Single quotes may be reused inside a field (PEP 701), but for triple
        // quotes assume the end of the string, as the Vim syntax does.
        if outer.len() == 3 && text[pos..].starts_with(outer) {
            return pos;
        }
        match text[pos] {
            b'#' => pos = line_end(text, pos),
            b'"' | b'\'' => pos = scan_string(text, pos, false, depth).1,
            b'(' | b'[' | b'{' => {
                brackets += 1;
                pos += 1;
            }
            b'}' if brackets == 0 => return pos + 1,
            b')' | b']' | b'}' => {
                brackets = brackets.saturating_sub(1);
                pos += 1;
            }
            b':' if brackets == 0 => return scan_format_spec(text, pos + 1, outer, depth),
            c if is_word(c) => {
                let quote = word_end(text, pos);
                pos = match string_prefix(text, pos, quote) {
                    Some(prefix) => scan_string(text, quote, prefix.format, depth).1,
                    None => quote,
                };
            }
            _ => pos += 1,
        }
    }
    text.len()
}

/// Returns the end of the replacement field whose format spec is at `pos`.
fn scan_format_spec(text: &[u8], mut pos: usize, outer: &[u8], depth: usize) -> usize {
    while pos < text.len() {
        match text[pos] {
            _ if text[pos..].starts_with(outer) => return pos,
            b'}' => return pos + 1,
            b'{' if depth < MAX_DEPTH => pos = scan_field(text, pos, outer, depth + 1),
            _ => pos += 1,
        }
    }
    text.len()
}

/// The (single or triple) quotes at `pos`.
fn delimiter(text: &[u8], pos: usize) -> &[u8] {
    let quote = text[pos];
    match text.get(pos..pos + 3) {
        Some(triple) if triple.iter().all(|&c| c == quote) => triple,
        _ => &text[pos..pos + 1],
    }
}

/// Parses `text[start..end]` as a string prefix, if a quote follows it.
fn string_prefix(text: &[u8], start: usize, end: usize) -> Option<Prefix> {
    if !matches!(text.get(end), Some(b'"' | b'\'')) || end - start > 2 {
        return None;
    }
    let mut prefix = Prefix::default();
    for c in &text[start..end] {
        match c.to_ascii_lowercase() {
            b'r' | b'u' => {}
            b'b' => prefix.bytes = true,
            b'f' | b't' => prefix.format = true,
            _ => return None,
        }
    }
    Some(prefix)
}

fn line_end(text: &[u8], pos: usize) -> usize {
    let len = text[pos..].iter().position(|&c| c == b'\n');
    len.map_or(text.len(), |len| pos + len)
}

fn word_end(text: &[u8], pos: usize) -> usize {
    let len = text[pos..].iter().position(|&c| !is_word(c));
    len.map_or(text.len(), |len| pos + len)
}

pub fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders flags as text: `s` string contents, `q` prefix and opening
    /// quotes of a string, `b` bytes contents, `#` comment, `.` code and
    /// closing quotes.
    fn render(text: &str) -> String {
        lex(text.as_bytes())[..text.len()]
            .iter()
            .map(|&f| match f {
                0 => '.',
                STRING => 'q',
                SKIP => 'b',
                f if f & COMMENT != 0 => '#',
                _ => 's',
            })
            .collect()
    }

    #[test]
    fn plain_strings() {
        assert_eq!(render(r#"a = "(" + '"'"#), "....qs....qs.");
        assert_eq!(render(r#"f("", u'a')"#), "..q...qqs..");
        assert_eq!(render(r#""a\"b" c"#), "qssss...");
        assert_eq!(render(r#"bar"a""#), "...qs.");
    }

    #[test]
    fn bytes_are_skipped_but_are_not_strings() {
        assert_eq!(render(r#"b"[" rb'('"#), "..b.....b.");
    }

    #[test]
    fn triple_quotes() {
        assert_eq!(render("'''a'\n''' b"), "qqqsss.....");
        assert_eq!(render(r#""""a\"""""#), "qqqsss...");
    }

    #[test]
    fn comments() {
        assert_eq!(render("a # \"b\nc '#'"), "..####...qs.");
    }

    #[test]
    fn unterminated_string_runs_on() {
        assert_eq!(render("\"a\nb"), "qsss");
        assert_eq!(lex(b"'a").last(), Some(&(STRING | SKIP)));
        assert_eq!(lex(b"'a'").last(), Some(&0));
    }

    #[test]
    fn f_strings() {
        assert_eq!(render(r#"f"{x["a"]}" ("#), "qqssssssss...");
        assert_eq!(render(r#"f"{{" ("#), "qqss...");
        assert_eq!(render(r#"f"{x:#{w}x}" ("#), "qqsssssssss...");
        assert_eq!(render(r#"f'''{x''' ("#), "qqqqss.....");
    }

    #[test]
    fn deep_nesting_does_not_overflow() {
        lex("f\"{".repeat(200_000).as_bytes());
        lex(format!("f'{}", "{:".repeat(200_000)).as_bytes());
    }
}
