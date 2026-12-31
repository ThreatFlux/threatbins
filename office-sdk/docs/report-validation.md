# Report validation

What the automated checks cover for the [report renderers](report-rendering.md),
and what still needs a person. All fixtures are synthetic.

## Fixtures

| Fixture in `tests/fixtures/` | Exercises |
| --- | --- |
| `executive-report.json` | The default `executive_v1` template |
| `navigation-report.json` | Internal links to late appendix rows and destinations in PDF, HTML and PowerPoint notes |
| `section-first-report.json` | An opening narrative, long chart labels, a missing observation, a dense native table, paired charts on one slide, definitions and internal section and row links |
| `dense-section-first-report.json` | A three-chart trend section and a 24-row anchored table |

## Automated checks

- `cargo test` covers shared document digests, PDF text and Unicode, native
  editable chart, table and workbook parts, missing points, HTML escaping, source
  and output limits, rejection of changed bytes, and pagination of long rows.
- The section-first tests inspect the actual chart frames, workbook values and
  gaps, table previews, complete notes and internal links. They also cover the
  error for prose that does not fit one slide, the opening HTML landmark and chart
  headings, malformed PowerPoint chart trees, long PDF context and the compact
  table fit boundary.
- `make validate-pptx` renders all four fixtures and validates the presentations
  and their embedded workbooks against Microsoft's Open XML schemas.
- CI builds the default-template artifacts from the published 0.4.0 source and
  checks that the current inspector still accepts them.

## Render a fixture

From the repository root:

```sh
cargo run --manifest-path office-sdk/Cargo.toml --no-default-features --features report --locked --example report_render -- office-sdk/tests/fixtures/section-first-report.json office-sdk/target/section-first section_first_v1
```

`inspect_report` runs the bounded structural inspection on any rendered artifact.

## What is not covered

- The checks are structural. They do not show that the source numbers are right,
  that a person approved the report or that the layout looks good.
- Fit, editing and saving in desktop PowerPoint need a manual check with the
  target version.
- LibreOffice keeps the native chart data when it saves a presentation but drops
  the separate embedded workbook.
- Install the named font where the presentation is opened, or text widths can
  differ.
- Complex-script shaping is not supported, and such text fails validation.
