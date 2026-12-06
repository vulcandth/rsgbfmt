use crate::lexer::{Code, Lexer};
use crate::statement::{self, Definition};
use crate::{BLANK, CONTROL, Config, DATA, INSTRUCTIONS, Indent, STRUCTURAL};
use std::collections::HashSet;

pub(crate) fn width(text: &str, tab: usize) -> usize {
    text.chars().fold(0, |column, c| {
        if c == '\t' {
            column + tab - column % tab
        } else {
            column + 1
        }
    })
}

#[derive(Default)]
pub(crate) struct Blocks {
    stack: Vec<(&'static str, usize)>,
}

impl Blocks {
    pub fn observe(&mut self, row: &mut Line<'_>, cfg: &Config, tab: usize) {
        row.level = self.stack.last().map_or(1, |&(_, level)| level + 1);
        let open = match row.key.as_str() {
            "macro" | "macro?" => "endm",
            "if" => "endc",
            "for" | "rept" => "endr",
            _ => {
                if let Some(&(close, level)) = self.stack.last() {
                    if row.key == close {
                        row.directive_level = Some(level);
                        self.stack.pop();
                    } else if close == "endc" && matches!(row.key.as_str(), "elif" | "else") {
                        row.directive_level = Some(level);
                    } else {
                        row.directive_level = Some(row.level);
                    }
                }
                return;
            }
        };
        let level = self.stack.last().map_or_else(
            || {
                if !row.label.is_empty()
                    && row.scan.is_some()
                    && !matches!(cfg.indent, Indent::Preserve)
                {
                    0
                } else {
                    width(row.leading, tab).div_ceil(tab)
                }
            },
            |&(_, level)| level + 1,
        );
        row.directive_level = Some(level);
        self.stack.push((open, level));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Instruction,
    Data,
    Definition,
    Structural,
    Control,
    Macro,
    Other,
}

pub(crate) struct Line<'a> {
    pub text: &'a str,
    pub ending: &'a str,
    pub leading: &'a str,
    pub label: &'a str,
    pub head: &'a str,
    pub key: String,
    pub rest: &'a str,
    pub args: &'a str,
    pub suffix: &'a str,
    pub scan: Option<Code>,
    pub kind: Kind,
    pub level: usize,
    pub directive_level: Option<usize>,
    pub column: Option<usize>,
    pub macro_gap: usize,
    pub table_gap: Option<usize>,
}

impl<'a> Line<'a> {
    pub fn read(text: &'a str, ending: &'a str, lexer: &mut Lexer) -> Self {
        let statement = text.trim_start_matches(BLANK);
        let leading = &text[..text.len() - statement.len()];
        let starts = lexer.starts_statement();
        let (label, body) = if starts {
            statement::label(statement)
        } else {
            ("", statement)
        };
        // Keep the full spelling for the lexer on physical continuation lines.
        let scan = if starts {
            lexer.scan(body)
        } else {
            lexer.scan(text)
        };
        let end = scan
            .as_ref()
            .map_or(if starts { body.len() } else { 0 }, |scan| scan.end);
        let code = body[..end].trim_end_matches(BLANK);
        let (head, rest) = statement::word(code.trim_start_matches(BLANK));
        let key = head.to_ascii_lowercase();
        let kind = if INSTRUCTIONS.contains(&key.as_str()) {
            Kind::Instruction
        } else if DATA.contains(&key.as_str()) {
            Kind::Data
        } else if matches!(key.as_str(), "def" | "redef") {
            Kind::Definition
        } else if STRUCTURAL.contains(&key.as_str()) {
            Kind::Structural
        } else if CONTROL.contains(&key.as_str()) {
            Kind::Control
        } else {
            Kind::Other
        };
        Self {
            text,
            ending,
            leading,
            label,
            head,
            key,
            rest,
            args: rest.trim_start_matches(BLANK),
            suffix: &body[code.len()..],
            scan,
            kind,
            level: 1,
            directive_level: None,
            column: None,
            macro_gap: 1,
            table_gap: None,
        }
    }

    pub fn classify_call(&mut self, names: &HashSet<&str>) {
        if self.kind != Kind::Other {
            return;
        }
        let name = self.head.trim_end_matches('?');
        if !statement::name(name) || name.starts_with('.') {
            return;
        }
        let first = statement::word(self.args).0;
        let known = names.contains(name);
        // Legacy infix declarations can start with the same symbol as a call.
        if !known && (statement::definition_operator(first) || first.eq_ignore_ascii_case("set")) {
            return;
        }
        // In older RGBASM dialects "Label nop" declares a label. Preserve
        // that spelling unless we can actually identify the macro.
        let first_key = first.to_ascii_lowercase();
        if !known
            && self.leading.is_empty()
            && self.label.is_empty()
            && (INSTRUCTIONS.contains(&first_key.as_str())
                || DATA.contains(&first_key.as_str())
                || STRUCTURAL.contains(&first_key.as_str())
                || CONTROL.contains(&first_key.as_str()))
        {
            return;
        }
        if known
            || !self.leading.is_empty()
            || !self.label.is_empty()
            || self.head.ends_with('?')
            || !self.args.is_empty()
        {
            self.kind = Kind::Macro;
        }
    }

    pub fn old_column(&self, part: &str, tab: usize) -> usize {
        // Every non-empty token slice points into this physical line.
        let offset = part.as_ptr() as usize - self.text.as_ptr() as usize;
        width(&self.text[..offset], tab)
    }

    fn decimal_first_field(&self) -> bool {
        let Some((first, _)) = self.args.split_once(',') else {
            return false;
        };
        let first = first.trim_end_matches(crate::BLANK);
        let digits = first.strip_prefix(['-', '+']).unwrap_or(first);
        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
    }

