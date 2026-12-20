//! Significant tokens after literal/comment masking. A delimited group is one
//! token to its parent and has its own list of physical lines. Building the
//! arena iteratively keeps deeply nested Rust token trees off the call stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Token {
    Word,
    Integer,
    Float,
    Dot,
    Range,
    Path,
    Arrow,
    Assign,
    Arm,
    And,
    Or,
    Pipe,
    Operator,
    Star,
    Semicolon,
    Comma,
    Block,
    Group,
    Other,
}
fn token(b: &[u8], field: bool) -> (Token, usize) {
    use Token::*;
    let ident = |x: &u8| x.is_ascii_alphabetic() || *x == b'_';
    if b[0].is_ascii_digit() {
        let mut i = b
            .iter()
            .take_while(|&&c| c.is_ascii_digit() || c == b'_')
            .count();
        let mut float = false;
        if !field
            && b.get(i) == Some(&b'.')
            && b.get(i + 1) != Some(&b'.')
            && !b.get(i + 1).is_some_and(ident)
        {
            float = true;
            i += 1;
            while b.get(i).is_some_and(|c| c.is_ascii_digit() || *c == b'_') {
                i += 1
            }
        }
        if matches!(b.get(i), Some(b'e' | b'E')) {
            float = true;
            i += 1;
            if matches!(b.get(i), Some(b'+' | b'-')) {
                i += 1
            }
        }
        let suffix = i;
        while b.get(i).is_some_and(|c| ident(c) || c.is_ascii_digit()) {
            i += 1
        }
        return (
            if float || matches!(&b[suffix..i], b"f32" | b"f64") {
                Float
            } else {
                Integer
            },
            i,
        );
    }
    if ident(&b[0]) {
        return (
            Word,
            b.iter()
                .take_while(|c| ident(c) || c.is_ascii_digit())
                .count(),
        );
    }
    match b {
        [b'.', b'.', b'=', ..] => (Range, 3),
        [b'.', b'.', ..] => (Range, 2),
        [b':', b':', ..] => (Path, 2),
        [b'-', b'>', ..] => (Arrow, 2),
        [b'=', b'>', ..] => (Arm, 2),
        [b'&', b'&', ..] => (And, 2),
        [b'|', b'|', ..] => (Or, 2),
        [b'=' | b'!' | b'<' | b'>', b'=', ..] => (Operator, 2),
        [
            b'+' | b'-' | b'/' | b'*' | b'%' | b'^' | b'&' | b'|',
            b'=',
            ..,
        ] => (Assign, 2),
        _ => (
            match b[0] {
                b'|' => Pipe,
                b'.' => Dot,
                b'=' => Assign,
                b';' => Semicolon,
                b',' => Comma,
                b'*' => Star,
                b'+' | b'-' | b'/' | b'%' | b'&' | b'^' => Operator,
                _ => Other,
            },
            1,
        ),
    }
}

pub(super) struct Line {
    pub start: usize,
    pub end: usize,
    pub next: usize,
    pub indent: usize,
    pub code: String,
    pub first: Token,
    pub last: Token,
    pub previous: Token,
    // Child scope index and position in the condensed header.
    pub groups: Vec<(usize, usize)>,
}
impl Line {
    pub fn join(&mut self, rhs: Line) {
        let offset = self.code.len() + 1;
        self.groups
            .extend(rhs.groups.into_iter().map(|(id, at)| (id, at + offset)));
        self.code.push(' ');
        self.code.push_str(&rhs.code);
        self.end = rhs.end;
        self.next = rhs.next;
        self.last = rhs.last;
        self.previous = rhs.previous;
    }
}

#[derive(Default)]
pub(super) struct Scope {
    pub lines: Vec<Line>,
    parent: usize,
    pub open: u8,
}
pub(super) fn scan(s: &str, mask: &[u8]) -> Vec<Scope> {
    let mut scopes = vec![Scope::default()];
    let mut current = 0;
    let mut start = 0;
    let mut indent = 0;
    let mut i = 0;
    while i < mask.len() {
        let c = mask[i];
        if s.as_bytes()[i] == b'\n' {
            if c != 1
                && let Some(line) = scopes[current].lines.last_mut()
                && line.next == 0
            {
                line.next = i + 1
            }
            start = i + 1;
            indent = 0;
            i += 1;
            continue;
        }
        if c <= b' ' {
            if i == start + indent && matches!(s.as_bytes()[i], b' ' | b'\t') {
                indent += 1
            }
            i += 1;
            continue;
        }
        if b")]}".contains(&c) {
            if let Some(line) = scopes[current].lines.last_mut()
                && line.next == 0
            {
                line.next = i
            }
            current = scopes[current].parent;
            let line = scopes[current].lines.last_mut().unwrap();
            line.code.push(c as char);
            line.end = i + 1;
            i += 1;
            continue;
        }
        let child = scopes.len();
        let lines = &mut scopes[current].lines;
        let fresh = lines.last().is_none_or(|l| l.next != 0);
        let group = b"([{".contains(&c);
        let (kind, len) = if group {
            (
                if c == b'{' {
                    Token::Block
                } else {
                    Token::Group
                },
                1,
            )
        } else {
            token(
                &mask[i..],
                !fresh && lines.last().unwrap().last == Token::Dot,
            )
        };
        if fresh {
            lines.push(Line {
                start,
                end: i,
                next: 0,
                indent,
                code: String::new(),
                groups: vec![],
                first: kind,
                last: Token::Other,
                previous: Token::Other,
            })
        }
        let index = lines.len() - 1;
        let line = &mut lines[index];
        if i > line.end {
            line.code.push(' ')
        }
        let at = line.code.len();
        line.code
            .push_str(std::str::from_utf8(&mask[i..i + len]).unwrap());
        line.previous = line.last;
        line.last = kind;
        line.end = i + len;
        if group {
            line.groups.push((child, at));
            scopes.push(Scope {
                parent: current,
                open: c,
                lines: vec![],
            });
            current = scopes.len() - 1;
        }
        i += len;
    }
    if let Some(line) = scopes[0].lines.last_mut()
        && line.next == 0
    {
        line.next = s.len()
    }
    scopes
}
