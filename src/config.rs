use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Case {
    Lower,
    Upper,
    Preserve,
}

impl Case {
    pub(crate) fn write(self, text: &str, out: &mut String) {
        let start = out.len();
        out.push_str(text);
        match self {
            Self::Lower => out[start..].make_ascii_lowercase(),
            Self::Upper => out[start..].make_ascii_uppercase(),
            Self::Preserve => {}
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Indent {
    Tabs,
    Spaces,
    Preserve,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub indent: Indent,
    pub indent_width: u8,
    /// Minimum distance from the start of a mnemonic to its first operand.
    pub operand_column: u8,
    pub space_after_comma: bool,
    pub preserve_ds_alignment: bool,
    pub align_blocks: bool,
    pub align_macro_arguments: bool,
    pub macro_names: Vec<String>,
    pub macro_blocks: BTreeMap<String, Vec<String>>,
    pub directive_tables: Vec<String>,
    pub instruction_case: Case,
    pub directive_case: Case,
    pub control_case: Case,
    pub data_case: Case,
    pub hex_case: Case,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            indent: Indent::Tabs,
            indent_width: 4,
            operand_column: 0,
            space_after_comma: true,
            preserve_ds_alignment: true,
            align_blocks: true,
            align_macro_arguments: false,
            macro_names: Vec::new(),
            macro_blocks: BTreeMap::new(),
            directive_tables: vec!["charmap".into()],
            instruction_case: Case::Lower,
            directive_case: Case::Upper,
            control_case: Case::Preserve,
            data_case: Case::Lower,
            hex_case: Case::Lower,
        }
    }
}
