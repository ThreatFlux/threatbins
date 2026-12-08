# ThreatBins

A comprehensive Office document SDK and API testing suite built with Rust, designed for defensive security tasks involving safe document creation and conversion.

## Overview

ThreatBins provides a robust SDK for working with various Office document formats, including:
- Microsoft Word (DOCX)
- Microsoft Excel (XLSX)
- Microsoft PowerPoint (PPTX)
- PDF documents
- Email (EML) files
- Markdown conversion

## Features

- **Safe Document Parsing**: Memory-safe operations using Rust's safety guarantees
- **Multiple Format Support**: Comprehensive support for Office formats, PDF, and email
- **CLI Tools**: Command-line interface for document conversion and manipulation
- **API Server**: RESTful API for document operations
- **Markdown Conversion**: Bidirectional conversion between Markdown and Office formats
- **Security Focused**: Designed for defensive security tasks with proper error handling

## Project Structure

```
threatbins/
├── office-sdk/        # Main Rust SDK implementation
│   ├── src/          # Source code
│   ├── examples/     # Usage examples
│   └── tests/        # Integration tests
├── cpp-sdk/          # C++ SDK implementation
├── api-test/         # API testing utilities
└── docs/             # Documentation
```

## Quick Start

### Prerequisites

- Rust 1.98.0 or higher for the current SDK
- Cargo (Rust package manager)
- .NET SDK 11.0.100 for the optional `make validate-pptx` schema validator

### Installation

```bash
# Clone the repository
git clone git@github.com:ThreatFlux/threatbins.git
cd threatbins

# Build the project
cd office-sdk
cargo build --release
```

### Basic Usage

#### CLI Tool

```bash
# Convert Markdown to PDF
cargo run --bin office-cli convert document.md --format pdf --title "My Report"

# Convert Markdown to DOCX
cargo run --bin office-cli convert document.md --format docx --title "Business Report"

# Extract text from PDF
cargo run --bin office-cli extract document.pdf

# Get document info
cargo run --bin office-cli info document.pdf
```

#### API Server

```bash
# Start the API server
cargo run --bin office-api-server

# The server will start on http://localhost:3000
```

### Running Examples

```bash
cd office-sdk
cargo run --example docx_example
cargo run --example xlsx_example
cargo run --example pptx_example
cargo run --example pdf_example
cargo run --example markdown_conversion
```

## Development

### Running Tests

```bash
cd office-sdk
cargo test

# Run with output
cargo test -- --nocapture
```

### Building Documentation

```bash
cargo doc --open
```

## Publishing office-sdk to crates.io

`.github/workflows/release.yml` runs after a successful `Rust CI` push to `main`.
It packages `office-sdk`, creates the immutable `office-sdk-vX.Y.Z` GitHub
release with the `.crate` and its SHA256 receipt, and then its `crates-io` job
publishes that same source package to [crates.io](https://crates.io/crates/office-sdk):

- The job runs in the `crates-io` GitHub environment and only after the GitHub
  release exists and its assets verify.
- It rebuilds the package from the released commit and refuses to publish unless
  the bytes match the release checksum; after publishing it waits for the
  crates.io index and checks that the index checksum matches too.
- It is idempotent: a version already on crates.io with the same checksum is a
  no-op, while a different checksum fails the run.
- It authenticates with crates.io
  [Trusted Publishing](https://crates.io/docs/trusted-publishing) (GitHub OIDC
  via `rust-lang/crates-io-auth-action`), so no long-lived token is stored.

### One-time bootstrap

Trusted Publishing can only be configured for a crate that already exists, so
the very first publication uses a temporary API token:

1. On crates.io (Account Settings -> API Tokens) create a token with only the
   `publish-new` scope, restricted to the crate name `office-sdk`, with a short
   expiry.
2. In this repository (Settings -> Environments -> `crates-io`) add it as the
   environment secret `CARGO_REGISTRY_TOKEN`. Keep the environment's deployment
   branches limited to `main`.
3. Re-run the latest `Release Office SDK` workflow run (or merge the next `main`
   change); the `crates-io` job publishes the current version with the token.
4. On crates.io open `office-sdk` -> Settings -> Trusted Publishing and add a
   GitHub publisher: owner `ThreatFlux`, repository `threatbins`, workflow
   `release.yml`, environment `crates-io`.
5. Delete the `CARGO_REGISTRY_TOKEN` environment secret and revoke the token on
   crates.io. Later releases authenticate only through Trusted Publishing; the
   job warns while the bootstrap secret is still present.

## API Endpoints

The API server provides the following endpoints:

- `POST /api/convert` - Convert between document formats
- `POST /api/extract` - Extract text from documents
- `GET /api/info` - Get document information
- `POST /api/merge` - Merge multiple documents
- `POST /api/split` - Split documents

See `API_TESTING.md` for detailed API documentation and examples.

## Security

This SDK is designed for defensive security tasks:
- Safe parsing of Office documents
- Secure file handling with proper error management
- Memory-safe operations using Rust's safety guarantees
- Input validation for all document parsing

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

## License

The Office SDK is dual-licensed under MIT OR Apache-2.0; see
[office-sdk/LICENSE-MIT](office-sdk/LICENSE-MIT) and
[office-sdk/LICENSE-APACHE](office-sdk/LICENSE-APACHE).

## Support

For issues, questions, or suggestions, please open an issue on GitHub.
