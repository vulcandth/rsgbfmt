# Working on rsgbfmt

Run `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked` before submitting changes. Run `cargo deny --locked check` and generate the license notices using the command in the README. Keep the accepted licenses in `about.toml` and `deny.toml` in sync. For formatter changes, exercise a second formatting pass and test sensitive syntax with RGBDS.

Every assembly sample used to test formatting must assemble successfully with `rgbasm` as part of that test. Use the shared test helper to assemble and link the exact input and output and compare their ROM bytes. Include complete sections, labels, macros and symbols as needed. Run these tests in the normal `cargo test` suite.

## [Attribution](https://gbdev.io/aipolicy.html#attribution)

When AI tools have meaningfully assisted in producing a contribution, it MUST be disclosed with an `Assisted-by` tag in the git commit message, in the following format:
```yaml
  Assisted-by: AGENT_NAME:MODEL_VERSION [TOOL1] [TOOL2]
```

Where:

- `AGENT_NAME` is the name of the AI tool or framework
- `MODEL_VERSION` is the specific model version used
- `[TOOL1] [TOOL2]` are optional specialized analysis tools used (e.g., coccinelle, sparse, smatch, clang-tidy)

Basic development tools (git, gcc, make, editors) should not be listed.

Example:
```yaml
  Assisted-by: Claude:claude-3-opus coccinelle sparse

```
