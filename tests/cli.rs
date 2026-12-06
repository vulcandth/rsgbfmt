use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};
use tempfile::tempdir;
mod support;

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rsgbfmt"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn discovery_check_write_and_check_again() {
    let temp = tempdir().unwrap();
    let dir = temp.path();
    fs::create_dir(dir.join("sub")).unwrap();
    fs::write(dir.join(".gitignore"), "ignored.inc\n").unwrap();
    let source = b"SECTION \"Example\", ROM0\r\n  LD A,B\r\n";
    let original = support::rom(source);
    for name in ["dirty.ASM", "sub/data.inc", "ignored.inc", "notes.txt"] {
        fs::write(dir.join(name), source).unwrap();
    }
    fs::write(
        dir.join("sub/rsgbfmt.toml"),
        "indent = 'spaces'\nindent_width = 2",
    )
    .unwrap();
    let check = run(dir, &["--check"]);
    assert_eq!(check.status.code(), Some(1), "{check:?}");
    assert!(
        String::from_utf8(check.stdout)
            .unwrap()
            .contains("-  LD A,B")
    );
    assert_eq!(fs::read(dir.join("dirty.ASM")).unwrap(), source);
    assert!(run(dir, &[".", "dirty.ASM"]).status.success());
    for (name, expected) in [
        (
            "dirty.ASM",
            b"SECTION \"Example\", ROM0\r\n\tld a, b\r\n".as_slice(),
        ),
        (
            "sub/data.inc",
            b"SECTION \"Example\", ROM0\r\n  ld a, b\r\n",
        ),
        ("ignored.inc", source),
        ("notes.txt", source),
    ] {
        let actual = fs::read(dir.join(name)).unwrap();
        assert_eq!(actual, expected);
        assert!(support::rom(&actual) == original, "{name} ROM mismatch");
    }
    assert!(run(dir, &["--check"]).status.success());
}

#[test]
fn errors_before_writes_and_explicit_config() {
    let temp = tempdir().unwrap();
    let dir = temp.path();
    let source = b"SECTION \"Example\", ROM0\n RET";
    let original = support::rom(source);
    fs::write(dir.join("a.asm"), source).unwrap();
    fs::create_dir(dir.join("z")).unwrap();
    fs::write(dir.join("z/z.asm"), source).unwrap();
    fs::write(dir.join("z/rsgbfmt.toml"), "invalid = 123").unwrap();
    assert_eq!(run(dir, &[]).status.code(), Some(2));
    let actual = fs::read(dir.join("a.asm")).unwrap();
    assert_eq!(actual, source);
    assert!(support::rom(&actual) == original);
    fs::write(dir.join("bad.toml"), "typo = 42").unwrap();
    assert_eq!(
        run(dir, &["--config", "bad.toml", "a.asm"]).status.code(),
        Some(2)
    );
    fs::write(
        dir.join("style.toml"),
        "instruction_case='upper'\nindent='preserve'",
    )
    .unwrap();
    assert!(
        run(dir, &["--config", "style.toml", "--check", "a.asm"])
            .status
            .success()
    );
}

#[test]
fn stdin_is_an_editor_filter() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("rsgbfmt.toml"), "instruction_case='upper'").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rsgbfmt"))
        .current_dir(dir.path())
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let source = b"SECTION \"Filter\", ROM0\n  ld a,b\n";
    let original = support::rom(source);
    child.stdin.take().unwrap().write_all(source).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, b"SECTION \"Filter\", ROM0\n\tLD A, B\n");
    assert!(support::rom(&out.stdout) == original);
}
