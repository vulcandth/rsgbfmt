use rsgbfmt::{Case, Config, Indent, format_source};

fn verify(source: &str, expected: &str, config: &Config) {
    let result = format_source(source, config);
    assert_eq!(result, expected);
    assert_eq!(format_source(&result, config), result);
}

#[test]
fn defaults_follow_pret_layout() {
    verify(
        "section \"Boot\", ROM0\nStart::\n  LD   A , [HLI]   ; Keep LD\n  CP $A_F\n  JR NZ,.Loop\n.Loop\n DB  $AB,  $Cd\n  DW .Loop,  Start\n",
        "SECTION \"Boot\", ROM0\nStart::\n\tld a, [hli]   ; Keep LD\n\tcp $a_f\n\tjr nz, .Loop\n.Loop\n\tdb  $ab,  $cd\n\tdw .Loop,  Start\n",
        &Config::default(),
    );
}

#[test]
fn alternate_layout_and_independent_case() {
    let config = Config {
        indent: Indent::Spaces,
        operand_column: 5,
        instruction_case: Case::Upper,
        hex_case: Case::Upper,
        data_case: Case::Upper,
        directive_case: Case::Lower,
        control_case: Case::Upper,
        space_after_comma: false,
        ..Config::default()
    };
    verify(
        "SECTION \"x\", ROM0\nif Foo\n\tld a,[$fFaB]\n\tdb $1a\nendc",
        "section \"x\", ROM0\nIF Foo\n    LD   A,[$FFAB]\n    DB $1A\nENDC",
        &config,
    );
}

#[test]
fn raw_arguments_expressions_and_labels() {
    let source = "  MyMacro $Ab,   A\\,B,  HL\n#ld: DB 1\n:  LD A,B\nFoo:: LD B,C\n  LD B,C :: my_macro A,B\n  Print? \";,HL\", A\n DEF   Pad     EQU  1\n";
    verify(source, source, &Config::default());
    verify(
        "  LD A,#HL\n JP Label.hL\n ld A, LOW(Name,  X)\n  LD A,';'\n",
        "\tld a, #HL\n\tjp Label.hL\n\tld A, LOW(Name,  X)\n\tld A,';'\n",
        &Config::default(),
    );
}

#[test]
fn sensitive_physical_lines() {
    let protected = concat!(
        "  DB \"\"\"one\n    LD A,B\n; two\"\"\"\n",
        "  DB #\"\"\"one\\\n    LD A,B\nthree\"\"\"\n",
        "  my_macro text, \\  ; a quote \" here\n   LD A,B\n",
        "  db \"start\\   ; \" in a continuation comment\n  LD A,B\"\n",
        "  /* comment\n LD A,B\n*/ LD A,B\n",
        "  db '\\'', \"a\\\";b\", #\"back\\\"  ; c\n",
        "  LD A,{Generated}\n",
    );
    let expected = protected.replace("  db '\\''", "\tdb '\\''");
    verify(
        &format!("{protected}  RET\n"),
        &format!("{expected}\tret\n"),
        &Config::default(),
    );
}

#[test]
fn text_boundaries() {
    verify(
        "\u{feff}  RET\r\n; 雪\n  DB \"é;,ß\"",
        "\u{feff}\tret\r\n; 雪\n\tdb \"é;,ß\"",
        &Config::default(),
    );
    for input in ["", "\n", "\r\n", "  \n", " LD A,B\r RET\r"] {
        verify(input, input, &Config::default());
    }
}
