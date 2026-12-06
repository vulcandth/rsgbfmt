//! Source-to-source formatting for RGBASM.
mod config;
mod layout;
mod lexer;
mod macro_blocks;
mod statement;
mod tables;
use layout::{Kind, Line};
use std::collections::HashSet;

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
    "macro?",
    "align",
    "fragment",
    "charmap",
    "newcharmap",
    "setcharmap",
    "pushc",
    "popc",
    "pusho",
    "popo",
    "opt",
];
const DATA: &[&str] = &["db", "dw", "dl", "ds"];
const CONTROL: &[&str] = &[
    "if",
    "elif",
    "else",
    "endc",
    "rept",
    "rept?",
    "for",
    "for?",
    "endr",
    "shift",
    "break",
    "rsset",
    "rsreset",
    "print",
    "println",
    "fail",
    "fatal",
    "warn",
    "assert",
    "static_assert",
];
const REGISTERS: &[&str] = &[
    "a", "b", "c", "d", "e", "h", "l", "af", "bc", "de", "hl", "sp", "hli", "hld", "hl+", "hl-",
    "z", "nz", "nc", "!z", "!c", "!nz", "!nc",
];

fn indent(config: &Config, original: &str, level: usize, out: &mut String) {
    match config.indent {
        Indent::Tabs => out.extend(std::iter::repeat_n('\t', level)),
        Indent::Spaces => out.extend(std::iter::repeat_n(
            ' ',
            level * usize::from(config.indent_width),
        )),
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

fn spaces(out: &mut String, count: usize) {
    out.extend(std::iter::repeat_n(' ', count));
}

fn directive_args(row: &Line<'_>, scan: &lexer::Code, cfg: &Config, out: &mut String) {
    if row.args.is_empty() {
        return;
    }
    // Preserve existing numeric table padding, while normalizing missing
    // separators and the layout of ordinary directive argument lists.
    if row.kind == Kind::Data && cfg.align_blocks && row.rest.starts_with("  ") {
        out.push_str(&row.rest[..row.rest.len() - row.args.len()]);
    } else {
        out.push(' ');
    }
    if row.kind == Kind::Definition
        && let Some(def) = statement::Definition::parse(row.args)
    {
        out.push_str(def.symbol);
        if let Some(column) = row.column {
            let prefix = row.directive_margin(cfg, usize::from(cfg.indent_width).max(1))
                + row.head.len()
                + 1
                + def.symbol.chars().count();
            spaces(out, column.saturating_sub(prefix).max(1));
        } else {
            out.push(' ');
        }
        out.push_str(def.operator);
        if !def.value.is_empty() {
            spaces(out, row.value_gap);
            out.push_str(def.value);
        }
        return;
    }
    if (scan.expansion && (row.args.contains(['{', '}']) || row.args.contains("\\<")))
        || row.key == "opt"
    {
        out.push_str(row.args);
        return;
    }
    let mut index = 0;
    statement::arguments(row.args, |arg| {
        let position = index;
        index += 1;
        if position > 0 {
            out.push(',');
            if arg.trim_matches(BLANK).is_empty() {
                return;
            }
            if position == 1
                && let Some(gap) = row.table_gap
            {
                spaces(out, gap);
            } else if row.kind == Kind::Data && cfg.align_blocks && arg.starts_with("  ") {
                out.push_str(&arg[..arg.len() - arg.trim_start_matches(BLANK).len()]);
            } else if cfg.space_after_comma {
                out.push(' ');
            }
        }
        let arg = arg.trim_matches(BLANK);
        if row.kind == Kind::Data && is_hex(arg) {
            cfg.hex_case.write(arg, out)
        } else {
            out.push_str(arg);
        }
    });
}

fn format_line(row: &Line<'_>, config: &Config, out: &mut String) {
    if row.scan.is_none() && row.kind != Kind::Macro {
        out.push_str(row.text);
        return;
    }
    let suffix = if row.kind == Kind::Macro || row.suffix.contains(';') {
        row.suffix
    } else {
        ""
    };
    let local = row.label.is_empty()
        && row.head.starts_with('.')
        && statement::name(row.head)
        && row.args.is_empty();
    if row.label.is_empty() && row.kind == Kind::Other && !local {
        out.push_str(row.text);
        return;
    }
    let tab = usize::from(config.indent_width).max(1);
    if !row.label.is_empty() || local {
        indent(config, row.leading, 0, out);
        out.push_str(if local { row.head } else { row.label });
        if local || row.head.is_empty() {
            out.push_str(suffix);
            return;
        }
        let margin = if matches!(config.indent, Indent::Preserve) {
            layout::width(row.leading, tab)
        } else {
            0
        };
        let prefix = margin + row.label.chars().count();
        // Keep existing field padding when only ds preservation is enabled.
        let fallback = if row.kind == Kind::Data && config.preserve_ds_alignment {
            row.old_column(row.head, tab)
        } else {
            0
        };
        spaces(
            out,
            row.column.unwrap_or(fallback).saturating_sub(prefix).max(1),
        );
    } else if matches!(row.kind, Kind::Instruction | Kind::Data | Kind::Macro) {
        if let Some(column) = row.column {
            if matches!(config.indent, Indent::Preserve)
                || layout::width(row.leading, tab) == column
            {
                out.push_str(row.leading)
            } else {
                spaces(out, column);
            }
        } else {
            indent(config, row.leading, row.level, out);
        }
    } else if let Some(level) = row.directive_level {
        indent(config, row.leading, level, out);
        if !matches!(config.indent, Indent::Preserve) {
            indent(config, "", row.extra_margin / tab, out);
            spaces(out, row.extra_margin % tab);
        }
    } else {
        out.push_str(row.leading);
    }

    match row.kind {
        Kind::Instruction => {
            let scan = row.scan.as_ref().expect("editable instruction");
            config.instruction_case.write(row.head, out);
            if !row.args.is_empty() {
                spaces(
                    out,
                    usize::from(config.operand_column)
                        .saturating_sub(row.head.len())
                        .max(1),
                );
                if scan.expansion || scan.contains_literal || row.args.contains(['(', ')']) {
                    out.push_str(row.args);
                } else {
                    for (i, arg) in row.args.split(',').enumerate() {
                        if i != 0 {
                            out.push_str(if config.space_after_comma { ", " } else { "," });
                        }
                        operand(arg.trim_matches(BLANK), config, out);
                    }
                }
            }
        }
        Kind::Macro => {
            out.push_str(row.head);
            if !row.args.is_empty() {
                spaces(out, row.macro_gap);
                out.push_str(row.args);
            }
        }
        Kind::Other => {
            out.push_str(row.head);
            out.push_str(row.rest);
        }
        kind => {
            let case = match kind {
                Kind::Data => config.data_case,
                Kind::Control => config.control_case,
                _ => config.directive_case,
            };
            case.write(row.head, out);
            directive_args(
                row,
                row.scan.as_ref().expect("editable directive"),
                config,
                out,
            );
        }
    }
    out.push_str(suffix);
}

/// Format UTF-8 RGBASM source, retaining the BOM and physical line endings.
pub fn format_source(source: &str, config: &Config) -> String {
    let mut lexer = Lexer::default();
    let mut blocks = layout::Blocks::default();
    let mut lines = Vec::new();
    let tab = usize::from(config.indent_width).max(1);
    let body = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut names: HashSet<&str> = config.macro_names.iter().map(String::as_str).collect();
    for (parent, children) in &config.macro_blocks {
        names.insert(parent);
        names.extend(children.iter().map(String::as_str));
    }
    for physical in body.split_inclusive('\n') {
        let text = physical
            .strip_suffix("\r\n")
            .or_else(|| physical.strip_suffix('\n'))
            .unwrap_or(physical);
        if text.contains('\r') {
            return source.to_owned();
        }
        let mut row = Line::read(text, &physical[text.len()..], &mut lexer);
        blocks.observe(&mut row, config, tab);
        if matches!(row.key.as_str(), "macro" | "macro?") {
            let name = if row.label.is_empty() {
                statement::word(row.args).0
            } else {
                row.label.trim_end_matches(':')
            };
            if statement::name(name) {
                names.insert(name);
            }
        }
        lines.push(row);
    }
    for row in &mut lines {
        row.classify_call(&names);
    }
    macro_blocks::indent_members(&mut lines, &config.macro_blocks);
    layout::align(&mut lines, config, tab);
    tables::align(&mut lines, config, tab);
    let mut out = String::with_capacity(source.len());
    out.push_str(&source[..source.len() - body.len()]);
    for row in lines {
        format_line(&row, config, &mut out);
        out.push_str(row.ending);
    }
    out
}
