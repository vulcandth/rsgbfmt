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
        "section \"x\",ROM0\nIF 1\n    LD   A,[$FFAB]\n    DB $1A\nENDC",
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
    let expected = concat!(
        "SECTION \"Raw\", ROM0\nMACRO MyMacro\n\tdb _NARG\nENDM\n",
        "\tMyMacro $Ab,   A\\,B,  HL\n#ld: db 1\n: ld a, b\nFoo:: ld b, c\n",
        "Inline: MyMacro A,B\n\tMyMacro \";,HL\", A\n DEF Pad EQU 1\n"
    );
    verify(source, expected, &Config::default());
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
    let expected = protected
        .replace("  db '\\''", "\tdb '\\''")
        .replace("  LD A,{Generated}", "\tld A,{Generated}")
        .replace("  my_macro text", "\tmy_macro text");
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
    let expected = expected.replace('\t', "  ");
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

#[test]
fn align_offset_tables_and_their_reservation_macro() {
    let source = concat!(
        "MACRO rb_skip\n\trsset _RS + 1\nENDM\nrsreset\n",
        "DEF   T_ID rb\nDEF T_STATUS     rb  2\nrb_skip\nDEF T_MAXIMUM rw\n",
        "DEF T_ALIAS EQU  T_MAXIMUM\nDEF T_OTHER_ALIAS EQU T_STATUS + 1\n",
        "SECTION  \"Table, test\" ,ROM0\n\tdb T_ID,T_STATUS,T_MAXIMUM,T_ALIAS,T_OTHER_ALIAS,_RS\n"
    );
    let expected = concat!(
        "MACRO rb_skip\n\trsset _RS + 1\nENDM\nrsreset\n",
        "DEF T_ID      rb\nDEF T_STATUS  rb 2\n              rb_skip\nDEF T_MAXIMUM rw\n",
        "DEF T_ALIAS       EQU T_MAXIMUM\nDEF T_OTHER_ALIAS EQU T_STATUS + 1\n",
        "SECTION \"Table, test\", ROM0\n\tdb T_ID, T_STATUS, T_MAXIMUM, T_ALIAS, T_OTHER_ALIAS, _RS\n"
    );
    verify(source, expected, &Config::default());
    let compact = expected
        .replace("T_ID      rb", "T_ID rb")
        .replace("T_STATUS  rb", "T_STATUS rb")
        .replace("              rb_skip", "\trb_skip")
        .replace("T_ALIAS       EQU", "T_ALIAS EQU");
    verify(
        source,
        &compact,
        &Config {
            align_blocks: false,
            ..Config::default()
        },
    );
}

#[test]
fn macro_payloads_and_inline_label_statements() {
    let prelude = concat!(
        "MACRO emit_len\n\tdb STRLEN(\"\\1\")\nENDM\n",
        "MACRO emit_two\n\tdb STRLEN(\"\\1\"), STRLEN(\"\\2\")\nENDM\n"
    );
    let source = concat!(
        "SECTION \"Calls\", ROM0\n  Entry::    LD B,  6\n",
        "  .loop:\n  emit_len   two   words\n emit_two   a\\,b,   p   q    ; spacing is data\n",
        "   :   JR .done\n    .done\n    Field: db  1\nLongerField::   db  2\n",
        "Inline:   emit_len    three   words\n\tjr .back\n.back: ret\n"
    );
    let expected = concat!(
        "SECTION \"Calls\", ROM0\nEntry:: ld b, 6\n",
        ".loop:\n\temit_len two   words\n\temit_two a\\,b,   p   q    ; spacing is data\n",
        ": jr .done\n.done\nField:        db  1\nLongerField:: db  2\n",
        "Inline:       emit_len three   words\n\tjr .back\n.back: ret\n"
    );
    verify(
        &format!("{prelude}{source}"),
        &format!("{prelude}{expected}"),
        &Config::default(),
    );
}

#[test]
fn directive_separators_respect_strings_and_nested_expressions() {
    let source = concat!(
        "SECTION    \"Commas, and ; comments\" ,ROM0\n",
        "  db \"a,b;c\" ,STRCMP(\"X,Y\",  \"X,Y\"),',' ,#\"q,r\", $AB\n",
        " for    i , 0,2\n   db i\n   endr\n"
    );
    let expected = concat!(
        "SECTION \"Commas, and ; comments\", ROM0\n",
        "\tdb \"a,b;c\", STRCMP(\"X,Y\",  \"X,Y\"), ',', #\"q,r\", $ab\n",
        "\tfor i, 0, 2\n\t\tdb i\n\tendr\n"
    );
    verify(source, expected, &Config::default());
}

