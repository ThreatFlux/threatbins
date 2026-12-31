# Office SDK CLI

`office-cli` creates Office documents from Markdown or plain text, extracts text
from existing documents and prints information about them.

## Installation

```bash
cargo install office-sdk --locked --bin office-cli
```

Or build it from `office-sdk/` in a checkout. The binary is
`target/release/office-cli`:

```bash
cargo build --release --locked --bin office-cli
```

## Commands

| Command | Purpose |
| --- | --- |
| `convert [INPUT]` | Convert a Markdown or text file, or `--text`, to another format |
| `create <TEXT>` | Create a document from text given on the command line |
| `extract <INPUT>` | Extract text from a DOCX, XLSX, PPTX, PDF or EML file |
| `info <INPUT>` | Show size, format and basic statistics |

`--verbose` (`-v`) and `--force` (`-f`) are global options and go **before** the
command:

```bash
office-cli --force convert document.md --format pdf
```

After the command, `-f` means `--format`, and `--force` is rejected.

### convert and create

| Option | Meaning |
| --- | --- |
| `-f`, `--format` | `docx`, `xlsx`, `pptx`, `pdf` (default), `eml` or `text` |
| `-o`, `--output` | Output path. By default the name comes from the input file or the title |
| `-t`, `--text` | Text to convert instead of an input file (`convert` only) |
| `--title` | Document title. Also used as the EML subject |
| `--author` | Document author. Used as the EML sender, so give an email address there |

```bash
office-cli convert report.md --format docx --output report-final.docx
office-cli convert --text "Meeting moved to 3 pm" --format pdf --title "Notice"
office-cli create "Meeting moved to 3 pm" --title "Notice" --format docx
```

The input must be UTF-8 text. `convert` cannot read DOCX, XLSX, PPTX, PDF or EML
files; use `extract` to get their text first. An existing output file is not
overwritten without `--force`.

### extract

```bash
office-cli extract document.docx --output extracted.txt
```

Use `--output` when another program reads the text. Without it the text is
printed between the CLI's banner and status lines.

### info

```bash
office-cli info document.pdf
```

PDF output lists pages, images, annotations, form fields and security. EML output
lists the sender, subject, recipients and attachments. The other formats show
text length, worksheets or slides.

## How Markdown is converted

| Format | Result |
| --- | --- |
| `docx` | Headings, paragraphs, bulleted and numbered lists, quotes, code blocks and `___` rules. A `---` or `***` line becomes a list item. Tables and inline markup such as `**bold**` stay as literal text. Other applications show headings and lists as plain paragraphs; see [Current limits](README.md#current-limits). `--title` and `--author` are not applied |
| `pdf` | `#` and `##` become headings. Every other line is written as it appears in the source, without wrapping |
| `pptx` | Each `#` heading starts a slide and the lines under it become its content. Text before the first `#` is dropped, and input without a `#` heading produces no slides |
| `xlsx` | One row per non-empty line, with the line number and its text, in a worksheet named `Markdown Content`. Spreadsheet applications open the file with an empty first sheet; see [Current limits](README.md#current-limits). `--title` and `--author` are not applied |
| `eml` | A message with text and HTML parts, addressed to `recipient@example.com` |
| `text` | Markdown input unchanged. Plain text input comes out with each line trimmed and ending in LF, as described below |

Plain text input is handled the same way, except that each line is trimmed
first, so leading and trailing spaces are dropped. Every line, including an
unterminated last line, then ends in LF, and CRLF line endings become LF, so
`hello` with no final newline comes out as `hello` and a newline. A `--title` is
added as a `#` heading at the top.

## Examples

`sample.md` in this directory is a ready-made input:

```bash
office-cli convert sample.md --format pdf --title "PDF Demo"
office-cli convert sample.md --format docx
office-cli extract sample.pdf
office-cli info sample.docx
```

Convert every Markdown file in a directory:

```bash
for file in *.md; do
    office-cli --force convert "$file" --format pdf
done
```

The CLI exits with a non-zero status when a command fails.
