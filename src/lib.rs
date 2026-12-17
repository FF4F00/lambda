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
                for j in start..i - 1 {
                    if b[j] == b'\n' {
                        mask[j + 1] = 1;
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

fn header(s: &str) -> bool {
    let mut h = s.trim();
    while let Some((word, rest)) = h.split_once(' ') {
        if matches!(
            word,
            "pub"
                | "pub(crate)"
                | "pub(super)"
                | "async"
                | "unsafe"
                | "const"
                | "default"
                | "extern"
        ) {
            h = rest.trim_start()
        } else {
            break;
        }
    }
    let first = h
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .next()
        .unwrap();
    match first {
        "fn" => {
            h.contains(')')
                && !h.ends_with("where")
                && !h.ends_with('+')
                && !h.ends_with("->")
                && !h.contains(" where ")
        }
        "struct" | "enum" | "impl" | "mod" | "trait" => {
            !h.contains(" where ") && (!h.contains('<') || h.ends_with('>') || h.contains(" for "))
        }
        "if" | "while" | "match" | "for" => h.len() > first.len(),
        "else" | "loop" => true,
        _ => h.contains("= match "),
    }
}
fn blocks(s: &str, mask: &[u8], changes: &mut Changes) -> Result<(), Vec<Diagnostic>> {
    let nl = if s.contains("\r\n") { "\r\n" } else { "\n" };
    let mut pos = 0;
    let mut depth = 0usize;
    let mut stack: Vec<(usize, usize, usize)> = vec![];
    let mut pending = None;
    let mut signature = None;
    for line in s.split_inclusive('\n') {
        let start = pos;
        pos += line.len();
        let code = std::str::from_utf8(&mask[start..pos]).unwrap().trim();
        if code.is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
        let leading = code.bytes().take_while(|b| b")]}".contains(b)).count();
        let level = depth.saturating_sub(leading);
        let continuation = mask[start] == 1;
        let colon = code.ends_with(':') && !code.ends_with("::");
        if !continuation
            && (pending.is_some() || !stack.is_empty() || colon)
            && line[..indent].contains('\t')
        {
            return Err(error(start, "use spaces for indentation"));
        }
        if let Some((base, d, at)) = pending.take() {
            if indent <= base || level < d {
                return Err(error(at, "expected indented body"));
            }
            stack.push((base, indent, d))
        }
        let mut close = String::new();
        while let Some(&(base, body, d)) = stack.last() {
            if continuation || depth > d || (level == d && indent >= body) {
                break;
            }
            if level == d && indent > base {
                return Err(error(start, "inconsistent dedent"));
            }
            stack.pop();
            close.push_str(&format!("{}{}{nl}", " ".repeat(base), "}"));
        }
        if !close.is_empty() {
            changes.push((start..start, close))
        }
        if signature.is_none()
            && code.split_whitespace().take(5).any(|w| w == "fn")
            && code.contains('(')
            && !code.contains(')')
        {
            signature = Some((indent, depth))
        }
        for c in code.bytes() {
            match c {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        let sig = signature.filter(|&(_, d)| depth == d && code.contains(')'));
        if sig.is_some() {
            signature = None
        }
        if colon && (sig.is_some() || header(&code[..code.len() - 1])) {
            let at = start + mask[start..pos].iter().rposition(|&c| c == b':').unwrap();
            changes.push((at..at + 1, " {".into()));
            pending = Some((sig.map_or(indent, |x| x.0), depth, at))
        }
    }
    if let Some((_, _, at)) = pending {
        return Err(error(at, "missing body"));
    }
    let mut end = String::new();
    for (base, _, _) in stack.into_iter().rev() {
        if !end.is_empty() || !s.ends_with('\n') {
            end.push_str(nl)
        }
        end.push_str(&" ".repeat(base));
        end.push('}');
    }
    if !end.is_empty() {
        if s.ends_with('\n') {
            end.push_str(nl)
        }
        changes.push((s.len()..s.len(), end))
    }
    Ok(())
}
pub fn transpile(s: &str) -> Result<TranspiledSource, Vec<Diagnostic>> {
    if s.len() > 16 * 1024 * 1024 {
        return Err(error(0, "source exceeds 16 MiB"));
    }
    let mut changes = Changes::new();
    let mask = lex(s, &mut changes)?;
    blocks(s, &mask, &mut changes)?;
    changes.sort_by_key(|(r, _)| r.start);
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
