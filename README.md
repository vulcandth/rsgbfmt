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

The formatter handles instruction indentation, the gap before operands, commas, and case for recognized mnemonics, simple register/condition operands and standalone hex operands. It also formats the heads of recognized directives. For data directives it preserves operand spacing, including hand-aligned tables, and can change the case of lists consisting entirely of hexadecimal literals.

Labels, macro calls, multi-statement lines, block comments, interpolated code and multiline literals or continuations pass through verbatim. String contents and comment text retain their spelling. Complex instruction expressions retain their internal spelling. The initial release targets RGBASM. RSGBDS support is a future compatibility target. See the [research and compatibility notes](docs/research.md).

## Configuration

The nearest `rsgbfmt.toml` applies to each file. Lookup starts in its directory and ends at the Git root or filesystem root. Stdin uses the working directory. Use `--config path/to/style.toml` to select one configuration for every input. Omitted fields use the defaults below.

| Setting | Default | Meaning |
| --- | --- | --- |
| `indent` | `"tabs"` | One tab, a fixed number of `"spaces"`, or `"preserve"` for instruction and data indentation |
| `indent_width` | `4` | Spaces per instruction or data indent, 1–255 |
| `operand_column` | `0` | Minimum distance from the start of the mnemonic to the first operand, 0–255. Zero gives one separating space |
| `space_after_comma` | `true` | Add a space after commas between simple instruction operands |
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
