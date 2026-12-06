use crate::BLANK;

pub(crate) fn word(text: &str) -> (&str, &str) {
    text.split_at(text.find(BLANK).unwrap_or(text.len()))
}

pub(crate) fn name(text: &str) -> bool {
    let bare = text.strip_prefix('#').unwrap_or(text);
    bare.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '_' | '.'))
        && bare
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.#@$".contains(&c))
}

/// Consume only a label in the initial statement position. A later double
/// colon is a statement separator and remains the lexer's responsibility.
pub(crate) fn label(text: &str) -> (&str, &str) {
    if text.starts_with(':') && !text.starts_with("::") {
        return text.split_at(1);
    }
    if let Some((symbol, rest)) = text.split_once(':')
        && (name(symbol)
            || (symbol.contains('\\')
                && symbol
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.#@$\\<>".contains(&b))))
    {
        return text.split_at(symbol.len() + 1 + usize::from(rest.starts_with(':')));
    }
    ("", text)
}

pub(crate) struct Definition<'a> {
    pub symbol: &'a str,
    pub operator: &'a str,
    pub value: &'a str,
}

impl<'a> Definition<'a> {
    pub fn parse(args: &'a str) -> Option<Self> {
        let (first, rest) = word(args);
        let (symbol, rest) = if name(first) || first.contains(['{', '\\']) {
            (first, rest)
        } else if let Some(i) = first.find(|c: char| "=+-*/%&|^<>".contains(c)) {
            args.split_at(i)
        } else {
            (first, rest)
        };
        let tail = rest.trim_start_matches(BLANK);
        let (operator, value) = [
            "**=", ">>>=", "<<=", ">>=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "=",
        ]
        .into_iter()
        .find(|op| tail.starts_with(op))
        .map_or_else(|| word(tail), |op| tail.split_at(op.len()));
        if symbol.is_empty() || !definition_operator(operator) {
            return None;
        }
        Some(Self {
            symbol,
            operator,
            value: value.trim_start_matches(BLANK),
        })
    }

    pub fn reservation(&self) -> bool {
        ["rb", "rw", "rl"]
            .iter()
            .any(|s| self.operator.eq_ignore_ascii_case(s))
    }
}

pub(crate) fn definition_operator(word: &str) -> bool {
    matches!(
        word.to_ascii_lowercase().as_str(),
        "equ"
            | "equs"
            | "rb"
            | "rw"
            | "rl"
            | "="
            | "+="
            | "-="
            | "*="
            | "/="
            | "%="
            | "**="
            | "<<="
            | ">>="
            | ">>>="
            | "&="
            | "|="
            | "^="
    )
}

/// Visit outer arguments only. Commas in literals, escapes, memory operands
/// and function calls belong to the expression that contains them.
pub(crate) fn arguments<'a>(text: &'a str, mut visit: impl FnMut(&'a str)) {
    let bytes = text.as_bytes();
    let mut quote: Option<(u8, bool)> = None;
    let mut depth = 0usize;
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if let Some((end, raw)) = quote {
            if c == end {
                quote = None;
            } else if c == b'\\' && !raw {
                i += 1;
            }
        } else {
            match c {
                b'"' | b'\'' => quote = Some((c, c == b'"' && i > 0 && bytes[i - 1] == b'#')),
                b'\\' => i += 1,
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                b',' if depth == 0 => {
                    visit(&text[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
        }
        i += 1;
    }
    visit(&text[start..]);
}
