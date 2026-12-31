//! Checks that spreadsheet applications can find every saved worksheet.

use office_sdk::OfficeDocument;
use office_sdk::xlsx::XlsxDocument;
use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn cells(value: &str) -> Vec<Vec<String>> {
    vec![vec![value.to_string()]]
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut text = String::new();
    ZipArchive::new(Cursor::new(bytes))
        .unwrap()
        .by_name(name)
        .unwrap_or_else(|_| panic!("missing {name}"))
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn attribute(element: &str, name: &str) -> String {
    let start = element.find(&format!(" {name}=\"")).unwrap() + name.len() + 3;
    let value = &element[start..];
    let value = &value[..value.find('"').unwrap()];
    quick_xml::escape::unescape(value).unwrap().into_owned()
}

/// Follows workbook, relationship and content type entries like an application
/// does, and returns the name and XML of each sheet.
fn sheets_seen_by_applications(bytes: &[u8]) -> Vec<(String, String)> {
    let relationships = part(bytes, "xl/_rels/workbook.xml.rels");
    let content_types = part(bytes, "[Content_Types].xml");
    part(bytes, "xl/workbook.xml")
        .split('<')
        .filter(|element| element.starts_with("sheet ") || element.starts_with("x:sheet "))
        .map(|element| {
            let id = attribute(element, "r:id");
            let relationship = relationships
                .split('<')
                .find(|entry| entry.starts_with("Relationship ") && attribute(entry, "Id") == id)
                .unwrap_or_else(|| panic!("no relationship {id}"));
            let path = format!("xl/{}", attribute(relationship, "Target"));
            assert!(path.is_ascii(), "{path}");
            assert!(content_types.contains(&format!("PartName=\"/{path}\"")));
            (attribute(element, "name"), part(bytes, &path))
        })
        .collect()
}

fn names(bytes: &[u8]) -> Vec<String> {
    sheets_seen_by_applications(bytes)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

#[test]
fn applications_find_every_added_sheet_in_order() {
    let added = ["Zebra", "Sales Data", "Résumé & <Co>", "数据", "Sheet1"];
    let mut doc = XlsxDocument::new();
    for name in added {
        doc.add_worksheet(name, &cells(&format!("in {name}")))
            .unwrap();
    }

    let bytes = doc.to_bytes().unwrap();
    assert_eq!(names(&bytes), added);
    for (name, xml) in sheets_seen_by_applications(&bytes) {
        let text = quick_xml::escape::escape(format!("in {name}")).into_owned();
        assert!(xml.contains(&text), "{name}");
    }

    let mut parsed = XlsxDocument::from_bytes(&bytes).unwrap();
    assert_eq!(parsed.worksheets.len(), added.len());
    for name in added {
        assert_eq!(
            parsed.get_worksheet_data(name).unwrap(),
            cells(&format!("in {name}"))
        );
    }

    parsed.add_worksheet("Zebra", &cells("replaced")).unwrap();
    parsed.add_worksheet("Later", &cells("later")).unwrap();
    let bytes = parsed.to_bytes().unwrap();
    assert_eq!(names(&bytes)[..5], added);
    assert_eq!(names(&bytes)[5..], ["Later"]);
    assert!(
        sheets_seen_by_applications(&bytes)[0]
            .1
            .contains("replaced")
    );
}

#[test]
fn names_that_look_like_part_names_stay_apart() {
    let added = ["Sales", "Sales.xml", "sales%2Exml", "xl"];
    let mut doc = XlsxDocument::new();
    for name in added {
        doc.add_worksheet(name, &cells(&format!("in {name}")))
            .unwrap();
    }

    let bytes = doc.to_bytes().unwrap();
    assert_eq!(names(&bytes), added);
    let parsed = XlsxDocument::from_bytes(&bytes).unwrap();
    assert_eq!(parsed.worksheets.len(), added.len());
    for name in added {
        let expected = cells(&format!("in {name}"));
        assert_eq!(parsed.get_worksheet_data(name).unwrap(), expected);
    }
}

#[test]
fn a_new_workbook_keeps_its_empty_sheet() {
    assert_eq!(names(&XlsxDocument::new().to_bytes().unwrap()), ["Sheet1"]);
}

#[test]
fn sheets_inserted_without_add_worksheet_are_listed() {
    let mut doc = XlsxDocument::new();
    let xml = doc.worksheets["sheet1"].clone();
    doc.worksheets.insert("Second".to_string(), xml.clone());
    doc.worksheets.insert("First".to_string(), xml);
    assert_eq!(names(&doc.to_bytes().unwrap()), ["First", "Second"]);

    doc.worksheets.clear();
    assert!(doc.to_bytes().is_err());
}

#[test]
fn a_loaded_workbook_keeps_names_order_and_visibility() {
    const RELATIONSHIPS: &str =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let sheet = |value: &str| {
        format!(
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>{value}</v></c></row></sheetData></worksheet>"#
        )
    };
    let workbook = format!(
        r#"<x:workbook xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{RELATIONSHIPS}"><x:workbookPr/><x:sheets><x:sheet name="Totals" sheetId="7" r:id="rId3"/><x:sheet name="Chart" sheetId="8" r:id="rId1"/><x:sheet name="Raw" sheetId="9" state="hidden" r:id="rId2"/></x:sheets><x:calcPr calcId="1"/></x:workbook>"#
    );
    let relationships = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{RELATIONSHIPS}/chartsheet" Target="chartsheets/sheet1.xml"/><Relationship Id="rId2" Type="{RELATIONSHIPS}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId3" Type="{RELATIONSHIPS}/worksheet" Target="/xl/worksheets/sheet2.xml"/></Relationships>"#
    );
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in [
        ("[Content_Types].xml", "<Types/>".to_string()),
        ("xl/workbook.xml", workbook),
        ("xl/_rels/workbook.xml.rels", relationships),
        ("xl/worksheets/sheet1.xml", sheet("1")),
        ("xl/worksheets/sheet2.xml", sheet("2")),
    ] {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(content.as_bytes()).unwrap();
    }

    let mut doc = XlsxDocument::from_bytes(&writer.finish().unwrap().into_inner()).unwrap();
    assert_eq!(doc.get_worksheet_data("sheet2").unwrap(), cells("2"));
    assert_eq!(doc.get_worksheet_data("Totals").unwrap(), cells("2"));
    doc.add_worksheet("Notes", &cells("3")).unwrap();
    assert!(doc.add_worksheet("totals", &cells("4")).is_err());

    // The name of a new sheet can be the key of a loaded one.
    let mut changed = doc.clone();
    changed.add_worksheet("sheet2", &cells("5")).unwrap();
    assert_eq!(changed.get_worksheet_data("sheet2").unwrap(), cells("5"));
    assert_eq!(changed.get_worksheet_data("Totals").unwrap(), cells("2"));
    changed.add_worksheet("Totals", &cells("6")).unwrap();
    changed.add_worksheet("sheet2", &cells("7")).unwrap();
    let bytes = changed.to_bytes().unwrap();
    let sheets = sheets_seen_by_applications(&bytes);
    let expected = [
        ("Totals", "6"),
        ("Raw", "1"),
        ("Notes", "3"),
        ("sheet2", "7"),
    ];
    assert_eq!(sheets.len(), expected.len());
    let reloaded = XlsxDocument::from_bytes(&bytes).unwrap();
    for ((name, xml), (expected_name, value)) in sheets.iter().zip(expected) {
        assert_eq!(name, expected_name);
        assert!(xml.contains(&format!("<v>{value}</v>")), "{name}");
        assert_eq!(reloaded.get_worksheet_data(name).unwrap(), cells(value));
    }

    // Replacing by the shown name keeps the sheet's place.
    let mut replaced = doc.clone();
    replaced.add_worksheet("Totals", &cells("8")).unwrap();
    let bytes = replaced.to_bytes().unwrap();
    assert_eq!(names(&bytes), ["Totals", "Raw", "Notes"]);
    assert!(
        sheets_seen_by_applications(&bytes)[0]
            .1
            .contains("<v>8</v>")
    );

    let bytes = doc.to_bytes().unwrap();
    assert_eq!(names(&bytes), ["Totals", "Raw", "Notes"]);
    let sheets = sheets_seen_by_applications(&bytes);
    assert!(sheets[0].1.contains("<v>2</v>"));
    assert!(sheets[1].1.contains("<v>1</v>"));
    let workbook = part(&bytes, "xl/workbook.xml");
    assert!(workbook.contains(r#"<x:sheet name="Raw" sheetId="9" state="hidden""#));
    assert!(workbook.contains(r#"<x:calcPr calcId="1"/>"#));
    assert!(!part(&bytes, "[Content_Types].xml").contains("sharedStrings"));
}

#[test]
fn names_that_applications_reject_are_errors() {
    let mut doc = XlsxDocument::new();
    let long = "x".repeat(32);
    for name in ["", &long, "a/b", "[a]", "what?", "'quoted'", "a\nb"] {
        assert!(doc.add_worksheet(name, &cells("1")).is_err(), "{name:?}");
    }
    doc.add_worksheet(&long[1..], &cells("1")).unwrap();
    doc.add_worksheet("Data", &cells("1")).unwrap();
    assert!(doc.add_worksheet("DATA", &cells("2")).is_err());
    doc.add_worksheet("Data", &cells("3")).unwrap();
    assert_eq!(names(&doc.to_bytes().unwrap()), [&long[1..], "Data"]);
}

#[test]
fn words_that_look_like_floats_stay_text() {
    let mut doc = XlsxDocument::new();
    let row = ["NaN", "inf", "-1.5"].map(str::to_string).to_vec();
    doc.add_worksheet("Data", &[row]).unwrap();
    let sheets = sheets_seen_by_applications(&doc.to_bytes().unwrap());
    assert!(sheets[0].1.contains("<t>NaN</t>") && sheets[0].1.contains("<t>inf</t>"));
    assert!(sheets[0].1.contains("<v>-1.5</v>"));
}