#[test]
fn external_macro_name_and_first_argument_columns() {
    // The EQUS alias resolves at assembly time, as a macro supplied by an
    // include would. Its invocation has no arguments and starts in column one.
    let setup = concat!(
        "MACRO long_emitter\n\tdb _NARG\nENDM\n",
        "MACRO short\n\tdb _NARG\nENDM\nDEF External EQUS \"long_emitter\"\nSECTION \"Calls\", ROM0\n"
    );
    let src = format!("{setup}External\n  short a,b\n   long_emitter  a,    b\n");
    let expected = format!("{setup}\tExternal\n\tshort        a,b\n\tlong_emitter a,    b\n");
    verify(
        &src,
        &expected,
        &Config {
            macro_names: vec!["External".into()],
            ..Config::default()
        },
    );
    let compact =
        format!("{setup}MACRO nested_calls\n\tshort x\n\tlong_emitter x\nENDM\n\tnested_calls\n");
    verify(&compact, &compact, &Config::default());
    let coordinates = format!("{setup}\tshort  -1,  2\n\tshort -10, 12\n\tshort   0,  6\n");
    verify(&coordinates, &coordinates, &Config::default());
    verify(
        &compact,
        &compact.replace("short x", "short        x"),
        &Config {
            align_macro_arguments: true,
            ..Config::default()
        },
    );
}

#[test]
fn directive_arguments_in_macro_blocks() {
    let src = concat!(
        "SECTION \"Expand\", ROM0\nMACRO pair\nif \\1\n",
        " DEF  pos=1\n REDEF pos +=2\n   db \\1 ,\\2,pos\nelse\n db 0\nendc\nENDM\n   pair 4, 7\n"
    );
    let expected = concat!(
        "SECTION \"Expand\", ROM0\nMACRO pair\n\tif \\1\n",
        "\t\tDEF pos = 1\n\t\tREDEF pos += 2\n\t\tdb \\1, \\2, pos\n\telse\n\t\tdb 0\n\tendc\nENDM\n\tpair 4, 7\n"
    );
    verify(src, expected, &Config::default());
}

#[test]
fn labeled_asset_table() {
    let input = "SECTION \"Assets\", ROM0\nPic:: incbin \"asset.bin\",1,2\nPicFrames: include \"frames.inc\"\n\nTile:       INCBIN \"asset.bin\"\n";
    let expected = "SECTION \"Assets\", ROM0\nPic::      INCBIN \"asset.bin\", 1, 2\nPicFrames: INCLUDE \"frames.inc\"\n\nTile:       INCBIN \"asset.bin\"\n";
    let assets: &[(&str, &[u8])] = &[("asset.bin", &[1, 2, 3]), ("frames.inc", b" db 42\n")];
    let objects = support::rom_with_files(input.as_bytes(), assets);
    for (align_blocks, wanted) in [
        (true, expected.to_owned()),
        (
            false,
            expected
                .replace("::      ", ":: ")
                .replace("Tile:       ", "Tile: "),
        ),
    ] {
        let style = Config {
            align_blocks,
            ..Config::default()
        };
        let actual = format_source(input, &style);
        assert_eq!(actual, wanted);
        assert_eq!(format_source(&actual, &style), actual);
        assert!(support::rom_with_files(actual.as_bytes(), assets) == objects);
    }
}

#[test]
fn configured_macro_families_follow_conditional_paths() {
    let config: Config =
        toml::from_str("macro_blocks = { parent = ['member', 'subgroup'], subgroup = ['part'] }")
            .unwrap();
    let prelude = "MACRO parent\n\tdb 1\nENDM\nMACRO member\n\tdb 2\nENDM\nMACRO subgroup\n\tdb 3\nENDM\nMACRO part\n\tdb 4\nENDM\nSECTION \"Groups\", ROM0\n";
    let src = "parent\nif 1\nsubgroup\nelse\nmember\nendc\npart\nparent\n; children\n\nsubgroup\npart\nmember\nBoundary:\nmember\n";
    let expected = "\tparent\nif 1\n\t\tsubgroup\nelse\n\t\tmember\nendc\n\tpart\n\tparent\n; children\n\n\t\tsubgroup\n\t\t\tpart\n\t\tmember\nBoundary:\n\tmember\n";
    verify(
        &format!("{prelude}{src}"),
        &format!("{prelude}{expected}"),
        &config,
    );
}

#[test]
fn quiet_loops_indent_definitions_and_close_at_the_opener() {
    let source = concat!(
        "SECTION \"Loops\", ROM0\nMACRO emit\nrept? 2\nfor? i, 2\n",
        "DEF value = i\n db value\nendr\nDEF other = 7\n db other\nendr\nENDM\n emit\n"
    );
    let expected = concat!(
        "SECTION \"Loops\", ROM0\nMACRO emit\n\trept? 2\n\t\tfor? i, 2\n",
        "\t\t\tDEF value = i\n\t\t\tdb value\n\t\tendr\n\t\tDEF other = 7\n\t\tdb other\n\tendr\nENDM\n\temit\n"
    );
    verify(source, expected, &Config::default());
}

