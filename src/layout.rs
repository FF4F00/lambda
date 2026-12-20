use super::{Changes, Diagnostic, error};
use std::ops::Range;

use super::tokens::{self, Line, Token};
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
fn continued(left: &Line, right: &Line) -> bool {
    use Token::*;
    let (a, b) = (left.code.as_str(), right.code.as_str());
    if left.last == Semicolon || left.last == Comma && !a.contains(" where ") && !a.contains('<') {
        return false;
    }
    if word(a) == "for" && a.split_whitespace().next_back() == Some("in") {
        return true;
    }
    if right.first == Block
        && left.last != Block
        && kind(a).is_some()
        && left.last != Assign
        && !a.ends_with(':')
    {
        return true;
    }
    if right.indent >= left.indent
        && word(b) == "else"
        && (left.last == Block || item(a) == "let")
        && !a.ends_with(':')
    {
        return true;
    }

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

    matches!(right.first, And | Arrow)
        || right.first == Dot && right.indent >= left.indent
        || right.first == Range && right.indent > left.indent && kind(a).is_none()
        || right.first == Pipe && !a.contains("=>") && right.indent == left.indent
        || right.first == Or && (word(a) == "if" || right.indent > left.indent)
        || matches!(left.last, Dot | Path | Arrow | Operator | And)
        || left.last == Star && left.previous != Path
        || right.indent > left.indent && matches!(right.first, Operator | Star) && kind(a).is_none()
}
// A braced group can own statements, arms or items. Grouping, fields,
// patterns, imports and macro payloads do not infer separators.
fn explicit(head: &str, open: u8) -> Option<Kind> {
    if open != b'{' {
        return Some(Kind::Arguments);
    }
    let head = head.trim_end();
    if item(head) == "use" || head.ends_with("::") {
        return None;
    }

    if head.is_empty() {
        return Some(Kind::Statements);
    }
    if head.ends_with("else")
        || head.ends_with("=>")
        || head.ends_with('|')
        || head.ends_with('=')
        || head.ends_with(" move")
        || matches!(head, "return" | "break" | "async" | "unsafe" | "const")
    {
        return Some(Kind::Statements);
    }
    kind(head).filter(|k| *k != Kind::Fields)
}

#[derive(PartialEq, Clone, Copy)]
enum Initializer {
    Expression,
    Explicit,
    Implicit,
}

fn initializer(header: &Line, body: &[Line]) -> Initializer {
    let rhs = &body[0];

    if matches!(word(&header.code), "if" | "while" | "else") {
        return Initializer::Expression;
    }
    if word(&rhs.code) == "let" {
        return Initializer::Implicit;
    }
    // A peer statement belongs to the same initializer. Indented descendants
    // and an attached else are part of the first expression.
    for line in &body[1..] {
        if line.indent <= header.indent {
            break;
        }
        if line.indent == rhs.indent && word(&line.code) != "else" {
            return Initializer::Implicit;
        }
    }
    if rhs.first == Token::Block {
        Initializer::Explicit
    } else {
        Initializer::Expression
    }
}

