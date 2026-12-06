use rsgbfmt::{Case, Config, Indent, format_source};
use std::{fs, path::Path, process::Command};

fn assemble(dir: &Path, source: &str) -> Vec<u8> {
    fs::write(dir.join("fixture.asm"), source).unwrap();
    for (tool, args) in [
        ("rgbasm", ["-o", "fixture.o", "fixture.asm"]),
        ("rgblink", ["-o", "fixture.gb", "fixture.o"]),
    ] {
        let output = Command::new(tool)
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{tool}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::read(dir.join("fixture.gb")).unwrap()
}

#[test]
#[ignore = "requires rgbasm and rgblink on PATH"]
fn identical_linked_rom() {
    let temp = tempfile::tempdir().unwrap();
    let source = include_str!("fixtures/equivalence.rgbasm");
    let original = assemble(temp.path(), source);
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
        assert_eq!(assemble(temp.path(), &formatted), original);
    }
}
