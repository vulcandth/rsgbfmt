use std::{fs, process::Command};

/// Assemble the exact input bytes, then resolve all references and return the ROM.
pub fn rom(source: &[u8]) -> Vec<u8> {
    rom_with_files(source, &[])
}

pub fn rom_with_files(source: &[u8], files: &[(&str, &[u8])]) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    for (name, bytes) in files {
        fs::write(dir.path().join(name), bytes).unwrap();
    }
    fs::write(dir.path().join("fixture.asm"), source).unwrap();
    for (tool, args) in [
        ("rgbasm", ["-o", "fixture.o", "fixture.asm"]),
        ("rgblink", ["-o", "fixture.gb", "fixture.o"]),
    ] {
        let output = Command::new(tool)
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap_or_else(|e| panic!("cannot run {tool}; install RGBDS and add it to PATH: {e}"));
        assert!(
            output.status.success(),
            "{tool}: {}\nSource:\n{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(source)
        );
    }
    fs::read(dir.path().join("fixture.gb")).unwrap()
}