fn logical(physical: Vec<Line>) -> Vec<Line> {
    let mut lines: Vec<Line> = vec![];
    for line in physical {
        if let Some(last) = lines.last_mut()
            && continued(last, &line)
        {
            last.join(line)
        } else {
            lines.push(line)
        }
    }
    let mut iter = lines.into_iter();
    let mut out = vec![];
    while let Some(mut line) = iter.next() {
        if line.last == Token::Assign
            && !iter.as_slice().is_empty()
            && initializer(&line, iter.as_slice()) != Initializer::Implicit
        {
            line.join(iter.next().unwrap());
        }
        if let Some(last) = out.last_mut()
            && continued(last, &line)
        {
            last.join(line)
        } else {
            out.push(line)
        }
    }
    out
}
#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Arguments,
    Items,
    Declarations,
    Statements,
    Fields,
    Arms,
}
// A compact syntax tree in postorder. Child indices reference the same
// arena, so neither parsing nor emitting depends on the Rust call stack.
enum Delimiter {
    Explicit,
    Implicit {
        open: Range<usize>,
        close: usize,
        indent: usize,
    },
}
enum Node {
    Statement {
        end: usize,
        separator: &'static str,
    },
    Block {
        delimiter: Delimiter,
        children: Range<usize>,
        suffix: &'static str,
    },
}
struct Frame {
    open: Range<usize>,
    first_child: usize,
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
        if h.ends_with('}')
            && h.split_once("=>").is_some_and(|(_, rhs)| {
                matches!(
                    word(rhs.trim()),
                    "" | "if" | "match" | "loop" | "unsafe" | "async"
                )
            })
        {
            return "";
        }
        return ",";
    }
    let h = h.rsplit(';').next().unwrap().trim();
    match item(h) {
        "let" | "use" | "static" | "type" => ";",
        "const" if h.contains('=') && !h.contains("fn ") => ";",
        "mod" | "fn" | "struct" | "const" if !h.ends_with('}') => ";",
        _ if parent == Kind::Statements
            && !tail
            && (!h.ends_with('}')
                || (h.contains(" = ") && !matches!(word(h), "if" | "while" | "match" | "for"))) =>
        {
            ";"
        }
        _ => "",
    }
}
pub(super) fn blocks(s: &str, mask: &[u8], changes: &mut Changes) -> Result<(), Vec<Diagnostic>> {
    let mut scopes = tokens::scan(s, mask);
    let mut nodes = Vec::new();
    // Determine a child's grammar from the entire logical header, including
    // any receiver chain, condition, return type or where clause.
    let mut roles = vec![None; scopes.len()];
    roles[0] = Some(Kind::Items);
    for i in 0..scopes.len() {
        if scopes[i].lines.is_empty() {
            continue;
        }
        let lines = logical(std::mem::take(&mut scopes[i].lines));
        for line in &lines {
            for &(child, at) in &line.groups {
                roles[child] = explicit(&line.code[..at], scopes[child].open);
            }
        }
        let Some(parent) = roles[i] else { continue };
        let first = nodes.len();
        parse(s, mask, lines, parent, &mut nodes)?;
        nodes.push(Node::Block {
            delimiter: Delimiter::Explicit,
            children: first..nodes.len(),
            suffix: "",
        });
    }
    emit(s, nodes, changes);
    Ok(())
}

fn emit(s: &str, nodes: Vec<Node>, changes: &mut Changes) {
    let nl = if s.contains("\r\n") { "\r\n" } else { "\n" };
    for (index, node) in nodes.into_iter().enumerate() {
        match node {
            Node::Statement { end, separator } => {
                if !separator.is_empty() {
                    changes.push((end..end, separator.into()))
                }
            }
            Node::Block {
                delimiter,
                children,
                suffix,
            } => {
                debug_assert!(children.end == index);
                if let Delimiter::Implicit {
                    open,
                    close,
                    indent,
                } = delimiter
                {
                    changes.push((open, " {".into()));
                    let padding = " ".repeat(indent);
                    let brace = if s[..close].ends_with('\n') {
                        format!("{padding}}}{suffix}{nl}")
                    } else {
                        format!("{nl}{padding}}}{suffix}")
                    };
                    changes.push((close..close, brace));
                }
            }
        }
    }
}
fn parse(
    s: &str,
    mask: &[u8],
    lines: Vec<Line>,
    root: Kind,
    nodes: &mut Vec<Node>,
) -> Result<(), Vec<Diagnostic>> {
    let mut branch = None;
    let mut stack: Vec<Frame> = vec![];
    for (i, line) in lines.iter().enumerate() {
        let next = lines.get(i + 1);
        let indent = line.indent;
        let parent = stack.last().map_or(root, |f| f.kind);
        let text = &line.code;
        let label = text.ends_with(':') && expression(text).is_empty() && text.contains('\'');
        let h = if label {
            text
        } else {
            text.strip_suffix(':').unwrap_or(text).trim_end()
        };
        let block = if line.last == Token::Block || line.last == Token::Semicolon {
            None
        } else {
            kind(h)
        };
        let colon = h.len() != text.len() && block.is_some();
        let deeper = next.is_some_and(|n| n.indent > indent);
        if parent == Kind::Arguments && !(deeper && block.is_some()) {
            continue;
        }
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

            let suffix = if parent == Kind::Arguments {
                ""
            } else if parent == Kind::Arms {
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
                open: at..line.end,
                first_child: nodes.len(),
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
                || line.last == Token::Assign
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
        nodes.push(Node::Statement {
            end: line.end,
            separator: sep,
        });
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
            let frame = stack.pop().unwrap();
            let suffix = if chained || next.is_some_and(|n| n.code == ";") {
                ""
            } else {
                frame.suffix
            };
            nodes.push(Node::Block {
                delimiter: Delimiter::Implicit {
                    open: frame.open,
                    close: boundary,
                    indent: frame.base,
                },
                children: frame.first_child..nodes.len(),
                suffix,
            });
            if chained {
                break;
            }
        }
    }
    Ok(())
}
