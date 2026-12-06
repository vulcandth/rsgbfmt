use crate::{BLANK, DATA, lexer::Code};

fn width(text: &str, tab: usize) -> usize {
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
    /// Closing keyword and body indent. An opener's existing placement anchors
    /// the body, including deliberately flush-left conditionals in macros.
    stack: Vec<(&'static str, usize)>,
}

impl Blocks {
    pub(crate) fn level(&self) -> usize {
        self.stack.last().map_or(1, |&(_, level)| level)
    }

    pub(crate) fn observe(&mut self, line: &str, tab: usize) {
        let statement = line.trim_start_matches(BLANK);
        let head = statement.split([' ', '\t', ';']).next().unwrap_or("");
        let close = match head.to_ascii_lowercase().as_str() {
            "macro" => "endm",
            "if" => "endc",
            "rept" | "for" => "endr",
            end => {
                if self
                    .stack
                    .last()
                    .is_some_and(|&(expected, _)| expected == end)
                {
                    self.stack.pop();
                }
                // ELSE and ELIF continue the same IF body.
                return;
            }
        };
        let leading = &line[..line.len() - statement.len()];
        self.stack
            .push((close, width(leading, tab).div_ceil(tab) + 1));
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Field {
    Label(usize),
    Reservation(usize),
    Other,
}

impl Field {
    pub(crate) fn read(line: &str, tab: usize) -> Self {
        let statement = line.trim_start_matches(BLANK);
        let word = |s: &str| {
            s.split([' ', '\t', ';'])
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
        };
        if word(statement) == "ds" {
            return Self::Reservation(width(&line[..line.len() - statement.len()], tab));
        }
        if let Some((label, rest)) = statement.split_once(':')
            && !label.is_empty()
            && !label.contains([' ', '\t', ';', '"', '\''])
        {
            let data = rest.trim_start_matches(':').trim_start_matches(BLANK);
            if DATA.contains(&word(data).as_str()) {
                return Self::Label(width(&line[..line.len() - data.len()], tab));
            }
        }
        Self::Other
    }
}

pub(crate) struct Line<'a> {
    pub text: &'a str,
    pub ending: &'a str,
    pub scan: Option<Code>,
    pub level: usize,
    pub field: Field,
    pub aligned: bool,
}

/// Walk both directions so reservations at either end of a field table, or a
/// run of consecutive reservations, can use an adjacent label as evidence.
pub(crate) fn mark_aligned<'a, 'src: 'a>(lines: impl Iterator<Item = &'a mut Line<'src>>) {
    let mut column = None;
    for line in lines {
        match line.field {
            Field::Label(at) => column = Some(at),
            Field::Reservation(at) if column == Some(at) => line.aligned = true,
            _ => column = None,
        }
    }
}
