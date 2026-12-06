use rsgbfmt::{Case, Config, Indent, format_source};
mod support;

#[test]
fn identical_linked_rom() {
    let source = include_str!("fixtures/equivalence.rgbasm");
    let original = support::rom(source.as_bytes());
    for config in [
        Config::default(),
        Config {
            indent: Indent::Spaces,
            operand_column: 5,
            instruction_case: Case::Upper,
            hex_case: Case::Upper,
            ..Config::default()
        },
    ] {
        let formatted = format_source(source, &config);
        assert_ne!(source, formatted);
        assert_eq!(format_source(&formatted, &config), formatted);
        assert!(
            support::rom(formatted.as_bytes()) == original,
            "ROM mismatch"
        );
    }
}
