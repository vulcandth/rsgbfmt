use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};
use tempfile::tempdir;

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
    for name in ["dirty.ASM", "sub/data.inc", "ignored.inc", "notes.txt"] {
        fs::write(dir.join(name), "  LD A,B\r\n").unwrap();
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
    assert_eq!(fs::read(dir.join("dirty.ASM")).unwrap(), b"  LD A,B\r\n");
    assert!(run(dir, &[".", "dirty.ASM"]).status.success());
    assert_eq!(fs::read(dir.join("dirty.ASM")).unwrap(), b"\tld a, b\r\n");
    assert_eq!(
        fs::read(dir.join("sub/data.inc")).unwrap(),
        b"  ld a, b\r\n"
    );
    for name in ["ignored.inc", "notes.txt"] {
        assert_eq!(fs::read(dir.join(name)).unwrap(), b"  LD A,B\r\n");
    }
    assert!(run(dir, &["--check"]).status.success());
}

#[test]
fn errors_before_writes_and_explicit_config() {
    let temp = tempdir().unwrap();
    let dir = temp.path();
    fs::write(dir.join("a.asm"), " RET").unwrap();
    fs::write(dir.join("z.asm"), [255]).unwrap();
    assert_eq!(run(dir, &[]).status.code(), Some(2));
    assert_eq!(fs::read(dir.join("a.asm")).unwrap(), b" RET");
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
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"  ld a,b\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, b"\tLD A, B\n");
}
