# rsgbfmt

Format RGBDS Game Boy assembly from the command line. The default style follows pret/pokecrystal's use of tabs, lowercase instructions and uppercase structural directives. A project can commit its own style in `rsgbfmt.toml`.

## Install and run

```sh
cargo install --locked --git https://github.com/vulcandth/rsgbfmt
rsgbfmt --check          # preview changes in the current directory
rsgbfmt                  # apply them
rsgbfmt src/main.asm     # format one file
rsgbfmt src include      # format multiple directories
rsgbfmt - < main.asm     # read stdin and write formatted source to stdout
```

Directory mode finds `.asm` and `.inc` case-insensitively, respects project ignore files, and skips hidden entries, symlinks and `target` directories. Explicit file paths can use any extension. Inputs are UTF-8. The formatter preserves line endings, a leading BOM and the presence or absence of a final newline.

`--check` prints a unified diff. Exit status **0** means success, **1** means formatting would change the input, and **2** means an argument, configuration or I/O error. File mode reads the selected inputs before writing changes and replaces each changed file individually.

## Formatting rules

For example, the default turns this input

```asm
SECTION "Example", ROM0
Main::
.again:
    LD   A,[$FF80]
    JR   NZ,.again
```

into

```asm
SECTION "Example", ROM0
Main::
.again:
	ld a, [$ff80]
	jr nz, .again
```

Instructions use compact operand spacing by default, including `cp PAD_UP` and `ld b, 6`. Directives normalize the gap before their arguments and spacing around outer commas. Commas inside strings, character literals, memory operands and function calls stay inside their expressions. Definitions format the symbol, operator and value separately. Data lists support hexadecimal case conversion and retain existing multi-space column padding when block alignment is enabled.

Inside `MACRO`, `IF`, `REPT` and `FOR`, instructions, macro calls and directives indent one level per block. The quiet forms `REPT?` and `FOR?` follow the same rule. The outer opener anchors the block. Branches and closing directives align with their opener. Within a block, a list of declarations retains the relative indentation of fields, bit numbers and masks.

Block alignment groups adjacent `DEF` and `REDEF` rows by purpose. Storage operators (`rb`, `rw`, `rl`) and aliases (`EQU`, `EQUS`) retain established operator columns, including adjacent tables with different widths. Uneven rows within a table align to its longest prefix plus one space. `EQU` tables retain shared value padding and right-aligned signed decimal fields. Procedural assignments such as `DEF x = 0` stay compact unless the source uses padding before the operator. A macro call between storage rows joins their operator column, so a misplaced `rb_skip` can be repaired. Labeled data fields also form groups, including aligned or intervening standalone `ds` reservations. Blank lines, standalone comments, and other statement families break horizontal alignment groups.

Labels start in column one by default. Global, exported, raw, local and anonymous labels retain their spelling and colon form. An inline instruction, directive or macro call stays on the label's line and receives its own formatting. Macro calls keep their name and argument text, including internal spaces and escaped commas. Consecutive calls can align their first arguments. For an external no-argument macro invoked in column one, add its name to `macro_names` to distinguish it from a legacy bare label.

Multiline literal contents, continuation payloads, and comment text retain their spelling. RGBASM is the supported assembler. See the [research and compatibility notes](docs/research.md).

Adjacent labeled `INCBIN` and `INCLUDE` rows share a directive column. For example, a sprite's front image, back image and frame include can occupy one table. An existing shared column is retained. Set `align_blocks = false` for one space between each label and its directive.

## Configuration

The nearest `rsgbfmt.toml` applies to each file. Lookup starts in its directory and ends at the Git root or filesystem root. Stdin uses the working directory. Use `--config path/to/style.toml` to select one configuration for every input. Omitted fields use the defaults below.

To keep an upstream include byte-for-byte and choose local conventions for project-owned files, put path rules in the project-root `rsgbfmt.toml`:

```toml
exclude = ["constants/hardware.inc"]

[[overrides]]
paths = ["constants/hardware_constants.asm", "engine/events/cable_car.asm"]
directive_case = "preserve"

[[overrides]]
paths = ["data/events/odd_eggs.asm"]
hex_case = "preserve"
```

Paths are case-sensitive globs relative to the selected config file's directory. Use `/` on every platform, `*` within a component, and `**` across directories (for example, `vendor/**`). Each matching override inherits the base settings. Matches apply in declaration order, with later rules winning for settings they specify. To format `hardware.inc` in its own style, remove its exclusion and add an override for that path with `directive_case = "preserve"`.

