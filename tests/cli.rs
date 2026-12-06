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

#[test]
fn config_relative_globs_compose_and_exclusions_can_be_forced() {
    let tmp = tempdir().unwrap();
    let project = tmp.path();
    let sub = project.join("src");
    fs::create_dir_all(sub.join("sub")).unwrap();
    let source = b"section \"Style\", ROM0\n  LD B,  $FF\n";
    let original = support::rom(source);
    for path in ["vendor.inc", "main.asm", "sub/inner.asm"] {
        fs::write(sub.join(path), source).unwrap();
    }
    fs::write(
        project.join("rsgbfmt.toml"),
        concat!(
            "indent = 'spaces'\nindent_width = 3\nexclude = ['src/vendor.inc']\n",
            "[[overrides]]\npaths = ['src/**/*.asm', 'src/vendor.inc']\nhex_case = 'upper'\n",
            "instruction_case = 'upper'\n",
            "[[overrides]]\npaths = ['src/*.asm']\ninstruction_case = 'lower'\n",
        ),
    )
    .unwrap();
    assert!(run(&sub, &["--check", "vendor.inc"]).status.success());
    let check = run(&sub, &["--check", "."]);
    assert_eq!(check.status.code(), Some(1));
    assert!(
        !String::from_utf8(check.stdout)
            .unwrap()
            .contains("vendor.inc")
    );
    assert!(run(&sub, &["."]).status.success());
    assert!(run(&sub, &["--check"]).status.success());
    for (path, expected) in [
        ("vendor.inc", source.as_slice()),
        ("main.asm", b"SECTION \"Style\", ROM0\n   ld b, $FF\n"),
        ("sub/inner.asm", b"SECTION \"Style\", ROM0\n   LD B, $FF\n"),
    ] {
        let actual = fs::read(sub.join(path)).unwrap();
        assert_eq!(actual, expected);
        assert!(support::rom(&actual) == original);
    }
    assert_eq!(
        run(&sub, &["--force", "--check", "vendor.inc"])
            .status
            .code(),
        Some(1)
    );
    assert!(
        run(
            &sub,
            &["--force", "--config", "../rsgbfmt.toml", "vendor.inc"]
        )
        .status
        .success()
    );
    let forced = fs::read(sub.join("vendor.inc")).unwrap();
    assert_eq!(forced, b"SECTION \"Style\", ROM0\n   LD B, $FF\n");
    assert!(support::rom(&forced) == original);
}

#[test]
fn diagnose_invalid_overrides_before_writing() {
    let tmp = tempdir().unwrap();
    let source = b"SECTION \"Main\", ROM0\n  RET\n";
    let original = support::rom(source);
    fs::write(tmp.path().join("main.asm"), source).unwrap();
    for rule in [
        "paths = []",
        "paths = ['[']",
        "paths = ['unused.inc']\nunknown = 1",
        "paths = ['unused.inc']\nindent_width = 0",
    ] {
        fs::write(
            tmp.path().join("rsgbfmt.toml"),
            format!("[[overrides]]\n{rule}\n"),
        )
        .unwrap();
        let out = run(tmp.path(), &["main.asm"]);
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stderr).contains("overrides[0]"));
    }
    let actual = fs::read(tmp.path().join("main.asm")).unwrap();
    assert_eq!(actual, source);
    assert!(support::rom(&actual) == original);
}
