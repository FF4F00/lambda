use super::{Changes, Diagnostic, error};

struct Line {
    start: usize,
    end: usize,
    next: usize,
    indent: usize,
    code: String,
}
fn word(s: &str) -> &str {
    s.split(|c: char| !c.is_alphanumeric() && c != '_')
        .next()
        .unwrap_or("")
}
fn item(mut s: &str) -> &str {
    while let Some((part, rest)) = s.split_once(char::is_whitespace) {
        if part == "const" && rest.trim_start().starts_with("fn ") {
            return "fn";
        }
        if !matches!(part, "pub" | "pub()" | "async" | "unsafe" | "default") {
            break;
        }
        s = rest.trim_start()
    }
    word(s)
}
fn continued(a: &str, b: &str) -> bool {
    let declaration = matches!(
        item(a),
        "fn" | "struct" | "union" | "enum" | "impl" | "trait" | "type" | "const" | "extern"
    );
    if declaration && !a.ends_with(['}', ';']) {
        if b == "where" || b.starts_with("where ") || b == "{}" || a.ends_with("where") {
            return true;
        }
        if (a.ends_with(',') || a.ends_with(':') || b.starts_with('>'))
            && a.contains('<')
            && a.matches('<').count() > a.matches('>').count()
        {
            return true;
        }
        if a.ends_with('<')
            || a.ends_with(',')
                && a.contains(" where ")
                && b.split_once(':').is_some_and(|(name, bounds)| {
                    !bounds.starts_with(':') && !name.trim().contains(char::is_whitespace)
                })
        {
            return true;
        }
    }

    b.starts_with("&&")
        || b.starts_with("|| ")
        || b.starts_with('.') && !b.starts_with("..")
        || !a.ends_with("::*") && a.ends_with(['+', '-', '/', '*', '.', '&'])
        || a.ends_with("::")
        || a.ends_with("->")
}
// Keep offsets in the source. Only the classification string collapses
// balanced Rust token trees, including macro and attribute payloads.
fn lines(s: &str, mask: &[u8]) -> Vec<Line> {
    let mut lines: Vec<Line> = vec![];
    let mut start = 0;
    let mut depth = 0usize;
    let mut code = String::new();
    for (pos, line) in s.split_inclusive('\n').scan(0, |offset, line| {
        let p = *offset;
        *offset += line.len();
        Some((p, line))
    }) {
        let next = pos + line.len();
        if code.is_empty() {
            start = pos
        }
        let bytes = &mask[pos..next];
        for &c in bytes {
            if b")]}".contains(&c) {
                depth = depth.saturating_sub(1)
            }
            if depth == 0 && c > 2 {
                code.push(c as char)
            }
            if b"([{".contains(&c) {
                depth += 1
            }
        }
        if depth != 0 || mask.get(next) == Some(&1) {
            continue;
        }
        let text = code.trim();
        if !text.is_empty() {
            let indent = s[start..next]
                .bytes()
                .take_while(|c| matches!(c, b' ' | b'\t'))
                .count();
            let end = pos + bytes.iter().rposition(|&x| x > b' ').unwrap_or(0) + 1;
            if let Some(last) = lines.last_mut()
                && (continued(&last.code, text)
                    || indent > last.indent
                        && (text.starts_with("+ ")
                            || text.starts_with("- ")
                            || text.starts_with("/ ")
                            || text.starts_with("* "))
                        && kind(&last.code).is_none())
            {
                last.code.push(' ');
                last.code.push_str(text);
                last.end = end;
                last.next = next;
            } else {
                lines.push(Line {
                    start,
                    end,
                    next,
                    indent,
                    code: text.into(),
                })
            }
        }
        code.clear();
    }
    lines
}

