# ThreatBins

[![Rust CI](https://github.com/ThreatFlux/threatbins/actions/workflows/ci.yml/badge.svg)](https://github.com/ThreatFlux/threatbins/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/office-sdk.svg)](https://crates.io/crates/office-sdk)

Home of [`office-sdk`](office-sdk/README.md), a Rust library and CLI that creates
and reads DOCX, XLSX, PPTX, PDF and EML files and renders structured reports to
PDF, HTML and PowerPoint. The repository also holds sample API servers and a
small C++ demo program.

## Contents

- [Repository layout](#repository-layout)
- [Install](#install)
- [Quick start](#quick-start)
- [API server](#api-server)
- [Development](#development)
- [SDK releases](#sdk-releases)
- [Contributing](#contributing)
- [License](#license)

## Repository layout

| Path | Contents |
| --- | --- |
| [`office-sdk/`](office-sdk/README.md) | The `office-sdk` crate: library, `office-cli`, sample API servers, examples and tests |
| [`docs/API.md`](docs/API.md) | HTTP reference for the sample API server |
| `api-test/` | Stand-alone mock of the API that returns placeholder text instead of real documents |
| [`cpp-sdk/`](cpp-sdk/BUILD.md) | C++17 demo program (base64 and ping helpers) with Make and CMake builds. It does not use the Office SDK |
| `tools/pptx-validation/` | .NET program that checks generated presentations against Microsoft's Open XML schemas |
| `scripts/` | Release planning and CI helpers |

## Install

Add the library to a Rust project, or install the CLI:

```bash
cargo add office-sdk
cargo install office-sdk --locked --bin office-cli
```

Both need Rust 1.98.0 or newer. To build from a checkout:

```bash
git clone https://github.com/ThreatFlux/threatbins.git
cd threatbins/office-sdk
cargo build --release --locked
```

## Quick start

Create a document with the library:

```rust
use office_sdk::OfficeDocument;
use office_sdk::docx::DocxDocument;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut doc = DocxDocument::new();
    doc.add_heading(1, "Status")?;
    doc.add_paragraph("All systems normal.")?;
    doc.save("status.docx")?;
    Ok(())
}
```

Or from the command line:

```bash
office-cli convert document.md --format pdf --title "My Report"
office-cli extract document.pdf
office-cli info document.pdf
```

See the [SDK README](office-sdk/README.md) for the API and its current limits,
and the [CLI guide](office-sdk/CLI_USAGE.md) for every option.

## API server

`office-api-server` is a sample HTTP wrapper around the SDK. It listens on
`http://localhost:3030`, keeps files in memory and has no authentication, so do
not expose it.

```bash
cd office-sdk
cargo run --bin office-api-server
curl http://localhost:3030/health
```

Endpoints and request bodies are in [`docs/API.md`](docs/API.md).

## Development

`rust-toolchain.toml` pins the development toolchain. `make ci` runs the main CI
gate for `office-sdk` and `api-test`: formatting, Clippy, tests, documentation,
dependency audit and a minimum-Rust check. It needs `cargo-audit` and the Rust
1.98.0 toolchain:

```bash
rustup toolchain install 1.98.0 --profile minimal
make ci
```

`make validate-pptx` runs the Open XML schema check and needs the .NET SDK
version pinned in `tools/pptx-validation/global.json`.

## SDK releases

Changes inside `office-sdk/` require a new package version. After Rust CI passes
on `main`, the release workflow verifies and uploads the versioned `.crate` to
GitHub. It then dispatches `publish-crates-io.yml` on `main` to publish the same
package to [crates.io](https://crates.io/crates/office-sdk). A maintainer can
rerun that workflow for an existing GitHub release, passing its package version.
It verifies the registry checksum and skips an upload if the version is already
published.

## Contributing

Open an issue or pull request on
[GitHub](https://github.com/ThreatFlux/threatbins/issues). Add tests for behavior
changes and run `make ci` first.

## License

The `office-sdk` crate is licensed under either the [MIT license](office-sdk/LICENSE-MIT) or the
[Apache License 2.0](office-sdk/LICENSE-APACHE), at your option. The bundled Noto Sans font is
licensed under the
[SIL Open Font License 1.1](office-sdk/assets/fonts/OFL.txt).
