# Designing a formatter for RGBASM

## What to borrow from Cargo

`cargo fmt` is a toolchain component. Its driver reads Cargo metadata, collects and deduplicates target paths, groups them by Rust edition, and invokes rustfmt. This gives one project command the same formatting rules as the individual-file tool. RGBDS projects can have several Makefile targets and generated or conditional includes. For rsgbfmt, deterministic directory discovery and explicit paths provide a project entry point without running a project's build. [Cargo manual](https://doc.rust-lang.org/cargo/commands/cargo-fmt.html) · [cargo-fmt driver](https://github.com/rust-lang/rustfmt/blob/cd3ce70f46ef/src/cargo-fmt/main.rs)

Rustfmt exposes editing, non-writing checks for CI, and stdin-to-stdout formatting for editors. A config file checked into a project lets contributors share style, while style editions give maintainers a way to manage changes to defaults over time. For an initial RGBASM tool, use explicit project settings and a single formatting function for all entry points. Treat changes to default output as user-visible changes. [Rustfmt usage and style editions](https://github.com/rust-lang/rustfmt/blob/cd3ce70f46ef/README.md) · [Configuration reference](https://rust-lang.github.io/rustfmt/)

Rustfmt's design discusses AST-based rewriting, token streams, and the need to recover source between AST nodes. Its separate emitters handle writing, reporting differences and printing to stdout. RGBASM adds another constraint. Expansion can consume the original spelling of macro arguments before the assembler knows what instructions they represent. Work on the original source, classify only recognized statements, and keep the file I/O outside the formatting engine. Test second-pass stability and compare assembled bytes independently. [Rustfmt design](https://github.com/rust-lang/rustfmt/blob/cd3ce70f46ef/Design.md) · [Emitters](https://github.com/rust-lang/rustfmt/tree/cd3ce70f46ef/src/emitter)

## Language boundaries

RGBASM distinguishes case-insensitive keywords from case-sensitive identifiers. Its lexer has separate paths for normal code, strings, macro arguments and skipped conditional bodies. A semicolon in a literal is data. A backslash can continue a line even when whitespace and a comment follow it. Triple-quoted strings preserve newlines, block comments span lines, and a raw identifier can spell a reserved word. Labels, exports and statement separators can all involve colons. A formatter must carry lexical state between physical lines. [Assembler manual](https://github.com/gbdev/rgbds/blob/a0f5af24e646/man/rgbasm.5) · [Lexer](https://github.com/gbdev/rgbds/blob/a0f5af24e646/src/asm/lexer.cpp)

The Rust rewrite has its own assembler lexer and tests for nested bracketed macro arguments. Its roadmap still lists completing RGBASM. Keep the formatting API independent of either assembler's internal parser. Use the released RGBDS tools for byte comparisons today, and reuse the fixture suite against RSGBDS as it matures. [RSGBDS roadmap](https://codeberg.org/ISSOtm/rsgbds/src/commit/e94a6d1a0f0a3e310eb00929374c2bdfab9fc460/README.md) · [RSGBDS syntax tests](https://codeberg.org/ISSOtm/rsgbds/src/commit/e94a6d1a0f0a3e310eb00929374c2bdfab9fc460/tests/asm-link)

## What the projects actually do

The file counts below cover visible `.asm` and `.inc` files in the sampled checkouts. The observations refer to the linked examples, since conventions vary within a project.

| Project | Files | Evidence and design consequence |
| --- | ---: | --- |
| Pokécrystal | 2,464 | Tabs, lowercase instructions and data directives, uppercase structural directives. Local jumps can be colonless, and constants can be vertically aligned. Use this as the default. [Guide](https://github.com/pret/pokecrystal/blob/96e5274b540c/STYLE.md) · [Player movement](https://github.com/pret/pokecrystal/blob/96e5274b540c/engine/overworld/player_step.asm) |
| Pokémon Red | 1,924 | Base stats line up numeric columns with the comment beneath them. A long macro invocation spans several aligned lines. Preserve data operand spacing and continuations. [Dratini data](https://github.com/pret/pokered/blob/1982c0c7c5fe/data/pokemon/base_stats/dratini.asm) |
| Polished Crystal | 2,852 | Movement code uses mixed-case local names and inline notes. Animation data uses project macros such as `frame`. Preserve names and argument text. [Movement](https://github.com/Rangi42/polishedcrystal/blob/cfeb94461903/engine/overworld/player_step.asm) · [Animation](https://github.com/Rangi42/polishedcrystal/blob/cfeb94461903/gfx/pokemon/arcanine_plain/anim.asm) |
| rtc3test | 18 | Tables combine local labels, strings and bitwise expressions. The same file uses tab-indented instructions. Preserve expression spelling. [Range tests](https://github.com/aaaaaa123456789/rtc3test/blob/80ae792bf1b3/src/range.asm) |
| LADX | 465 | Four-space instruction indentation, aligned first operands and uppercase hex. Disassembly lines carry aligned address and byte comments. Expose indentation, operand alignment and hex case independently. [Guide](https://github.com/zladx/LADX-Disassembly/blob/2a5c2c0d6df9/STYLE.md) · [Hookshot handler](https://github.com/zladx/LADX-Disassembly/blob/2a5c2c0d6df9/src/code/entities/18_hookshot_chain.asm) |
| hardware.inc | 2 | Lowercase definitions, aligned `equ` columns, mixed-case hardware symbols and nested indentation convey structure. Keep directive nesting and alignment available to the author. [Hardware constants](https://github.com/gbdev/hardware.inc/blob/f8c7a649fe66/hardware.inc) |

## Scope of the first release

The RGBFMT proposal suggests separate case controls, indentation, line limits, instruction aliases, label placement and macro exceptions. The discussion also considers operator spacing, data padding and instruction substitutions, and calls for formatting to preserve ROM output. Start with layout and case where the role of the token is clear. Line wrapping, alias conversion and moving labels would require more grammar and equivalence coverage. Use the community project list to grow the compatibility corpus. [RGBFMT proposal and discussion](https://github.com/gbdev/rgbds/issues/1796) · [Community corpus](https://github.com/gbdev/rgbds/issues/1611)

## Verification of the initial implementation

On December 5, 2026, we copied the assembly files at the six revisions above to temporary project directories, ran the default formatter on each directory, and ran `rsgbfmt --check` on the result. All 7,725 files passed the second check.

| Project | Files changed on the first pass | Files changed on the second |
| --- | ---: | ---: |
| Pokécrystal | 20 | 0 |
| Pokémon Red | 25 | 0 |
| Polished Crystal | 40 | 0 |
| rtc3test | 6 | 0 |
| LADX | 373 | 0 |
| hardware.inc | 2 | 0 |

For a complete ROM comparison, we assembled, linked and fixed rtc3test before and after formatting using RGBDS 0.4.2 and the ROM settings from its Makefile. Both 32,768-byte outputs had SHA-256 `a271013fb37ea1d927b854798401320b220d57abb3ca77f3d318ceb8a9def30d`. The other five project-wide checks measure formatting stability. [rtc3test Makefile](https://github.com/aaaaaa123456789/rtc3test/blob/80ae792bf1b3/Makefile)

The repository's regression tests use RGBDS 1.0.4. They assemble and link the exact source passed to the formatter and its output, check the bytes, and exercise the default and alternative layouts. The CLI tests also check discovery, nested configuration, error handling, stdin, and non-writing diffs. [Test suite](../tests)

## Path rules and block indentation

We repeated the comparison on the same two Crystal revisions after adding block indentation, aligned reservations and per-file configuration. Counts below are changed source lines. Each change replaces one line.

| Project | Original defaults | Updated defaults | With project path rules |
| --- | ---: | ---: | ---: |
| Pokécrystal | 678 in 20 files | 666 in 14 files | 24 in 13 files |
| Polished Crystal | 1,055 in 40 files | 858 in 26 files | 88 in 23 files |

For Pokécrystal the only configured rule excluded `constants/hardware.inc`. Polished Crystal used the same exclusion and the three style exceptions in the [README](../README.md#configuration). Both projects also passed a separate direct check of the hardware include with `directive_case = "preserve"` as a file override. With the project rules, formatting twice produced zero second-pass changes across all 5,316 files. These corpus checks measure source changes and idempotence.

The four aligned `ds` fields in Pokécrystal's `macros/ram.asm` retain their original columns. The 141 previously changed lines in Polished Crystal's `engine/overworld/load_map_part.asm` now retain their nested repeat indentation. The default still compacts instruction spacing in examples such as `cp  PAD_UP` and `ld b,  6`. Protected macro-argument lines keep their source indentation, even where a neighboring ordinary statement moves to the enclosing block's body indent.