#[test]
fn equ_tables_keep_right_aligned_values_and_inline_comments() {
    let layout = concat!(
        "DEF percent EQUS \"* 2\"\n\n",
        "DEF RATE_ZERO EQU   0 percent ; zero\nDEF RATE_LOW  EQU  12 percent ; low\n",
        "DEF RATE_HIGH EQU 100 percent ; high\n\nDEF PLAYER EQU  0\nDEF TALKED EQU -2\n",
        "SECTION \"Rates\", ROM0\n\tdw RATE_ZERO, RATE_LOW, RATE_HIGH, PLAYER, TALKED\n"
    );
    verify(layout, layout, &Config::default());
    let compact = layout
        .replace("EQU   0", "EQU 0")
        .replace("EQU  12", "EQU 12")
        .replace("EQU  0", "EQU 0")
        .replace("LOW  EQU", "LOW EQU");
    verify(
        layout,
        &compact,
        &Config {
            align_blocks: false,
            ..Config::default()
        },
    );
}

#[test]
fn adjacent_register_and_flag_tables_keep_separate_columns() {
    let layout = concat!(
        "DEF RTC_S  EQU 1\nDEF RTC_M  EQU 2\nDEF RTC_DL EQU 3\n",
        "DEF RTC_DH_HI       EQU 4\nDEF RTC_DH_HALT     EQU 5\nDEF RTC_DH_OVERFLOW EQU 6\n",
        "SECTION \"Clock\", ROM0\n\tdb RTC_S, RTC_M, RTC_DL, RTC_DH_HI, RTC_DH_HALT, RTC_DH_OVERFLOW\n"
    );
    verify(layout, layout, &Config::default());
}

#[test]
fn guarded_field_definitions_keep_their_relative_depth_and_columns() {
    let source = concat!(
        "if !DEF(GUARD)\nDEF GUARD EQU 1\nrsreset\n",
        "DEF OAMA_Y      rb\n    DEF OAM_Y_OFS EQU 16\n",
        "DEF OAMA_X      rb\n    DEF OAM_X_OFS EQU  8\n",
        "DEF OAMA_TILEID rb\nDEF OAMA_FLAGS  rb\n",
        "    DEF B_OAM_PRIO EQU 7\n; mask for the preceding bit\n        DEF OAM_PRIO EQU 1 << B_OAM_PRIO\n",
        "DEF OBJ_SIZE    rb 0\nendc\nSECTION \"Offsets\", ROM0\n\tdb OAMA_Y, OAMA_X, OAMA_TILEID, OAMA_FLAGS, OBJ_SIZE, OAM_PRIO, OAM_Y_OFS, OAM_X_OFS\n"
    );
    let expected = source
        .replace("\n        DEF", "\n\t\t\tDEF")
        .replace("\n    DEF", "\n\t\tDEF")
        .replace("\nDEF", "\n\tDEF")
        .replace("\nrsreset", "\n\trsreset");
    verify(source, &expected, &Config::default());
}

#[test]
fn compact_assignments_and_padded_assignment_tables() {
    let layout = concat!(
        "DEF very_long_computed_flags = 0\nDEF very_long_computed_flags |= 1\n",
        "DEF _x = 2\nDEF _y = 3\n\n",
        "DEF v        = 4\nDEF variable = 5\n",
        "SECTION \"Locals\", ROM0\n\tdb very_long_computed_flags, _x, _y, v, variable\n"
    );
    verify(layout, layout, &Config::default());
}

#[test]
fn configurable_directive_value_columns() {
    let src = "SECTION \"Values\", ROM0\ncharmap  \"a,b\" ,1 ; key\nCHARMAP \"c\",2\n\ncharmap \"q\",       3\n\tdb STRCMP(\"a,b\", \"x\"),1,2\n\tdb 0,3,4\n";
    let standard = "SECTION \"Values\", ROM0\nCHARMAP \"a,b\", 1 ; key\nCHARMAP \"c\",   2\n\nCHARMAP \"q\",       3\n\tdb STRCMP(\"a,b\", \"x\"), 1, 2\n\tdb 0, 3, 4\n";
    verify(src, standard, &Config::default());
    let compact = standard
        .replace("\"c\",   2", "\"c\", 2")
        .replace("\"q\",       3", "\"q\", 3");
    verify(
        src,
        &compact,
        &Config {
            directive_tables: vec![],
            ..Config::default()
        },
    );
    let data = compact.replace(
        "db 0, 3",
        &format!("db 0,{}3", " ".repeat("STRCMP(\"a,b\", \"x\")".len())),
    );
    verify(
        src,
        &data,
        &Config {
            directive_tables: vec!["DB".into()],
            ..Config::default()
        },
    );
}