    pub fn directive_margin(&self, cfg: &Config, tab: usize) -> usize {
        match (cfg.indent, self.directive_level) {
            (Indent::Preserve, _) | (_, None) => width(self.leading, tab),
            (_, Some(level)) => level * tab,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Asset,
    Field,
    Storage,
    Alias,
    Variable,
}

#[derive(Clone, Copy)]
struct Slot {
    group: Group,
    margin: usize,
    minimum: usize,
    existing: usize,
}

fn slot(row: &Line<'_>, cfg: &Config, tab: usize) -> Option<Slot> {
    row.scan.as_ref()?;
    let margin = width(row.leading, tab);
    if row.kind == Kind::Definition && row.label.is_empty() {
        let def = Definition::parse(row.args)?;
        let group = if def.reservation() {
            Group::Storage
        } else if def.operator.eq_ignore_ascii_case("equ")
            || def.operator.eq_ignore_ascii_case("equs")
        {
            Group::Alias
        } else {
            Group::Variable
        };
        let target_margin = row.directive_margin(cfg, tab);
        let minimum = target_margin + row.head.len() + 1 + def.symbol.chars().count() + 1;
        return Some(Slot {
            group,
            margin: target_margin,
            minimum,
            existing: if row.rest.len() == row.args.len() + 1 && margin == target_margin {
                row.old_column(def.operator, tab)
            } else {
                minimum
            },
        });
    }
    let asset = matches!(row.key.as_str(), "incbin" | "include");
    if !row.label.is_empty() && (asset || matches!(row.kind, Kind::Data | Kind::Macro)) {
        let margin = if matches!(cfg.indent, Indent::Preserve) {
            margin
        } else {
            0
        };
        return Some(Slot {
            group: if asset { Group::Asset } else { Group::Field },
            margin,
            minimum: margin + row.label.chars().count() + 1,
            existing: row.old_column(row.head, tab),
        });
    }
    None
}

fn filler(row: &Line<'_>, group: Group, cfg: &Config) -> bool {
    row.scan.is_some()
        && row.label.is_empty()
        && match group {
            Group::Storage => cfg.align_blocks && row.kind == Kind::Macro,
            Group::Field => row.key == "ds" && cfg.preserve_ds_alignment,
            _ => false,
        }
}

/// Align contiguous declarations of the same kind. Retain a shared existing
/// column when it fits; otherwise use the longest prefix plus one space.
pub(crate) fn align(lines: &mut [Line<'_>], cfg: &Config, tab: usize) {
    let mut i = 0;
    while i < lines.len() {
        let Some(first) = slot(&lines[i], cfg, tab) else {
            i += 1;
            continue;
        };
        let mut end = i + 1;
        let mut last = i;
        let mut minimum = first.minimum;
        let mut same_column = true;
        while end < lines.len() {
            if let Some(s) = slot(&lines[end], cfg, tab) {
                if s.group != first.group || s.margin != first.margin {
                    break;
                }
                minimum = minimum.max(s.minimum);
                same_column &= first.existing == s.existing;
                last = end;
            } else if !filler(&lines[end], first.group, cfg) {
                break;
            }
            end += 1;
        }
        let target = if same_column {
            minimum.max(first.existing)
        } else {
            minimum
        };
        for row in &mut lines[i..=last] {
            if cfg.align_blocks {
                row.column = Some(target);
            } else if filler(row, first.group, cfg) && width(row.leading, tab) == first.existing {
                row.column = Some(first.existing);
            }
        }
        // Also retain reservations immediately outside the named rows when
        // they already occupy the neighboring field's column.
        let boundary = if cfg.align_blocks {
            target
        } else {
            first.existing
        };
        for row in lines[..i]
            .iter_mut()
            .rev()
            .take_while(|r| filler(r, first.group, cfg) && width(r.leading, tab) == first.existing)
        {
            row.column = Some(boundary);
        }
        let last_col = slot(&lines[last], cfg, tab).unwrap().existing;
        for row in lines[last + 1..end]
            .iter_mut()
            .take_while(|r| width(r.leading, tab) == last_col)
        {
            row.column = Some(if cfg.align_blocks { target } else { last_col });
        }
        i = last + 1;
    }
    if cfg.align_blocks {
        if !cfg.align_macro_arguments {
            for row in lines
                .iter_mut()
                .filter(|r| r.kind == Kind::Macro && r.decimal_first_field())
            {
                let gap = &row.rest[..row.rest.len() - row.args.len()];
                if gap.bytes().all(|b| b == b' ') {
                    // The padding belongs to a right-aligned decimal field,
                    // commonly a map coordinate or sprite offset.
                    row.macro_gap = gap.len();
                }
            }
        }
        let call = |row: &Line<'_>| {
            row.kind == Kind::Macro
                && (cfg.align_macro_arguments || !row.decimal_first_field())
                && row.column.is_none()
                && row.label.is_empty()
                && !row.args.is_empty()
        };
        for run in lines.chunk_by_mut(|a, b| {
            call(a)
                && call(b)
                && a.level == b.level
                && (!matches!(cfg.indent, Indent::Preserve) || a.leading == b.leading)
        }) {
            // A compact sequence is common in pret audio and map scripts.
            // A padded separator signals that the author started a column.
            if run.len() > 1
                && (cfg.align_macro_arguments
                    || run
                        .iter()
                        .any(|r| &r.rest[..r.rest.len() - r.args.len()] != " "))
            {
                let longest = run.iter().map(|row| row.head.len()).max().unwrap();
                for row in run {
                    row.macro_gap = longest - row.head.len() + 1;
                }
            }
        }
    }
}
