use crate::layout::{Kind, Line, width};
use crate::{BLANK, Config, Lexer, format_line, statement};

// The slice starts immediately after the first outer comma. Commas inside
// quoted keys and expressions are handled by the directive argument scanner.
fn value_field(args: &str) -> Option<&str> {
    let mut index = 0;
    let mut value = None;
    statement::arguments(args, |field| {
        if index == 1 {
            value = Some(field);
        }
        index += 1;
    });
    value.filter(|v| !v.trim_matches(BLANK).is_empty())
}

struct Field<'a> {
    head: &'a str,
    margin: usize,
    comma_end: usize,
    original: usize,
}

fn measure<'a>(row: &Line<'a>, cfg: &Config, tab: usize) -> Option<Field<'a>> {
    let scan = row.scan.as_ref()?;
    if !matches!(row.kind, Kind::Structural | Kind::Control | Kind::Data)
        || scan.expansion
        || row.key == "opt"
        || !cfg
            .directive_tables
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&row.key))
    {
        return None;
    }
    let raw = value_field(row.args)?.trim_start_matches(BLANK);
    // Measure the output prefix: normal indentation, label columns and
    // directive separators may all change before this value is written.
    let mut output = String::new();
    format_line(row, cfg, &mut output);
    let formatted = Line::read(&output, "", &mut Lexer::default());
    let field = value_field(formatted.args)?;
    Some(Field {
        head: row.head,
        margin: width(formatted.leading, tab),
        comma_end: formatted.old_column(field, tab),
        original: row.old_column(raw, tab),
    })
}

pub(crate) fn align(lines: &mut [Line<'_>], cfg: &Config, tab: usize) {
    if !cfg.align_blocks || cfg.directive_tables.is_empty() {
        return;
    }
    let mut run = Vec::new();
    for (index, row) in lines.iter().enumerate() {
        if let Some(field) = measure(row, cfg, tab) {
            run.push((index, field));
        }
    }
    for group in run.chunk_by(|(i, a), (j, b)| {
        *j == i + 1 && a.margin == b.margin && a.head.eq_ignore_ascii_case(b.head)
    }) {
        let minimum = group.iter().map(|(_, f)| f.comma_end).max().unwrap()
            + usize::from(cfg.space_after_comma);
        let old = group[0].1.original;
        let target = if group.iter().all(|(_, f)| f.original == old) {
            minimum.max(old)
        } else {
            minimum
        };
        for (i, f) in group {
            lines[*i].table_gap = Some(target - f.comma_end);
        }
    }
}
