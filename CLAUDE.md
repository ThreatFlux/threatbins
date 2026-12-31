# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

The repository's product is the `office-sdk` crate in `office-sdk/`: a Rust library and CLI that creates and reads DOCX, XLSX, PPTX, PDF and EML files and renders structured reports. There is no Cargo workspace; `office-sdk/` and `api-test/` are separate packages with their own lockfiles.

## Repository Structure

- **`office-sdk/`** - Library, CLI, sample API servers, examples and tests
- **`docs/API.md`** - HTTP reference for the sample API server
- **`api-test/`** - Stand-alone mock of the API server that returns placeholder text
- **`cpp-sdk/`** - C++ demo program, unrelated to the Office SDK
- **`tools/pptx-validation/`** - .NET Open XML schema validator for generated presentations
- **`scripts/`** - Release planning (`office_release.py`, with tests) and a CI timestamp check

## Key Commands

From the repository root:

```bash
make ci               # Main CI gate: fmt, clippy, check, test, docs, audit, minimum Rust
make ci-focused       # Narrower checks for dependency work
make validate-pptx    # Open XML schema check, needs the pinned .NET SDK
```

`make` calls `cargo +1.101.0` and `cargo +1.98.0` explicitly, so both toolchains must be installed, and `make audit` needs `cargo-audit`.

From `office-sdk/`:

```bash
cargo build --locked
cargo test --locked
cargo test --locked --test integration_tests
cargo run --example report_render -- tests/fixtures/executive-report.json output/reports
```

The service feature sets must also keep working:

```bash
cargo test --lib --test maintained_time --no-default-features --features report --locked
cargo test --lib --test report_model --no-default-features --features report-model --locked
```

Examples are in `office-sdk/examples/` and write their output to the current directory. `files_api_example` needs an existing `output/` directory. `advanced_pptx_simple` currently stops with an image error.

### CLI

```bash
cargo run --bin office-cli -- convert document.md --format pdf --title "My Report"
cargo run --bin office-cli -- extract document.pdf
cargo run --bin office-cli -- info document.pdf
```

`--force` and `--verbose` go before the subcommand. See `office-sdk/CLI_USAGE.md`.

### API servers

```bash
cargo run --bin office-api-server     # Full FilesAPI wrapper, described in docs/API.md
cargo run --bin simple-api-server     # Fewer endpoints, real documents
cargo run --bin standalone-api        # Placeholder documents
cargo run --bin minimal-api           # Placeholder documents
```

All of them listen on `127.0.0.1:3030`.

## Architecture

- **`src/lib.rs`** - Feature-gated modules and the `OfficeDocument` trait
- **`src/docx.rs`**, **`src/xlsx.rs`**, **`src/pptx.rs`**, **`src/pdf.rs`**, **`src/eml.rs`** - One module per format
- **`src/markdown.rs`** - Markdown parsing and DOCX conversion
- **`src/files.rs`**, **`src/files/`** - `FilesAPI` with builders, converters and storage
- **`src/report/`** - Structured report model, renderers and inspector (see `docs/report-rendering.md`)
- **`src/error.rs`**, **`src/utils.rs`** - Error type and ZIP/XML helpers
- **`src/bin/`** - `office-cli-simple.rs` is built as `office-cli` and `api-server.rs` as `office-api-server`

`src/bin/office-cli.rs` and `src/cli/` are not part of any build target. Edit `office-cli-simple.rs` to change the CLI.

All document types implement the `OfficeDocument` trait:

```rust
pub trait OfficeDocument {
    fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> where Self: Sized;
    fn from_bytes(data: &[u8]) -> Result<Self> where Self: Sized;
    fn to_bytes(&self) -> Result<Vec<u8>>;
    fn save<P: AsRef<Path>>(&self, path: P) -> Result<()>;
}
```

### Features

- `full` (default) - Everything: all formats, `FilesAPI`, CLI and API servers
- `report` - Report renderers plus the `pptx`, `xlsx` and `utils` modules
- `report-model` - Report types, validation and digest only

## Working in this repository

- Any change inside `office-sdk/` needs a new package version, because the release workflow refuses changed inputs under a published version. Merging a new version to `main` publishes it.
- Some setters only change in-memory state that is not written to the file. The limits are listed in `office-sdk/README.md`; update that list when an exporter changes.
- Add unit tests beside the module and integration tests in `office-sdk/tests/`. Check the bytes written, not only the in-memory state.
- Use `OfficeError` for errors and propagate failures from archive entries and XML instead of panicking.
