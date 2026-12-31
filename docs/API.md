# API server reference

`office-api-server` (`office-sdk/src/bin/api-server.rs`) is a sample HTTP
wrapper around the Office SDK's `FilesAPI`:

```bash
cd office-sdk
cargo run --bin office-api-server
```

It listens on `127.0.0.1:3030`. It has no authentication or rate limiting,
allows cross-origin requests from any site and keeps generated files in memory
until it stops. Use it for local trials only.

## Endpoints

| Method and path | Purpose |
| --- | --- |
| `GET /health` | Returns `"OK"` |
| `GET /formats` | Lists the format names |
| `POST /documents` | Creates one document from text |
| `POST /batch` | Creates several documents |
| `POST /convert` | Converts an uploaded document |
| `GET /download/<id>` | Downloads a generated file |
| `GET /stats` | Reports `FilesAPI` storage. The server does not store its files there, so the counts stay at zero |

Format names are case-sensitive: `Docx`, `Xlsx`, `Pptx`, `Pdf`, `Eml` and
`Markdown`.

Every endpoint except `/download` answers with the same envelope:

```json
{"success": true, "data": "OK", "error": null}
```

A document that cannot be created returns HTTP 200 with `"success": false` and a
message in `error`. A body that does not match the expected JSON returns HTTP 400
with a plain-text message.

## Create a document

```bash
curl -X POST http://localhost:3030/documents \
  -H 'Content-Type: application/json' \
  -d '{"format": "Pdf", "content": "# Report\n\nBody text"}'
```

```json
{
  "success": true,
  "data": {
    "filename": "document.pdf",
    "size": 1405,
    "format": "Pdf",
    "mime_type": "application/pdf",
    "download_url": "/download/79892218-94a7-4622-8e02-a6375c0b2bca"
  },
  "error": null
}
```

For `Xlsx`, `content` with a comma or tab is read as comma-separated rows. Other
text becomes one cell per line; blank lines are skipped. For `Pptx`, a line that
holds only `---` starts a new slide. The split needs Unix line endings (`\n---\n`), so
text with Windows line endings stays on one slide.

Two fields are optional:

- `template`: `business`, `report` or `letter` for `Docx`, and `documentation`,
  `readme`, `blog` or `notes` for `Markdown`. For `Pdf`, any template makes
  headings appear as plain text. The name does not matter for `Xlsx` and `Pptx`
  either, but any template changes how `content` is read. `Xlsx` then always
  splits lines at commas, trims the cells and keeps empty lines as rows. `Pptx`
  then uses the first line of each slide as its title and keeps Markdown marks
  such as `#` as text. `Eml` ignores it.
- `metadata`: when present it must contain `keywords`, `created`, `modified` and
  `properties`. `title`, `author`, `subject`, `description` and
  `last_modified_by` may be left out. The title also sets the file name; for
  `Eml`, the subject does when there is one.

```json
{
  "format": "Pdf",
  "content": "# Report\n\nBody text",
  "metadata": {
    "title": "Quarterly Report",
    "keywords": [],
    "created": "2026-01-01T00:00:00Z",
    "modified": "2026-01-01T00:00:00Z",
    "properties": {}
  }
}
```

## Create several documents

`data` is a list of the same objects that `/documents` returns. One failure fails
the whole request. `filename` and `template` are accepted but have no effect.

```bash
curl -X POST http://localhost:3030/batch \
  -H 'Content-Type: application/json' \
  -d '{"requests": [
        {"format": "Docx", "content": "First document"},
        {"format": "Pdf", "content": "Second document"}
      ]}'
```

## Convert a document

`content` is the source file as an array of byte values, not a string. The
conversion goes through the document's plain text, so formatting, images and
tables are not carried over. When both formats are the same, the original bytes
come back unchanged. This converts the Markdown text `# Hi` to PDF:

```bash
curl -X POST http://localhost:3030/convert \
  -H 'Content-Type: application/json' \
  -d '{"content": [35, 32, 72, 105], "source_format": "Markdown", "target_format": "Pdf"}'
```

## Download a file

Use the `download_url` from the answer, here the one from the example above:

```bash
download_url="/download/79892218-94a7-4622-8e02-a6375c0b2bca"
curl "http://localhost:3030${download_url}" -o document.pdf
```

A file is sent as `application/octet-stream`. An unknown ID returns HTTP 200
with an empty `text/plain` body.

## Other sample servers

These use the same port and a smaller API (`/health`, `/formats`, `/documents`
and `/download/<id>`) with lowercase format names and optional `title` and
`author` fields:

| Binary | Output |
| --- | --- |
| `simple-api-server` | Real documents |
| `standalone-api` | Placeholder text; adds `GET /files` |
| `minimal-api` | Placeholder text; adds `GET /files` |

The `api-test/` crate is a separate mock that also has `/convert`, `/batch` and
`/stats`.
