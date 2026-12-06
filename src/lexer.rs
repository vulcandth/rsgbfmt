//! Locate comments and protect lexical constructs that can span physical lines.
//! All positions index ASCII delimiter bytes, even in UTF-8 source.

#[derive(Clone, Copy, Default)]
enum Mode {
    #[default]
    Code,
    BlockComment,
    Quoted {
        delimiter: u8,
        triple: bool,
        raw: bool,
    },
}

#[derive(Default)]
pub(crate) struct Lexer {
    mode: Mode,
    continued: bool,
}

pub(crate) struct Code {
    pub end: usize,
    pub contains_literal: bool,
    pub expansion: bool,
}

fn continuation(tail: &[u8]) -> bool {
    let first = tail.iter().find(|&&b| !matches!(b, b' ' | b'\t'));
    matches!(first, None | Some(b';'))
}

impl Lexer {
    /// A keyword at the beginning of this line belongs to a new statement,
    /// even if the rest of the statement contains a protected macro escape.
    pub(crate) fn starts_statement(&self) -> bool {
        matches!(self.mode, Mode::Code) && !self.continued
    }

    /// Return the editable code prefix length, or protect the entire line.
    pub(crate) fn scan(&mut self, line: &str) -> Option<Code> {
        let mut protected = std::mem::take(&mut self.continued) || !matches!(self.mode, Mode::Code);
        let mut contains_literal = false;
        let mut expansion = false;
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let tail = &bytes[i..];
            let byte = tail[0];
            match self.mode {
                Mode::BlockComment => {
                    if tail.starts_with(b"*/") {
                        self.mode = Mode::Code;
                        i += 2;
                        continue;
                    }
                }
                Mode::Quoted {
                    delimiter,
                    triple,
                    raw,
                } => {
                    if byte == b'\\' && !raw {
                        if continuation(&tail[1..]) {
                            self.continued = true;
                            return None;
                        }
                        i += 2;
                        continue;
                    }
                    if byte == delimiter && (!triple || tail.starts_with(b"\"\"\"")) {
                        self.mode = Mode::Code;
                        i += if triple { 3 } else { 1 };
                        continue;
                    }
                }
                Mode::Code => match byte {
                    b';' => {
                        return (!protected).then_some(Code {
                            end: i,
                            contains_literal,
                            expansion,
                        });
                    }
                    b'/' if tail.starts_with(b"/*") => {
                        protected = true;
                        self.mode = Mode::BlockComment;
                        i += 2;
                        continue;
                    }
                    b'"' | b'\'' => {
                        let triple = tail.starts_with(b"\"\"\"");
                        contains_literal = true;
                        protected |= triple;
                        self.mode = Mode::Quoted {
                            delimiter: byte,
                            triple,
                            raw: byte == b'"' && i > 0 && bytes[i - 1] == b'#',
                        };
                        i += if triple { 3 } else { 1 };
                        continue;
                    }
                    b'\\' => {
                        expansion = true;
                        if continuation(&tail[1..]) {
                            self.continued = true;
                            return None;
                        }
                        i += 2;
                        continue;
                    }
                    b'{' | b'}' => expansion = true,
                    b':' if tail.starts_with(b"::") => protected = true,
                    _ => {}
                },
            }
            i += 1;
        }
        // An ordinary unterminated quote ends at the physical newline.
        if matches!(self.mode, Mode::Quoted { triple: false, .. }) {
            self.mode = Mode::Code;
        }
        (!protected).then_some(Code {
            end: bytes.len(),
            contains_literal,
            expansion,
        })
    }
}