#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Items,
    Declarations,
    Statements,
    Fields,
    Arms,
}
struct Frame {
    branch: bool,
    alignment: Option<usize>,
    base: usize,
    body: usize,
    kind: Kind,
    suffix: &'static str,
}
fn expression(h: &str) -> &str {
    if matches!(word(h), "if" | "while" | "for" | "match" | "else") {
        return h;
    }
    let rhs = h
        .split_once("=>")
        .or_else(|| h.split_once('='))
        .map_or(h, |(_, r)| r.trim());
    if rhs.starts_with('\'')
        && let Some((_, body)) = rhs.split_once(':')
    {
        return body.trim();
    }
    rhs
}
fn kind(h: &str) -> Option<Kind> {
    let rhs = expression(h);
    if item(h) == "extern" {
        return Some(if h.contains("fn ") {
            Kind::Statements
        } else {
            Kind::Declarations
        });
    }
    if item(h) == "trait" {
        return Some(Kind::Declarations);
    }
    if matches!(item(h), "mod" | "impl") {
        return Some(Kind::Items);
    }
    if matches!(
        word(rhs),
        "if" | "while" | "loop" | "for" | "unsafe" | "async" | "const"
    ) || rhs.is_empty()
        || h.ends_with(" else")
        || h.ends_with('|')
        || h.ends_with("=>")
        || h.ends_with(":")
        || h.contains("| ->")
    {
        return Some(Kind::Statements);
    }
    if word(rhs) == "match" {
        return Some(Kind::Arms);
    }

    match item(h) {
        "fn" if h.contains("()") => Some(Kind::Statements),
        "if" | "else" | "loop" | "while" | "for" => Some(Kind::Statements),
        "struct" | "enum" | "union" => Some(Kind::Fields),

        "match" => Some(Kind::Arms),
        _ if h.contains("= match ") => Some(Kind::Arms),
        _ => None,
    }
}
fn separator(h: &str, parent: Kind, tail: bool) -> &'static str {
    if h.ends_with(':') || h.ends_with([';', ',']) || h.starts_with('#') || parent == Kind::Fields {
        return "";
    }
    if parent == Kind::Arms {
        return ",";
    }
    match item(h) {
        "let" | "use" | "static" | "type" => ";",
        "const" if h.contains('=') && !h.contains("fn ") => ";",
        "mod" | "fn" | "struct" | "const" if !h.ends_with('}') => ";",
        _ if parent == Kind::Statements && !tail && (!h.ends_with('}') || h.contains(" = ")) => ";",
        _ => "",
    }
}
pub(super) fn blocks(s: &str, mask: &[u8], changes: &mut Changes) -> Result<(), Vec<Diagnostic>> {
    let nl = if s.contains("\r\n") { "\r\n" } else { "\n" };
    let lines = lines(s, mask);
    let mut branch = None;
    let mut stack: Vec<Frame> = vec![];
    for (i, line) in lines.iter().enumerate() {
        let next = lines.get(i + 1);
        let indent = line.indent;
        let parent = stack.last().map_or(Kind::Items, |f| f.kind);
        let text = &line.code;
        let label = text.ends_with(':') && expression(text).is_empty() && text.contains('\'');
        let h = if label {
            text
        } else {
            text.strip_suffix(':').unwrap_or(text).trim_end()
        };
        let block = kind(h);
        let colon = h.len() != text.len() && block.is_some();
        let deeper = next.is_some_and(|n| n.indent > indent);
        if (!stack.is_empty() || deeper || colon)
            && s[line.start..line.start + indent].contains('\t')
        {
            return Err(error(line.start, "use spaces for indentation"));
        }
        if word(h) == "else" && branch.is_none() && (i == 0 || !lines[i - 1].code.ends_with('}')) {
            return Err(error(line.start + indent, "else without matching if"));
        }
        if colon && !deeper {
            return Err(error(line.end - 1, "expected indented body"));
        }
        if deeper && let Some(kind) = block {
            let at = line.end - usize::from(colon);
            changes.push((at..line.end, " {".into()));
            let suffix = if parent == Kind::Arms {
                ","
            } else if matches!(item(h), "let" | "static" | "type")
                || (h.contains('=')
                    && !matches!(
                        word(h),
                        "if" | "while" | "for" | "match" | "else" | "fn" | "impl" | "trait"
                    )
                    && !h.contains("fn "))
            {
                ";"
            } else {
                ""
            };
            let (base, suffix, alignment) = branch.take().unwrap_or((indent, suffix, None));
            stack.push(Frame {
                branch: word(expression(h)) == "if" || h.starts_with("else if "),
                alignment,
                base,
                body: next.unwrap().indent,
                kind,
                suffix,
            });
            continue;
        }
        if !deeper
            && !text.ends_with([';', '}'])
            && (matches!(item(h), "enum" | "trait" | "impl" | "union")
                || matches!(word(h), "if" | "while" | "for" | "loop" | "match" | "else")
                || h.ends_with("=>")
                || h.ends_with('=')
                || (item(h) == "fn" && parent != Kind::Declarations))
        {
            return Err(error(line.end, "missing block body"));
        }
        if deeper {
            return Err(error(
                next.unwrap().start,
                "unexpected indentation or ambiguous continuation",
            ));
        }
        let tail = next.is_none_or(|n| n.indent < indent);
        let sep = branch
            .take()
            .map_or_else(|| separator(text, parent, tail), |(_, suffix, _)| suffix);
        if !sep.is_empty() {
            changes.push((line.end..line.end, sep.into()))
        }
        let mut close = String::new();
        let boundary = if mask[line.next - 1] == 2 {
            line.end
        } else {
            line.next
        };
        while let Some(f) = stack.last() {
            if next.is_some_and(|n| n.indent >= f.body) {
                break;
            }
            let chained =
                next.is_some_and(|n| f.branch && n.indent >= f.base && word(&n.code) == "else");
            if chained {
                let at = next.unwrap();
                if f.alignment.is_some_and(|a| a != at.indent) {
                    return Err(error(at.start + at.indent, "inconsistent else alignment"));
                }
                branch = Some((f.base, f.suffix, Some(at.indent)));
            } else if let Some(n) = next
                && n.indent > f.base
            {
                return Err(error(n.start + n.indent, "inconsistent dedent"));
            }
            if !close.is_empty() || !s[..boundary].ends_with('\n') {
                close.push_str(nl)
            }
            close.push_str(&" ".repeat(f.base));
            close.push('}');
            if !chained && !next.is_some_and(|n| n.code == ";") {
                close.push_str(f.suffix)
            }
            stack.pop();
            if chained {
                break;
            }
        }
        if !close.is_empty() {
            if s[..boundary].ends_with('\n') {
                close.push_str(nl)
            }
            changes.push((boundary..boundary, close))
        }
    }
    Ok(())
}
