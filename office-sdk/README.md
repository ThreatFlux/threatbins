# Office SDK

[![Crates.io](https://img.shields.io/crates/v/office-sdk.svg)](https://crates.io/crates/office-sdk)
[![Rust CI](https://github.com/ThreatFlux/threatbins/actions/workflows/ci.yml/badge.svg)](https://github.com/ThreatFlux/threatbins/actions/workflows/ci.yml)

A Rust library and CLI that creates and reads DOCX, XLSX, PPTX, PDF and EML files,
converts Markdown, and renders structured reports to PDF, HTML and PowerPoint.

## Contents

- [Installation](#installation)
- [Quick Start](#quick-start)
- [Core Concepts](#core-concepts)
- [Document Types](#document-types)
- [Current limits](#current-limits)
- [Structured reports](#structured-reports)
- [Command line and API server](#command-line-and-api-server)
- [Examples](#examples)
- [Upgrading](#upgrading)
- [Testing](#testing)
- [License](#license)

## Installation

```bash
cargo add office-sdk
```

The minimum supported Rust version is 1.98.0.

| Feature | Default | Enables |
| --- | --- | --- |
| `full` | yes | Every format, `FilesAPI`, the CLI and the API servers |
| `report` | no | Report renderers and the `pptx` and `xlsx` modules |
| `report-model` | no | Report types, validation and digest only |

Services that only render reports can use
`cargo add office-sdk --no-default-features --features report`.

## Quick Start

### Working with DOCX Documents

```rust
use office_sdk::docx::DocxDocument;
use office_sdk::OfficeDocument;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a new document
    let mut doc = DocxDocument::new();

    // Add paragraphs
    doc.add_paragraph("Hello, World!")?;
    doc.add_paragraph("This is created with Office SDK.")?;

    // Save to file
    doc.save("document.docx")?;

    // Load from file
    let loaded_doc = DocxDocument::from_file("document.docx")?;
    let text = loaded_doc.get_text()?;
    println!("Document content: {}", text);

    Ok(())
}
```

### Working with XLSX Spreadsheets

```rust
use office_sdk::xlsx::XlsxDocument;
use office_sdk::OfficeDocument;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a new spreadsheet
    let mut doc = XlsxDocument::new();

    // Create data
    let data = vec![
        vec!["Name".to_string(), "Age".to_string(), "City".to_string()],
        vec!["Alice".to_string(), "30".to_string(), "New York".to_string()],
        vec!["Bob".to_string(), "25".to_string(), "Boston".to_string()],
    ];

    // Add a worksheet. It takes the place of the empty one in a new document.
    doc.add_worksheet("People", &data)?;

    // Save to file
    doc.save("spreadsheet.xlsx")?;

    // Load from file
    let loaded_doc = XlsxDocument::from_file("spreadsheet.xlsx")?;
    let worksheet_data = loaded_doc.get_worksheet_data("People")?;

    for (i, row) in worksheet_data.iter().enumerate() {
        println!("Row {}: {:?}", i + 1, row);
    }

    Ok(())
}
```

### Converting Markdown to DOCX

```rust
use office_sdk::OfficeDocument;
use office_sdk::markdown::MarkdownDocument;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let markdown = "# Document Title\n\nA paragraph.\n\n- Item 1\n- Item 2\n";
    let docx = MarkdownDocument::from_markdown(markdown)?.to_docx()?;
    docx.save("converted.docx")?;
    println!("{}", docx.get_text()?);
    Ok(())
}
```

### Working with PPTX Presentations

```rust
use office_sdk::pptx::PptxDocument;
use office_sdk::OfficeDocument;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a new presentation
    let mut doc = PptxDocument::new();

    // Add slides
    doc.add_slide("Welcome", &["Introduction slide", "Created with Office SDK"])?;
    doc.add_slide("Features", &["Slide management", "Text extraction"])?;

    // Save to file
    doc.save("presentation.pptx")?;

    // Load from file
    let loaded_doc = PptxDocument::from_file("presentation.pptx")?;
    let slides = loaded_doc.get_all_slides()?;

    for (i, slide) in slides.iter().enumerate() {
        println!("Slide {}: {}", i + 1, slide.title);
        for content in &slide.content {
            println!("  - {}", content);
        }
    }

    // Extract all text
    let all_text = loaded_doc.get_slide_text()?;
    println!("All presentation text:\n{}", all_text);

    Ok(())
}
```

## Core Concepts

### OfficeDocument Trait

All document types implement the `OfficeDocument` trait:

```rust,ignore
pub trait OfficeDocument {
    fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> where Self: Sized;
    fn from_bytes(data: &[u8]) -> Result<Self> where Self: Sized;
    fn to_bytes(&self) -> Result<Vec<u8>>;
    fn save<P: AsRef<Path>>(&self, path: P) -> Result<()>;
}
```

### Error Handling

Operations return `office_sdk::Result`, with `OfficeError` as the error type:

```rust
use office_sdk::docx::DocxDocument;
use office_sdk::{OfficeDocument, OfficeError};

match DocxDocument::from_file("missing.docx") {
    Ok(_) => println!("Document loaded"),
    Err(OfficeError::Io(e)) => println!("IO error: {e}"),
    Err(OfficeError::InvalidFormat(msg)) => println!("Invalid format: {msg}"),
    Err(e) => println!("Other error: {e}"),
}
```

## Document Types

### DOCX

`DocxDocument` provides:

- `add_paragraph(text)`, `add_heading(level, text)`, `add_code_block(code)`,
  `add_quote(text)` and `add_horizontal_rule()`
- `add_bulleted_list_item(text)` and `add_numbered_list_item(text, number)`
- `create_table(headers, rows)` for simple tables and `add_table(table)` for
  tables with cell colors and alignment
- `with_author(name)`, `with_title(title)` and `with_subject(subject)`
- `get_text()` to extract the text

### XLSX

`XlsxDocument` provides `add_worksheet(name, data)`,
`get_worksheet_data(name)`, `get_text()` and setters for the document properties.
Saved worksheets keep the order in which they were added, and names follow the
rules of spreadsheet applications: 1 to 31 characters without `[ ] : * ? / \`.
Loading and saving a workbook keeps its worksheets with their names, order and
visibility, but not its chart sheets. Saving returns an error when no visible
worksheet is left.

### PPTX

`PptxDocument` provides:

- `add_slide(title, content)`, `add_title_slide(title, subtitle)` and
  `add_image_slide(...)`
- `add_slide_notes(slide_id, notes)` and `set_slide_size(size)`
- `get_slide_content(slide_id)`, `get_all_slides()` and `get_slide_text()`

### PDF

`PdfDocument` provides `add_a4_page()` and other page sizes, `add_text(...)`,
`add_heading(...)`, `add_table(...)`, `add_rectangle(...)`, `add_line(...)` and
`get_text()`.

`set_password_protection(user, owner)` encrypts the saved file, and
`set_encryption_level(...)` and `set_permissions(...)` choose the cipher and what
readers allow. Give different user and owner passwords to restrict readers: with
only a user password, the same password opens the file as its owner, without the
restrictions. Following the restrictions is up to each reader application. The default is AES-128; choose `EncryptionLevel::Aes256Bit` unless
old readers must open the file. `from_file_with_password` and
`from_bytes_with_password` read a protected file. If the protection cannot be
applied, `save` returns an error and writes nothing.

### EML

`EmlDocument` provides `set_from`, `add_to`, `add_cc`, `set_subject`,
`set_text_body`, `set_html_body`, `add_attachment` and `get_text()`.

### Markdown

`MarkdownDocument` provides `from_markdown(text)`, `to_markdown()`, `to_docx()`
and `from_docx(docx)`. It understands headings, paragraphs, code blocks, flat
ordered and unordered lists, blockquotes and `___` horizontal rules. A `---` or
`***` line is read as a list item.

## Current limits

Some API calls only change the in-memory document. These parts are not written to
the saved file, or other applications do not show them:

- **PDF:** the writer saves text, table cell text, rectangles and lines, always in
  Helvetica. Images, other shapes, bookmarks, annotations, form fields,
  attachments, JavaScript and layers are not saved. Permissions are saved only
  together with a password. Versions before 0.7.2 ignored the password and saved
  the file unencrypted.
- **XLSX:** charts, tables, images and page setup are not saved. Loading a file and
  saving it again drops its chart sheets.
- **DOCX:** page size, orientation and margins are not saved. Styles, numbering,
  images and VBA projects are stored in the archive without the relationships that
  connect them to the text, so headings and lists open as plain paragraphs and
  images do not appear. Loading a file and saving it again drops its images and
  resets its document properties.
- **PPTX:** animations are stored as SDK data and do not play in PowerPoint.
- **Markdown:** inline markup and tables stay as literal text, and a paragraph
  that starts with `**bold**` is read as a list item. `from_docx` recovers the
  text only, not headings, lists or paragraphs.

## Structured reports

The [`report` API](docs/report-rendering.md) renders one versioned document to
PDF, offline HTML and native editable widescreen PowerPoint, with bounded layout,
source and output digests, speaker notes and structural inspection. From
`office-sdk/` in a checkout, run:

```sh
cargo run --example report_render -- tests/fixtures/executive-report.json output/reports
```

See [report validation](docs/report-validation.md) for what the tests check.

## Command line and API server

- [`office-cli`](CLI_USAGE.md) converts Markdown and text, extracts text and prints
  document information.
- `office-api-server` is a sample HTTP server for local trials. See the
  [API reference](https://github.com/ThreatFlux/threatbins/blob/main/docs/API.md).

## Examples

Run an example from `office-sdk/`. It writes its files to the current directory:

```bash
cargo run --example docx_example
cargo run --example xlsx_example
cargo run --example pptx_example
cargo run --example pdf_example
cargo run --example eml_example
cargo run --example markdown_conversion
```

## Upgrading

- **0.7:** `pdf::Color::to_printpdf_color()` returns `printpdf::Color` from
  printpdf 0.14. If you use that type directly, upgrade printpdf to 0.14 too.
- **0.6:** the same type came from printpdf 0.13.
- **0.5:** adds the opt-in `section_first_v1` report template.
- **0.4:** public document and storage dates use `office_sdk::Timestamp`. See the
  [timestamp migration guide](docs/maintained-time.md).
- **0.3:** updates mail-parser to 1.0 and the PDF and ZIP libraries, and raises the
  minimum Rust version to 1.98.0, which mail-parser requires.

Versions from 0.6.0 are on crates.io. Each version from 0.3.0 is also an immutable
[GitHub release](https://github.com/ThreatFlux/threatbins/releases) tagged
`office-sdk-vX.Y.Z`, with the Cargo source package and its SHA-256 checksum.

## Testing

```bash
cargo test --locked
```

`make ci` in the repository root runs the main CI gate.

## License

Licensed under either the [MIT license](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option. The bundled Noto Sans font is licensed
under the [SIL Open Font License 1.1](assets/fonts/OFL.txt).
