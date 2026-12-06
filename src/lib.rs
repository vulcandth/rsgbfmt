//! Source-to-source formatting for RGBASM.
mod config;
mod lexer;

pub use config::{Case, Config, Indent};
use lexer::Lexer;

const BLANK: [char; 2] = [' ', '\t'];
const INSTRUCTIONS: &[&str] = &[
    "adc", "add", "and", "bit", "call", "ccf", "cp", "cpl", "daa", "dec", "di", "ei", "halt",
    "inc", "jp", "jr", "ld", "ldd", "ldh", "ldi", "nop", "or", "pop", "push", "res", "ret", "reti",
    "rl", "rla", "rlc", "rlca", "rr", "rra", "rrc", "rrca", "rst", "sbc", "scf", "set", "sla",
    "sra", "srl", "stop", "sub", "swap", "xor",
];
const STRUCTURAL: &[&str] = &[
    "section",
    "include",
    "incbin",
    "macro",
    "endm",
    "def",
    "redef",
    "purge",
    "export",
    "pushs",
    "pops",
    "load",
    "endl",
    "union",
    "nextu",
    "endu",
    "endsection",
];
const DATA: &[&str] = &["db", "dw", "dl", "ds"];
const CONTROL: &[&str] = &[
    "if", "elif", "else", "endc", "rept", "for", "endr", "shift", "break",
];
const REGISTERS: &[&str] = &[
    "a", "b", "c", "d", "e", "h", "l", "af", "bc", "de", "hl", "sp", "hli", "hld", "hl+", "hl-",
    "z", "nz", "nc", "!z", "!c", "!nz", "!nc",
];

fn indent(config: &Config, original: &str, out: &mut String) {
    match config.indent {
        Indent::Tabs => out.push('\t'),
        Indent::Spaces => out.extend(std::iter::repeat_n(' ', usize::from(config.indent_width))),
        Indent::Preserve => out.push_str(original),
    }
}

fn is_hex(text: &str) -> bool {
    text.strip_prefix('$')
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'_'))
}

fn operand(text: &str, config: &Config, out: &mut String) {
    let inner = text.strip_prefix('[').and_then(|s| s.strip_suffix(']'));
    let value = inner.unwrap_or(text);
    if inner.is_some() {
        out.push('[');
    }
    if REGISTERS.iter().any(|r| value.eq_ignore_ascii_case(r)) {
        config.instruction_case.write(value, out);
    } else if is_hex(value) {
        config.hex_case.write(value, out);
    } else {
        out.push_str(value);
    }
    if inner.is_some() {
        out.push(']');
    }
}

fn format_line(line: &str, scan: lexer::Code, config: &Config, out: &mut String) {
    let end = scan.end;
    let code = line[..end].trim_end_matches(BLANK);
    let statement = code.trim_start_matches(BLANK);
    let leading = &code[..code.len() - statement.len()];
    let (head, rest) = statement.split_at(statement.find(BLANK).unwrap_or(statement.len()));
    let key = head.to_ascii_lowercase();

    if INSTRUCTIONS.contains(&key.as_str()) {
        indent(config, leading, out);
        config.instruction_case.write(head, out);
        if !rest.is_empty() {
            let gap = usize::from(config.operand_column)
                .saturating_sub(head.len())
                .max(1);
            out.extend(std::iter::repeat_n(' ', gap));
            let args = rest.trim_start_matches(BLANK);
            // A function call can take a symbol name as an argument. Keep its
            // expression intact, including commas inside the parentheses.
            if scan.contains_literal
                || args.contains(['(', ')'])
                || args
                    .split(',')
                    .any(|arg| arg.trim_matches(BLANK).is_empty())
            {
                out.push_str(args);
            } else {
                for (index, arg) in args.split(',').enumerate() {
                    if index != 0 {
                        out.push_str(if config.space_after_comma { ", " } else { "," });
                    }
                    operand(arg.trim_matches(BLANK), config, out);
                }
            }
        }
    } else if DATA.contains(&key.as_str()) {
        indent(config, leading, out);
        config.data_case.write(head, out);
        if !scan.contains_literal && rest.split(',').all(|arg| is_hex(arg.trim_matches(BLANK))) {
            config.hex_case.write(rest, out);
        } else {
            out.push_str(rest);
        }
    } else if STRUCTURAL.contains(&key.as_str()) || CONTROL.contains(&key.as_str()) {
        out.push_str(leading);
        let case = if CONTROL.contains(&key.as_str()) {
            config.control_case
        } else {
            config.directive_case
        };
        case.write(head, out);
        out.push_str(rest);
    } else {
        out.push_str(line);
        return;
    }
    if end < line.len() {
        // Retain the author's separator and the complete inline comment.
        out.push_str(&line[code.len()..]);
    }
}

/// Format UTF-8 RGBASM source. Preserve its BOM, physical line endings and
/// final newline status. Unrecognized statements are copied verbatim.
pub fn format_source(source: &str, config: &Config) -> String {
    let mut out = String::with_capacity(source.len());
    let mut lexer = Lexer::default();
    let body = source.strip_prefix('\u{feff}').unwrap_or(source);
    out.push_str(&source[..source.len() - body.len()]);
    for physical in body.split_inclusive('\n') {
        let line = physical
            .strip_suffix("\r\n")
            .or_else(|| physical.strip_suffix('\n'))
            .unwrap_or(physical);
        if line.contains('\r') {
            // CR-only files need physical-line scanning of their own.
            return source.to_owned();
        }
        if let Some(scan) = lexer.scan(line) {
            format_line(line, scan, config, &mut out);
        } else {
            out.push_str(line);
        }
        out.push_str(&physical[line.len()..]);
    }
    out
}
