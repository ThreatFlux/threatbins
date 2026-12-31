# Office SDK Demo Document

This is a sample input for the Office SDK CLI.

## Introduction

The Office SDK provides document creation and conversion tools for:

- Microsoft Word (DOCX) documents
- Excel spreadsheets (XLSX)
- PowerPoint presentations (PPTX)
- PDF documents

## Key Features

### Document Creation
The SDK supports creating documents from:
- Markdown files
- Plain text
- Structured data
- Multiple input sources

### Advanced Capabilities
Our implementation includes:
- Headings, lists, quotes and code blocks
- Document metadata
- Multi-format conversion

## Technical Implementation

```rust
use office_sdk::OfficeDocument;
use office_sdk::pdf::PdfDocument;

let mut doc = PdfDocument::new();
doc.set_title("My Document");
doc.add_a4_page().unwrap();
doc.add_text(0, "Hello World!", 100.0, 700.0, "Helvetica", 12.0).unwrap();
doc.save("output.pdf").unwrap();
```

## Conclusion

The Office SDK CLI provides an interface for document creation and conversion workflows.