Exclusions apply in check and write modes, including explicitly named files. Use `rsgbfmt --force constants/hardware.inc` to bypass the config exclusion for that invocation. Normal discovery still follows ignore files. Stdin has no filename and uses the selected config's base style.

Polished Crystal's trainer entries and character map can express their conventions with two path rules.

```toml
[[overrides]]
paths = ["data/trainers/parties.asm"]
macro_blocks = { tr_mon = ["tr_moves", "tr_extra", "tr_dvs", "tr_evs"] }

[[overrides]]
paths = ["constants/charmap.asm"]
directive_tables = ["charmap"]
directive_case = "preserve"
```

A `macro_blocks` key names a parent call. Each listed child indents one level beneath its active parent. A child can itself be a parent. Siblings reuse the same level, and a label or unrelated statement ends the group. Comments and blank lines can separate members. Each conditional branch starts with the parents active at its `IF`, and only parents shared by every branch continue after `ENDC`. Macro definitions and repeat bodies have their own scope.

`directive_tables` aligns the second argument in adjacent rows of the same directive. For `CHARMAP`, this is the value after the quoted key. Quoted commas and commas in nested expressions stay inside their argument. If the values already share a column, the formatter retains it. Otherwise, it uses the narrowest column that fits every key. Blank lines, standalone comments and other directives start a new table. Directive case is controlled separately.

| Setting | Default | Meaning |
| --- | --- | --- |
| `indent` | `"tabs"` | Indent each level with a tab or `"spaces"`, or keep existing indentation with `"preserve"` |
| `indent_width` | `4` | Spaces per level and tab stop width when measuring source columns, 1–255 |
| `operand_column` | `0` | Minimum distance from the start of the mnemonic to the first operand, 0–255. Zero gives one separating space |
| `space_after_comma` | `true` | Add a space after outer directive commas and commas between simple instruction operands |
| `align_blocks` | `true` | Align declaration operators, labeled fields and consecutive macro calls. Set to `false` for compact statement spacing |
| `align_macro_arguments` | `false` | With block alignment enabled, align first arguments even in compact runs and numeric tables. By default, compact calls use one space, existing padding for a decimal first field in a comma-separated list is retained, and other padded runs align their first arguments |
| `macro_names` | `[]` | Case-sensitive names of external macros for ambiguous calls. Definitions in the current source file are discovered automatically |
| `macro_blocks` | `{}` | Case-sensitive parent macro names mapped to child macro names. Applies independently of horizontal block alignment |
| `directive_tables` | `["charmap"]` | Case-insensitive names of directives whose second arguments align when block alignment is enabled. Set to `[]` to disable value columns |
| `preserve_ds_alignment` | `true` | Preserve the column of a standalone `ds` aligned with a neighboring labeled data field |
| `instruction_case` | `"lower"` | Instruction mnemonics and simple registers and conditions |
| `directive_case` | `"upper"` | Structural directive heads such as `SECTION`, `MACRO` and `DEF` |
| `control_case` | `"preserve"` | Control directive heads such as `IF`, `REPT` and `ENDR` |
| `data_case` | `"lower"` | `db`, `dw`, `dl` and `ds` |
| `hex_case` | `"lower"` | Hex digits in simple instruction operands and hex-only data lists |

Case settings accept `"lower"`, `"upper"` and `"preserve"`. This configuration follows the LADX guide's instruction layout and hex convention.

```toml
indent = "spaces"
indent_width = 4
operand_column = 5
hex_case = "upper"
```

## Development

The repository uses Rust edition 2024 and the stable toolchain. From the checkout, run `cargo run -- --check path/to/assembly` to try the local build. The test suite requires `rgbasm` and `rgblink` on PATH. CI uses RGBDS 1.0.4 on both Linux and Windows. Every formatting fixture is assembled and linked before and after formatting, and the test compares the ROM bytes.

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Install `cargo-deny` and `cargo-about` to run the same dependency checks as CI. The license allowlist accepts MIT, Apache-2.0 and Unicode-3.0. Dependencies keep their individual notices. Cargo-deny also checks RustSec advisories, yanked crates and dependency sources.

```sh
cargo install --locked cargo-deny --version 0.19.0
cargo install --locked cargo-about --version 0.8.4
cargo fetch --locked
cargo deny --locked check
cargo about generate --frozen --fail about.hbs -o target/third-party.html
```

CI attaches the generated HTML to each successful dependency check as `license-notices`. The project is distributed under the [MIT license](LICENSE).
