use rsgbfmt::{Case, Config, Indent, format_source};
mod support;

fn verify(source: &str, expected: &str, config: &Config) {
    let result = format_source(source, config);
    assert_eq!(result, expected);
    assert_eq!(format_source(&result, config), result);
    assert!(
        support::rom(source.as_bytes()) == support::rom(result.as_bytes()),
        "ROM mismatch"
    );
}

#[test]
fn readme_example() {
    let readme = include_str!("../README.md");
    let examples: Vec<_> = readme
        .split("```asm")
        .skip(1)
        .map(|block| {
            let (_, rest) = block.split_once('\n').unwrap();
            rest.split_once("```").unwrap().0
        })
        .collect();
    let [before, after] = examples[..] else {
        panic!("expected a before-and-after example")
    };
    verify(before, after, &Config::default());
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
        "SECTION \"x\", ROM0\nif 1\n\tld a,[$fFaB]\n\tdb $1a\nendc",
        "section \"x\", ROM0\nIF 1\n    LD   A,[$FFAB]\n    DB $1A\nENDC",
        &config,
    );
}

#[test]
fn raw_arguments_expressions_and_labels() {
    let source = concat!(
        "SECTION \"Raw\", ROM0\nMACRO MyMacro\n\tdb _NARG\nENDM\n",
        "  MyMacro $Ab,   A\\,B,  HL\n#ld: DB 1\n:  LD A,B\nFoo:: LD B,C\n",
        "Inline: MyMacro A,B\n  MyMacro \";,HL\", A\n DEF   Pad     EQU  1\n"
    );
    verify(source, source, &Config::default());
    verify(
        "SECTION \"Expr\", ROM0\nDEF #HL EQU 42\nLabel:\n.hL:\n  LD A,#HL\n JP Label.hL\n ld A, STRCMP(\"x\",  \"x\")\n  LD A,';'\n",
        "SECTION \"Expr\", ROM0\nDEF #HL EQU 42\nLabel:\n.hL:\n\tld a, #HL\n\tjp Label.hL\n\tld A, STRCMP(\"x\",  \"x\")\n\tld A,';'\n",
        &Config::default(),
    );
}

#[test]
fn sensitive_physical_lines() {
    let protected = concat!(
        "SECTION \"Text\", ROM0\nMACRO my_macro\n\tdb _NARG\nENDM\nDEF Generated EQU 3\n",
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
        "SECTION \"UTF8\", ROM0\r\n  RET\r\n; 雪\n  DB \"é;,ß\"",
        "SECTION \"UTF8\", ROM0\r\n\tret\r\n; 雪\n\tdb \"é;,ß\"",
        &Config::default(),
    );
    for input in [
        "",
        "\n",
        "\r\n",
        "  \n",
        "SECTION \"CR\", ROM0\r LD A,B\r RET\r",
    ] {
        verify(input, input, &Config::default());
    }
}

#[test]
fn macro_branches_repetitions_and_instruction_spacing() {
    let input = concat!(
        "SECTION \"Blocks\", ROM0\nDEF PAD_UP EQU 1\n",
        "MACRO row\n\tif \\1\n\t\tand PAD_UP\n\t\tcp  PAD_UP\n",
        "\telif 1\n\t\tld b,  6\n\telse\n\t\tdb \\1\n\tendc\n",
        "\tfor i, 0, \\1\n\t\trept 2\n  LD A,B\n\t\tendr\n  INC C\n\tendr\n  RET\nENDM\n",
        "\trow 1\n\trow 0\n  RET\n",
    );
    let expected = input
        .replace("cp  PAD_UP", "cp PAD_UP")
        .replace("b,  6", "b, 6")
        .replace("  LD A,B", "\t\t\tld a, b")
        .replace("  INC C", "\t\tinc c")
        .replace("  RET", "\tret");
    verify(input, &expected, &Config::default());
    let spaces = Config {
        indent: Indent::Spaces,
        indent_width: 2,
        ..Config::default()
    };
    let expected = expected
        .replace("\t\t\tld a, b", "      ld a, b")
        .replace("\t\tinc c", "    inc c")
        .replace("\t\tand PAD_UP", "    and PAD_UP")
        .replace("\t\tcp PAD_UP", "    cp PAD_UP")
        .replace("\t\tld b, 6", "    ld b, 6")
        .replace("\tret", "  ret");
    verify(input, &expected, &spaces);
}

#[test]
fn keywords_inside_literals_comments_and_continuations_do_not_open_blocks() {
    let input = concat!(
        "SECTION \"Protected\", ROM0\n",
        "\tdb \"\"\"start\n\t\tFOR x, 1\nend\"\"\"\n",
        "/*\n\t\tMACRO phantom\n*/\n",
        "\tdb \"continued\\\n\t\tREPT 2\"\n  LD B,  6\n"
    );
    verify(
        input,
        &input.replace("  LD B,  6", "\tld b, 6"),
        &Config::default(),
    );
}

#[test]
fn preserve_matching_reservation_columns_including_macro_fields() {
    let input = concat!(
        "SECTION \"Fields\", ROM0\n",
        "MACRO record\n",
        "        DS 1\n        ds 2\n\\1End:: db 3\n        ds 1\n",
        "       ds 1\nENDM\n\trecord Example\n",
        "More::  dw 2\n        ds 2\n\n        ds 3\n"
    );
    let expected = input
        .replace("        DS 1", "        ds 1")
        .replace("\n       ds 1\nENDM", "\n\tds 1\nENDM")
        .replace("\n\n        ds 3", "\n\n\tds 3");
    verify(input, &expected, &Config::default());
    let config = Config {
        preserve_ds_alignment: false,
        ..Config::default()
    };
    verify(input, &expected.replace("        ds", "\tds"), &config);
}
