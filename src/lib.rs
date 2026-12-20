#![forbid(unsafe_code)]
use std::ops::Range;
#[derive(Debug, PartialEq)]
pub struct Diagnostic {
    pub offset: usize,
    pub message: &'static str,
}
#[derive(Debug, PartialEq)]
pub struct TranspiledSource {
    pub source: String,
    pub map: Vec<(Range<usize>, Range<usize>)>,
}
type Changes = Vec<(Range<usize>, String)>;
fn error(offset: usize, message: &'static str) -> Vec<Diagnostic> {
    vec![Diagnostic { offset, message }]
}

// A dedent after code followed by a multiline comment must be emitted
// before the comment, never inside its text.
fn mark_comment(mask: &mut [u8], bytes: &[u8], start: usize, end: usize) {
    if let Some(n) = bytes[start..end].iter().position(|&c| c == b'\n') {
        mask[start + n] = 2;
    }
}

fn lex(s: &str, changes: &mut Changes) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let b = s.as_bytes();
    let mut mask = vec![b' '; b.len()];
    let mut i = 0;
    let mut stack = vec![];
    let mut protected = 0;
    let mut pending = false;
    while i < b.len() {
        let start = i;
        let rest = &b[i..];
        let c = b[i];
        i += 1;
        if c.is_ascii_whitespace() {
            continue;
        }
        if protected == 0 && matches!(c, b'+' | b'-') {
            let leading = || {
                b[..start]
                    .iter()
                    .rev()
                    .take_while(|&&x| x != b'\n')
                    .all(u8::is_ascii_whitespace)
            };
            let block = if rest.starts_with(b"++-") {
                Some(("/*", "-++"))
            } else if rest.starts_with(b"-++") && leading() {
                Some(("/**", "++-"))
            } else if rest.starts_with(b"+-+") && leading() {
                Some(("/*!", "+-+"))
            } else {
                None
            };
            if let Some((open, close)) = block {
                i = start + 3;
                let mut depth = 1;
                let mut body = String::from(open);
                let mut chunk = i;
                loop {
                    if i == b.len() {
                        return Err(error(start, "unterminated Lambda block comment"));
                    }
                    if b[i..].starts_with(close.as_bytes()) {
                        body.push_str(&s[chunk..i]);
                        i += 3;
                        depth -= 1;
                        if body.ends_with('/') || body == "/*" || body == "/**" {
                            body.push(' ')
                        }
                        body.push_str("*/");
                        if depth == 0 {
                            break;
                        }
                        chunk = i;
                    } else if open == "/*" && b[i..].starts_with(b"++-") {
                        body.push_str(&s[chunk..i]);
                        body.push_str("/*");
                        depth += 1;
                        i += 3;
                        chunk = i;
                    } else {
                        // Prevent embedded Rust delimiters from ending or nesting the comment.
                        if (i == chunk && b[i] == b'/' && body.ends_with('*'))
                            || (i > chunk && matches!(&b[i - 1..=i], b"/*" | b"*/"))
                            || (i == chunk && open == "/*" && matches!(b[i], b'*' | b'!'))
                        {
                            body.push_str(&s[chunk..i]);
                            body.push(' ');
                            chunk = i;
                        }
                        i += 1;
                    }
                }
                mark_comment(&mut mask, b, start, i);
                changes.push((start..i, body));
                continue;
            }
            let line = if rest.starts_with(b"++") {
                Some("//")
            } else if rest.starts_with(b"-+") && leading() {
                Some("///")
            } else if rest.starts_with(b"+-") && leading() {
                Some("//!")
            } else {
                None
            };
            if let Some(prefix) = line {
                let pad = matches!(b.get(start + 2), Some(b'/' | b'!'));
                changes.push((
                    start..start + 2,
                    format!("{prefix}{}", if pad { " " } else { "" }),
                ));
                while i < b.len() && b[i] != b'\n' {
                    i += 1
                }
                continue;
            }
        }
        if protected == 0 && rest.starts_with(b"--") {
            changes.push((start..start + 2, "// ".into()));
            while i < b.len() && b[i] != b'\n' {
                i += 1
            }
            continue;
        }
        if protected == 0 && rest.starts_with(b"{-") {
            i += 1;
            let mut n = 1;
            while n > 0 {
                if i >= b.len() {
                    return Err(error(start, "unterminated Lambda comment"));
                }
                if b[i..].starts_with(b"{-") {
                    n += 1;
                    i += 2
                } else if b[i..].starts_with(b"-}") {
                    n -= 1;
                    i += 2
                } else {
                    i += 1
                }
            }
            mark_comment(&mut mask, b, start, i);
            let body = s[start + 2..i - 2].replace('*', " * ");
            changes.push((start..i, format!("/* {body} */")));
            continue;
        }
        if rest.starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1
            }
            continue;
        }
        if rest.starts_with(b"/*") {
            i += 1;
            let mut n = 1;
            while n > 0 {
                if i >= b.len() {
                    return Err(error(start, "unterminated comment"));
                }
                if b[i..].starts_with(b"/*") {
                    n += 1;
                    i += 2
                } else if b[i..].starts_with(b"*/") {
                    n -= 1;
                    i += 2
                } else {
                    i += 1
                }
            }
            mark_comment(&mut mask, b, start, i);
            continue;
        }
        let mut q = start;
        if matches!(c, b'b' | b'c') {
            q += 1
        }
        let raw = b.get(q) == Some(&b'r');
        let mut hashes = 0;
        if raw {
            q += 1;
            while b.get(q) == Some(&b'#') {
                hashes += 1;
                q += 1
            }
        }
        if b.get(q) == Some(&b'"') {
            i = q + 1;
            loop {
                if i >= b.len() {
                    return Err(error(start, "unterminated string"));
                }
                if b[i] == b'"' && b[i + 1..].starts_with(&b[q - hashes..q]) {
                    i += 1 + hashes;
                    break;
                }
                if !raw && b[i] == b'\\' {
                    i += 1
                }
                i += 1;
            }
            if protected == 0 {
                mask[i - 1] = b'X';
                mask[start] = b'X';
                for j in start..i - 1 {
                    if b[j] == b'\n' {
                        mask[j] = 1;
                    }
                }
            }
            continue;
        }
        if c == b'\'' {
            let mut end = i;
            if b.get(end) == Some(&b'\\') {
                end += 1;
                if b.get(end) == Some(&b'u') && b.get(end + 1) == Some(&b'{') {
                    while end < b.len() && b[end] != b'}' {
                        end += 1
                    }
                } else if b.get(end) == Some(&b'x') {
                    end += 2
                }
                end += 1;
            } else if let Some(ch) = s[i..].chars().next() {
                end += ch.len_utf8()
            }
            if b.get(end) == Some(&b'\'') {
                i = end + 1;
                if protected == 0 {
                    mask[i - 1] = b'X';
                    mask[start] = b'X'
                }
                continue;
            }
        }
        if protected == 0 {
            mask[start] = if c.is_ascii() { c } else { b'X' }
        }
        match c {
            b'(' | b'[' | b'{' => {
                stack.push((
                    match c {
                        b'(' => b')',
                        b'[' => b']',
                        _ => b'}',
                    },
                    start,
                ));
                if protected == 0 && pending {
                    protected = stack.len()
                }
                pending = false
            }
            b')' | b']' | b'}' => {
                if protected == stack.len() {
                    protected = 0;
                    mask[start] = c
                }
                if stack.pop().map(|x| x.0) != Some(c) {
                    return Err(error(start, "mismatched delimiter"));
                }
                pending = false
            }
            b'#' => pending = true,
            b'!' => {
                // Only a macro path (or an inner attribute) makes the next
                // group opaque. Unary negation must not hide a branch body.
                let before = mask[..start].trim_ascii_end();
                let name = before
                    .rsplit(|c| !c.is_ascii_alphanumeric() && *c != b'_')
                    .next()
                    .unwrap_or_default();
                pending = before.ends_with(b"#")
                    || (!name.is_empty()
                        && !matches!(
                            name,
                            b"if" | b"while" | b"match" | b"return" | b"break" | b"in" | b"else"
                        ));
            }
            _ if !c.is_ascii_alphanumeric() && c != b'_' => pending = false,
            _ => {}
        }
    }
    if let Some((_, at)) = stack.pop() {
        return Err(error(at, "unclosed delimiter"));
    }
    Ok(mask)
}

mod layout;
mod tokens;
pub fn transpile(s: &str) -> Result<TranspiledSource, Vec<Diagnostic>> {
    if s.len() > 16 * 1024 * 1024 {
        return Err(error(0, "source exceeds 16 MiB"));
    }
    let mut changes = Changes::new();
    let mask = lex(s, &mut changes)?;
    layout::blocks(s, &mask, &mut changes)?;
    changes.sort_by_key(|(r, _)| (r.start, !r.is_empty()));
    let mut source = String::new();
    let mut map = vec![];
    let mut last = 0;
    changes.push((s.len()..s.len(), String::new()));
    for (r, replacement) in changes {
        if r.start < last {
            return Err(error(r.start, "move comment to separate line"));
        }
        let a = source.len();
        source.push_str(&s[last..r.start]);
        if last < r.start {
            map.push((a..source.len(), last..r.start))
        }
        last = r.end;
        let a = source.len();
        source.push_str(&replacement);
        if a < source.len() {
            map.push((a..source.len(), r))
        }
    }
    Ok(TranspiledSource { source, map })
}
