# Working on rsgbfmt

Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` before submitting changes. For formatter changes, exercise a second formatting pass and test sensitive syntax with RGBDS.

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
