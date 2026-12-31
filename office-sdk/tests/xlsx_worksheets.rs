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
    for name in [
        "",
        &long,
        "a/b",
        "[a]",
        "what?",
        "'quoted'",
        "a\nb",
        "a\u{FFFE}",
        "\u{FFFF}",
    ] {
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

const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

/// Builds a workbook from the XML inside `<workbook>`, `(ID, target)` pairs and
/// `(part, value)` pairs. Each worksheet part holds its value in one cell.
fn workbook(content: &str, targets: &[(&str, &str)], parts: &[(&str, &str)]) -> Vec<u8> {
    let relationships: String = targets
        .iter()
        .map(|(id, target)| {
            format!(
                r#"<Relationship Id="{id}" Type="{RELATIONSHIPS}/worksheet" Target="{target}"/>"#
            )
        })
        .collect();
    let mut files = vec![
        ("[Content_Types].xml".to_string(), "<Types/>".to_string()),
        (
            "xl/workbook.xml".to_string(),
            format!(r#"<workbook xmlns="{MAIN}" xmlns:r="{RELATIONSHIPS}">{content}</workbook>"#),
        ),
        (
            "xl/_rels/workbook.xml.rels".to_string(),
            format!("<Relationships>{relationships}</Relationships>"),
        ),
    ];
    for (name, value) in parts {
        let path = match name.strip_prefix("../../") {
            Some(path) => path.to_string(),
            None => format!("xl/worksheets/{name}"),
        };
        files.push((
            path,
            format!(
                r#"<worksheet xmlns="{MAIN}"><sheetData><row r="1"><c r="A1"><v>{value}</v></c></row></sheetData></worksheet>"#
            ),
        ));
    }
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(content.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn round_trip(bytes: &[u8]) -> Vec<u8> {
    XlsxDocument::from_bytes(bytes).unwrap().to_bytes().unwrap()
}

#[test]
fn part_names_that_decode_alike_stay_apart_in_any_order() {
    let content = r#"<sheets><sheet name="Encoded" sheetId="1" r:id="a"/><sheet name="Plain" sheetId="2" r:id="b"/><sheet name="Numbered" sheetId="3" r:id="c"/></sheets>"#;
    let mut targets = [
        ("a", "worksheets/A%2BB.xml"),
        ("b", "worksheets/A+B.xml"),
        ("c", "worksheets/A+B-2.xml"),
    ];
    let parts = [("A%2BB.xml", "1"), ("A+B.xml", "2"), ("A+B-2.xml", "3")];
    for plain in [
        "worksheets/A+B.xml",
        "Worksheets/A+B.xml",
        "worksheets/a+b.XML",
    ] {
        targets[1].1 = plain;
        for order in [[0, 1, 2], [1, 0, 2], [2, 1, 0], [2, 0, 1], [0, 2, 1]] {
            let saved = round_trip(&workbook(content, &targets, &order.map(|i| parts[i])));
            let shown = names(&saved);
            assert_eq!(shown, ["Encoded", "Plain", "Numbered"], "{plain} {order:?}");
            let reloaded = XlsxDocument::from_bytes(&saved).unwrap();
            for (name, value) in shown.iter().zip(["1", "2", "3"]) {
                assert_eq!(reloaded.get_worksheet_data(name).unwrap(), cells(value));
            }
        }
    }
}

#[test]
fn an_empty_sheet_that_was_added_or_loaded_is_kept() {
    for name in ["sheet1", "Sheet1", "Blank"] {
        let mut doc = XlsxDocument::new();
        doc.add_worksheet(name, &[]).unwrap();
        doc.add_worksheet("Data", &cells("1")).unwrap();
        let saved = doc.to_bytes().unwrap();
        assert_eq!(names(&saved), [name, "Data"]);
        assert_eq!(names(&round_trip(&saved)), [name, "Data"]);

        // Adding it again replaces it.
        doc.add_worksheet(name, &cells("2")).unwrap();
        let saved = doc.to_bytes().unwrap();
        assert_eq!(names(&saved), [name, "Data"]);
        assert!(
            sheets_seen_by_applications(&saved)[0]
                .1
                .contains("<v>2</v>")
        );
    }

    let saved = XlsxDocument::new().to_bytes().unwrap();
    let mut loaded = XlsxDocument::from_bytes(&saved).unwrap();
    loaded.add_worksheet("Data", &cells("1")).unwrap();
    assert_eq!(names(&loaded.to_bytes().unwrap()), ["Sheet1", "Data"]);

    // The starter sheet is kept once it has content.
    let mut doc = XlsxDocument::new();
    let filled = doc.worksheets["sheet1"].replace("<sheetData>", "<sheetData><row r=\"1\"/>");
    doc.worksheets.insert("sheet1".to_string(), filled);
    doc.add_worksheet("Data", &cells("1")).unwrap();
    assert_eq!(names(&doc.to_bytes().unwrap()), ["Sheet1", "Data"]);
}

#[test]
fn a_workbook_without_a_visible_worksheet_is_an_error() {
    for state in ["hidden", "veryHidden"] {
        let content = format!(
            r#"<sheets><sheet name="Chart" sheetId="1" r:id="chart"/><sheet name="Data" sheetId="2" state="{state}" r:id="data"/></sheets>"#
        );
        let targets = [
            ("chart", "chartsheets/sheet1.xml"),
            ("data", "worksheets/sheet1.xml"),
        ];
        let bytes = workbook(&content, &targets, &[("sheet1.xml", "1")]);
        let mut doc = XlsxDocument::from_bytes(&bytes).unwrap();
        let error = doc.to_bytes().unwrap_err().to_string();
        assert!(error.contains("visible"), "{error}");

        // A new sheet can take the name of the chart sheet that is not kept.
        doc.add_worksheet("Chart", &cells("2")).unwrap();
        let saved = doc.to_bytes().unwrap();
        let workbook = part(&saved, "xl/workbook.xml");
        assert_eq!(names(&saved), ["Data", "Chart"]);
        assert_eq!(workbook.matches(&format!(r#"state="{state}""#)).count(), 1);
    }
}

#[test]
fn every_spelling_of_a_relationship_target_finds_its_part() {
    for target in [
        "worksheets/sheet1.xml",
        "./worksheets/sheet1.xml",
        "/xl/worksheets/sheet1.xml",
        "../xl/./worksheets/sheet1.xml",
        "worksheets/Sheet1.xml",
        "Worksheets/sheet1.XML",
        "/XL/WORKSHEETS/SHEET1.XML",
        "worksheets/sheet%31.xml",
    ] {
        let content = r#"<sheets><sheet name="Budget" sheetId="1" state="hidden" r:id="a"/><sheet name="Notes" sheetId="2" r:id="b"/></sheets>"#;
        let targets = [("a", target), ("b", "worksheets/sheet2.xml")];
        let parts = [("sheet1.xml", "1"), ("sheet2.xml", "2")];
        let bytes = workbook(content, &targets, &parts);
        let doc = XlsxDocument::from_bytes(&bytes).unwrap();
        assert_eq!(doc.get_worksheet_data("Budget").unwrap(), cells("1"));
        let saved = doc.to_bytes().unwrap();
        assert_eq!(names(&saved), ["Budget", "Notes"], "{target}");
        let reloaded = XlsxDocument::from_bytes(&saved).unwrap();
        assert_eq!(reloaded.get_worksheet_data("Budget").unwrap(), cells("1"));
        assert_eq!(reloaded.get_worksheet_data("Notes").unwrap(), cells("2"));
        let saved = part(&saved, "xl/workbook.xml");
        assert!(saved.contains(r#"name="Budget" sheetId="1" state="hidden""#));
    }
}

#[test]
fn worksheet_parts_can_have_any_case_and_folder() {
    let content = r#"<sheets><sheet name="Budget" sheetId="1" r:id="a"/><sheet name="Notes" sheetId="2" r:id="b"/></sheets>"#;
    let targets = [("a", "worksheets/first.xml"), ("b", "/data/second.xml")];
    let parts = [("First.XML", "1"), ("../../data/second.xml", "2")];
    let saved = round_trip(&workbook(content, &targets, &parts));
    assert_eq!(names(&saved), ["Budget", "Notes"]);
    let reloaded = XlsxDocument::from_bytes(&saved).unwrap();
    assert_eq!(reloaded.get_worksheet_data("Budget").unwrap(), cells("1"));
    assert_eq!(reloaded.get_worksheet_data("Notes").unwrap(), cells("2"));
}

#[test]
fn parts_that_the_workbook_does_not_list_do_not_become_sheets() {
    let long = format!("{}.xml", "x".repeat(40));
    let content = r#"<sheets><sheet name="Data" sheetId="1" r:id="a"/></sheets>"#;
    let targets = [("a", "worksheets/sheet1.xml")];
    let parts = [("sheet1.xml", "1"), ("sheet9.xml", "9"), (&long, "9")];
    let mut doc = XlsxDocument::from_bytes(&workbook(content, &targets, &parts)).unwrap();
    assert_eq!(names(&doc.to_bytes().unwrap()), ["Data"]);

    let xml = doc.worksheets["sheet1"].clone();
    doc.worksheets.insert("Inserted".to_string(), xml);
    assert_eq!(names(&doc.to_bytes().unwrap()), ["Data", "Inserted"]);
}

#[test]
fn loading_a_chart_only_workbook_adds_no_worksheet() {
    let content = r#"<sheets><sheet name="Chart" sheetId="1" r:id="chart"/></sheets>"#;
    let targets = [("chart", "chartsheets/sheet1.xml")];
    for parts in [&[][..], &[("sheet9.xml", "9")]] {
        let bytes = workbook(content, &targets, parts);
        let mut doc = XlsxDocument::from_bytes(&bytes).unwrap();
        assert!(doc.worksheets.is_empty());
        assert!(doc.to_bytes().is_err());

        doc.add_worksheet("Data", &cells("1")).unwrap();
        assert_eq!(names(&doc.to_bytes().unwrap()), ["Data"]);
    }
}

#[test]
fn a_new_sheet_gets_an_unused_id_even_after_the_highest_one() {
    let content = r#"<sheets><sheet name="Last" sheetId="4294967295" r:id="a"/></sheets>"#;
    let bytes = workbook(content, &[("a", "worksheets/a.xml")], &[("a.xml", "1")]);
    let mut doc = XlsxDocument::from_bytes(&bytes).unwrap();
    doc.add_worksheet("Data", &cells("2")).unwrap();
    let workbook = part(&doc.to_bytes().unwrap(), "xl/workbook.xml");
    assert!(workbook.contains(r#"<sheet name="Last" sheetId="4294967295""#));
    assert!(workbook.contains(r#"<sheet name="Data" sheetId="1""#));
}

#[test]
fn namespaces_declared_on_the_sheets_element_are_kept() {
    let content = format!(
        r#"<s:sheets xmlns:s="{MAIN}"><s:sheet name="Data" sheetId="1" r:id="a"/></s:sheets>"#
    );
    let targets = [("a", "worksheets/sheet1.xml")];
    let saved = round_trip(&workbook(&content, &targets, &[("sheet1.xml", "1")]));
    let saved = part(&saved, "xl/workbook.xml");
    assert!(saved.contains(&format!(r#"<s:sheets xmlns:s="{MAIN}">"#)));
    assert!(saved.contains(r#"<s:sheet name="Data""#));
}

#[test]
fn references_by_position_follow_their_sheets() {
    let content = r#"<bookViews><workbookView xWindow='5' firstSheet="1" activeTab="3"/><workbookView activeTab="1"/><workbookView/></bookViews><sheets><sheet name="Hidden" sheetId="1" state="hidden" r:id="a"/><sheet name="Chart" sheetId="2" r:id="chart"/><sheet name="B" sheetId="3" r:id="b"/><sheet name="C" sheetId="4" r:id="c"/></sheets><definedNames><definedName name="Global">B!$A$1</definedName><definedName name="Lost" localSheetId="1">B!$A$1</definedName><definedName name="Kept" localSheetId="2">B!$A$1</definedName><definedName name="First" localSheetId="0">Hidden!$A$1</definedName></definedNames>"#;
    let targets = [
        ("a", "worksheets/a.xml"),
        ("b", "worksheets/b.xml"),
        ("c", "worksheets/c.xml"),
        ("chart", "chartsheets/sheet1.xml"),
    ];
    let parts = [("a.xml", "1"), ("b.xml", "2"), ("c.xml", "3")];
    let mut doc = XlsxDocument::from_bytes(&workbook(content, &targets, &parts)).unwrap();
    // Adding a sheet first must not lose the original positions.
    doc.add_worksheet("Later", &cells("4")).unwrap();
    let saved = doc.to_bytes().unwrap();
    assert_eq!(names(&saved), ["Hidden", "B", "C", "Later"]);
    let xml = part(&saved, "xl/workbook.xml");
    for expected in [
        r#"<workbookView xWindow="5" activeTab="2" firstSheet="1"/>"#,
        r#"<workbookView activeTab="1" firstSheet="0"/>"#,
        r#"<definedNames><definedName name="Global">B!$A$1</definedName><definedName name="Kept" localSheetId="1">B!$A$1</definedName><definedName name="First" localSheetId="0">"#,
    ] {
        assert!(xml.contains(expected), "{expected}\n{xml}");
    }

    // Losing the last sheet shifts nothing, but the active tab must still exist.
    let content = r#"<bookViews><workbookView activeTab="1"/></bookViews><sheets><sheet name="B" sheetId="1" r:id="b"/><sheet name="Chart" sheetId="2" r:id="chart"/></sheets>"#;
    let saved = round_trip(&workbook(content, &targets, &[("b.xml", "2")]));
    let xml = part(&saved, "xl/workbook.xml");
    assert!(xml.contains(r#"activeTab="0""#), "{xml}");

    // Without a loss the workbook stays as it was written.
    let content = r#"<bookViews><workbookView  activeTab='1'/></bookViews><sheets><sheet name="B" sheetId="1" r:id="b"/><sheet name="C" sheetId="2" r:id="c"/></sheets>"#;
    let saved = round_trip(&workbook(content, &targets, &parts[1..]));
    assert!(part(&saved, "xl/workbook.xml").contains("<workbookView  activeTab='1'/>"));
}
