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

fn lex(s: &str) -> Result<Vec<u8>, Vec<Diagnostic>> {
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
                mask[start] = b'X';
                mask[i - 1] = b'X'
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
            b'!' | b'#' => pending = true,
            _ if !c.is_ascii_alphanumeric() && c != b'_' => pending = false,
            _ => {}
        }
    }
    if let Some((_, at)) = stack.pop() {
        return Err(error(at, "unclosed delimiter"));
    }
    Ok(mask)
}

fn blocks(s: &str, mask: &[u8], changes: &mut Changes) -> Result<(), Vec<Diagnostic>> {
    let mut pos = 0;
    let mut open = None;
    for line in s.split_inclusive('\n') {
        let start = pos;
        pos += line.len();
        let code = std::str::from_utf8(&mask[start..pos]).unwrap().trim_end();
        if code.is_empty() {
            continue;
        }
        if let Some(at) = open.take() {
            if !code.starts_with(' ') {
                return Err(error(at, "expected indented body"));
            }
            changes.push((s.len()..s.len(), String::from("\n}")))
        }
        if code.starts_with("fn ") && code.ends_with("):") {
            let at = start + code.len() - 1;
            changes.push((at..at + 1, " {".into()));
            open = Some(at)
        }
    }
    if let Some(at) = open {
        return Err(error(at, "missing body"));
    }
    Ok(())
}
pub fn transpile(s: &str) -> Result<TranspiledSource, Vec<Diagnostic>> {
    let mut changes = Changes::new();
    let mask = lex(s)?;
    blocks(s, &mask, &mut changes)?;
    changes.sort_by_key(|(r, _)| r.start);
    let mut source = String::new();
    let mut map = vec![];
    let mut last = 0;
    changes.push((s.len()..s.len(), String::new()));
    for (r, replacement) in changes {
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
