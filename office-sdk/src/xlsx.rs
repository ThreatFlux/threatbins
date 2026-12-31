use crate::OfficeDocument;
use crate::Timestamp;
use crate::error::{OfficeError, Result};
use crate::utils::{
    decode_xml_reference, decode_xml_text, read_zip_entry, read_zip_entry_bytes,
    validate_office_format,
};
use quick_xml::{
    Reader,
    events::attributes::{AttrError, Attribute},
    events::{BytesStart, Event},
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[derive(Debug, Clone)]
pub struct XlsxDocument {
    pub workbook: String,
    pub worksheets: HashMap<String, String>,
    pub shared_strings: Option<String>,
    pub styles: Option<String>,
    pub relationships: Option<String>,
    pub app_properties: Option<String>,
    pub core_properties: Option<String>,

    // Advanced features matching DOCX
    pub author: String,
    pub title: String,
    pub subject: String,
    pub keywords: String,
    pub description: String,
    pub category: String,
    pub created: Timestamp,
    pub modified: Timestamp,
    pub last_modified_by: String,
    pub revision: u32,
    pub page_setup: PageSetup,
    pub images: HashMap<String, ImageInfo>,
    pub charts: HashMap<String, Chart>,
    pub vba_project: Option<Vec<u8>>,
    pub tables: HashMap<String, Table>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaperSize {
    Letter,
    A4,
    A3,
    Legal,
    Tabloid,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PageOrientation {
    Portrait,
    Landscape,
}

#[derive(Debug, Clone)]
pub struct PageSetup {
    pub paper_size: PaperSize,
    pub orientation: PageOrientation,
    pub margin_top: f64,
    pub margin_bottom: f64,
    pub margin_left: f64,
    pub margin_right: f64,
    pub margin_header: f64,
    pub margin_footer: f64,
    pub scale: u32,
    pub fit_to_width: Option<u32>,
    pub fit_to_height: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct ImageInfo {
    pub id: String,
    pub data: Vec<u8>,
    pub content_type: String,
    pub width: u32,
    pub height: u32,
    pub alt_text: String,
}

#[derive(Debug, Clone)]
pub struct Chart {
    pub id: String,
    pub chart_type: ChartType,
    pub title: String,
    pub data_range: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub enum ChartType {
    Column,
    Line,
    Pie,
    Bar,
    Area,
    Scatter,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub id: String,
    pub name: String,
    pub range: String,
    pub headers: Vec<String>,
    pub data: Vec<Vec<String>>,
    pub style: TableStyle,
}

#[derive(Debug, Clone)]
pub struct TableStyle {
    pub name: String,
    pub show_first_column: bool,
    pub show_last_column: bool,
    pub show_row_stripes: bool,
    pub show_column_stripes: bool,
}

#[derive(Debug, Clone)]
pub struct Worksheet {
    pub name: String,
    pub data: Vec<Vec<String>>,
}

impl Default for PageSetup {
    fn default() -> Self {
        PageSetup {
            paper_size: PaperSize::Letter,
            orientation: PageOrientation::Portrait,
            margin_top: 0.75,
            margin_bottom: 0.75,
            margin_left: 0.7,
            margin_right: 0.7,
            margin_header: 0.3,
            margin_footer: 0.3,
            scale: 100,
            fit_to_width: None,
            fit_to_height: None,
        }
    }
}

impl Default for TableStyle {
    fn default() -> Self {
        TableStyle {
            name: "TableStyleMedium2".to_string(),
            show_first_column: false,
            show_last_column: false,
            show_row_stripes: true,
            show_column_stripes: false,
        }
    }
}

impl Default for XlsxDocument {
    fn default() -> Self {
        Self::new()
    }
}

impl XlsxDocument {
    pub fn new() -> Self {
        let now = Timestamp::now();
        let mut doc = XlsxDocument {
            workbook: Self::default_workbook_xml(),
            worksheets: HashMap::new(),
            shared_strings: Some(Self::default_shared_strings_xml()),
            styles: Some(Self::default_styles_xml()),
            relationships: Some(Self::default_relationships_xml()),
            app_properties: Some(Self::default_app_xml()),
            core_properties: Some(Self::default_core_xml()),

            // Enhanced metadata
            author: "Office SDK".to_string(),
            title: "New Spreadsheet".to_string(),
            subject: "".to_string(),
            keywords: "".to_string(),
            description: "".to_string(),
            category: "".to_string(),
            created: now,
            modified: now,
            last_modified_by: "Office SDK".to_string(),
            revision: 1,
            page_setup: PageSetup::default(),
            images: HashMap::new(),
            charts: HashMap::new(),
            vba_project: None,
            tables: HashMap::new(),
        };

        doc.worksheets
            .insert(STARTER_SHEET_KEY.to_string(), Self::default_worksheet_xml());
        doc
    }

    /// Adds a worksheet, or replaces the one that applications show as `name`.
    ///
    /// Saved worksheets keep the order in which they were added. The empty sheet
    /// of a new document is saved only when nothing else was added.
    ///
    /// A new sheet is stored in [`worksheets`](Self::worksheets) under `name`. If a
    /// loaded sheet with another name already uses that key, as `sheet2` can, the
    /// loaded sheet moves to a key made from its own name.
    ///
    /// # Errors
    ///
    /// Returns an error when spreadsheet applications would reject `name`: it is
    /// empty, longer than 31 characters, contains one of `[ ] : * ? / \\`, starts or
    /// ends with an apostrophe, or differs from another sheet only by case.
    pub fn add_worksheet(&mut self, name: &str, data: &[Vec<String>]) -> Result<()> {
        let worksheet_xml = self.create_worksheet_xml(data)?;
        let mut sheets = SheetList::parse(&self.workbook)?;
        // An unused starter sheet and sheets without stored cells take no names.
        let named = |sheet: &&SheetEntry| {
            self.worksheets.contains_key(&sheet.key()) && !self.is_unused_starter(sheet)
        };

        let mut entries = sheets.entries.iter().filter(named);
        if let Some(sheet) = entries.find(|sheet| sheet.name == name) {
            self.worksheets.insert(sheet.key(), worksheet_xml);
            return Ok(());
        }
        validate_sheet_name(name)?;
        let lowercase = name.to_lowercase();
        let mut entries = sheets.entries.iter().filter(named);
        if entries.any(|sheet| sheet.name.to_lowercase() == lowercase) {
            return Err(OfficeError::InvalidFormat(format!(
                "The workbook already has a sheet named {name}"
            )));
        }

        sheets
            .entries
            .retain(|sheet| sheet.key() != name || !self.is_unused_starter(sheet));
        let mut moved = None;
        if let Some(sheet) = sheets.entries.iter_mut().find(|sheet| sheet.key() == name) {
            if self.worksheets.contains_key(name) {
                let key = unused_key(&sheet.name, &self.worksheets);
                sheet.set_key(&key);
                moved = Some(key);
            } else {
                sheet.set_key("");
            }
        }
        sheets.push(name, name);
        let workbook = sheets.write(|_, sheet| sheet.relationship_id.clone());

        self.workbook = workbook;
        let previous = self.worksheets.insert(name.to_string(), worksheet_xml);
        if let (Some(key), Some(previous)) = (moved, previous) {
            self.worksheets.insert(key, previous);
        }
        Ok(())
    }

    /// Whether `sheet` is the starter sheet and nobody has put anything in it.
    fn is_unused_starter(&self, sheet: &SheetEntry) -> bool {
        sheet.relationship_id == STARTER_SHEET_ID
            && self.worksheets.get(STARTER_SHEET_KEY) == Some(&Self::default_worksheet_xml())
    }

    /// Lists every stored worksheet in the workbook, in saving order.
    ///
    /// # Errors
    ///
    /// Returns an error when applications could not open the result: no visible
    /// sheet is left, or a name is invalid or used twice.
    fn sheets_to_save(&self) -> Result<SheetList<'_>> {
        let mut sheets = SheetList::parse(&self.workbook)?;
        let mut seen = HashSet::new();
        sheets.entries.retain(|sheet| {
            let key = sheet.key();
            self.worksheets.contains_key(&key) && seen.insert(key)
        });

        // `worksheets` is public, so it can hold sheets the workbook does not list.
        let mut unlisted: Vec<_> = self
            .worksheets
            .keys()
            .filter(|key| !seen.contains(*key))
            .collect();
        unlisted.sort();
        for key in unlisted {
            validate_sheet_name(key)?;
            sheets.push(key, key);
        }

        if sheets.entries.len() > 1 {
            sheets
                .entries
                .retain(|sheet| !self.is_unused_starter(sheet));
        }

        if sheets.entries.is_empty() {
            return Err(OfficeError::InvalidFormat(
                "A workbook needs at least one worksheet".to_string(),
            ));
        }
        if !sheets.entries.iter().any(SheetEntry::is_visible) {
            return Err(OfficeError::InvalidFormat(
                "A workbook needs at least one visible worksheet, and only hidden ones can be \
                 saved. Chart sheets are not kept"
                    .to_string(),
            ));
        }
        let mut names = HashSet::new();
        for sheet in &sheets.entries {
            if !names.insert(sheet.name.to_lowercase()) {
                return Err(OfficeError::InvalidFormat(format!(
                    "The workbook has more than one sheet named {}",
                    sheet.name
                )));
            }
        }
        Ok(sheets)
    }

    pub fn set_author(&mut self, author: &str) {
        self.author = author.to_string();
        self.last_modified_by = author.to_string();
        self.modified = Timestamp::now();
    }

    pub fn set_title(&mut self, title: &str) {
        self.title = title.to_string();
        self.modified = Timestamp::now();
    }

    pub fn set_subject(&mut self, subject: &str) {
        self.subject = subject.to_string();
        self.modified = Timestamp::now();
    }

    pub fn set_description(&mut self, description: &str) {
        self.description = description.to_string();
        self.modified = Timestamp::now();
    }

    pub fn set_keywords(&mut self, keywords: &str) {
        self.keywords = keywords.to_string();
        self.modified = Timestamp::now();
    }

    pub fn set_category(&mut self, category: &str) {
        self.category = category.to_string();
        self.modified = Timestamp::now();
    }

    pub fn set_page_size(&mut self, paper_size: PaperSize) {
        self.page_setup.paper_size = paper_size;
    }

    pub fn set_orientation(&mut self, orientation: PageOrientation) {
        self.page_setup.orientation = orientation;
    }

    /// Set top, bottom, left and right margins in inches.
    pub fn set_margins(&mut self, top: f64, bottom: f64, left: f64, right: f64) {
        self.page_setup.margin_top = top;
        self.page_setup.margin_bottom = bottom;
        self.page_setup.margin_left = left;
        self.page_setup.margin_right = right;
    }

    pub fn set_scale(&mut self, scale: u32) {
        self.page_setup.scale = scale;
    }

    /// Add a chart to the document's in-memory chart collection.
    pub fn add_chart(
        &mut self,
        chart_type: ChartType,
        title: &str,
        data_range: &str,
        width: u32,
        height: u32,
    ) -> Result<String> {
        let id = format!("chart{}", self.charts.len() + 1);
        self.charts.insert(
            id.clone(),
            Chart {
                id: id.clone(),
                chart_type,
                title: title.to_string(),
                data_range: data_range.to_string(),
                width,
                height,
            },
        );
        self.modified = Timestamp::now();
        Ok(id)
    }

    /// Add a table to the document's in-memory table collection.
    pub fn create_table(
        &mut self,
        name: &str,
        range: &str,
        headers: &[&str],
        data: &[Vec<&str>],
    ) -> Result<String> {
        let id = format!("table{}", self.tables.len() + 1);
        self.tables.insert(
            id.clone(),
            Table {
                id: id.clone(),
                name: name.to_string(),
                range: range.to_string(),
                headers: headers.iter().map(|value| value.to_string()).collect(),
                data: data
                    .iter()
                    .map(|row| row.iter().map(|value| value.to_string()).collect())
                    .collect(),
                style: TableStyle::default(),
            },
        );
        self.modified = Timestamp::now();
        Ok(id)
    }

    /// Store an already compiled VBA project (vbaProject.bin).
    pub fn add_vba_macro(&mut self, vba_data: Vec<u8>) -> Result<()> {
        self.vba_project = Some(vba_data);
        self.modified = Timestamp::now();
        Ok(())
    }

    pub fn has_vba_macros(&self) -> bool {
        self.vba_project.is_some()
    }

    pub fn get_vba_project(&self) -> Option<&Vec<u8>> {
        self.vba_project.as_ref()
    }

    pub fn get_text(&self) -> Result<String> {
        let mut names: Vec<_> = self.worksheets.keys().collect();
        names.sort();
        let mut text = String::new();
        for name in names {
            for row in self.get_worksheet_data(name)? {
                text.push_str(&row.join("\t"));
                text.push('\n');
            }
        }
        Ok(text)
    }

    pub fn get_document_stats(&self) -> DocumentStats {
        DocumentStats {
            worksheet_count: self.worksheets.len(),
            image_count: self.images.len(),
            chart_count: self.charts.len(),
            table_count: self.tables.len(),
            total_cells: self
                .worksheets
                .keys()
                .filter_map(|name| self.get_worksheet_data(name).ok())
                .flatten()
                .map(|row| row.len())
                .sum(),
            has_vba: self.has_vba_macros(),
            author: self.author.clone(),
            created: self.created,
            modified: self.modified,
        }
    }

    fn create_core_properties(&self) -> String {
        use quick_xml::escape::escape;
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
<dc:creator>{}</dc:creator><dc:title>{}</dc:title><dc:subject>{}</dc:subject><dc:description>{}</dc:description><cp:keywords>{}</cp:keywords><cp:category>{}</cp:category><cp:lastModifiedBy>{}</cp:lastModifiedBy><cp:revision>{}</cp:revision><dcterms:created xsi:type="dcterms:W3CDTF">{}</dcterms:created><dcterms:modified xsi:type="dcterms:W3CDTF">{}</dcterms:modified>
</cp:coreProperties>"#,
            escape(&self.author),
            escape(&self.title),
            escape(&self.subject),
            escape(&self.description),
            escape(&self.keywords),
            escape(&self.category),
            escape(&self.last_modified_by),
            self.revision,
            self.created
                .display_with_offset(jiff::tz::Offset::UTC)
                .to_string(),
            self.modified
                .display_with_offset(jiff::tz::Offset::UTC)
                .to_string()
        )
    }

    /// Reads a worksheet by its key in [`worksheets`](Self::worksheets) or, when no
    /// key matches, by the name that applications show.
    pub fn get_worksheet_data(&self, sheet_name: &str) -> Result<Vec<Vec<String>>> {
        let worksheet_xml = self
            .worksheets
            .get(sheet_name)
            .or_else(|| {
                let sheets = SheetList::parse(&self.workbook).ok()?;
                let sheet = sheets
                    .entries
                    .iter()
                    .find(|sheet| sheet.name == sheet_name)?;
                self.worksheets.get(&sheet.key())
            })
            .ok_or_else(|| OfficeError::MissingFile(format!("Worksheet: {}", sheet_name)))?;

        self.parse_worksheet_data(worksheet_xml)
    }

    fn create_worksheet_xml(&self, data: &[Vec<String>]) -> Result<String> {
        let mut xml = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
    <sheetData>"#,
        );

        for (row_idx, row) in data.iter().enumerate() {
            xml.push_str(&format!("\n        <row r=\"{}\">", row_idx + 1));

            for (col_idx, cell_value) in row.iter().enumerate() {
                let col_letter = self.number_to_column(col_idx + 1);
                let cell_ref = format!("{}{}", col_letter, row_idx + 1);

                // Rust also parses "NaN" and "inf", which are text in a spreadsheet.
                if cell_value.parse::<f64>().is_ok_and(f64::is_finite) {
                    xml.push_str(&format!(
                        "\n            <c r=\"{}\"><v>{}</v></c>",
                        cell_ref, cell_value
                    ));
                } else {
                    xml.push_str(&format!(
                        "\n            <c r=\"{}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
                        cell_ref,
                        quick_xml::escape::escape(cell_value)
                    ));
                }
            }

            xml.push_str("\n        </row>");
        }

        xml.push_str("\n    </sheetData>\n</worksheet>");
        Ok(xml)
    }

    fn parse_worksheet_data(&self, worksheet_xml: &str) -> Result<Vec<Vec<String>>> {
        let mut reader = Reader::from_str(worksheet_xml);
        reader.config_mut().trim_text(false);

        let mut buf = Vec::new();
        let mut data = Vec::new();
        let mut current_row = Vec::new();
        let mut current_row_num = 0;
        let mut in_cell_value = false;
        let mut current_cell_value = String::new();

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => match e.name().as_ref() {
                    "row" => {
                        if let Some(Ok(attr)) = e
                            .attributes()
                            .find(|attr| attr.as_ref().map(|a| a.key.as_ref()) == Ok("r"))
                            && let Ok(row_num) = attr.value.parse::<usize>()
                        {
                            while data.len() < row_num - 1 {
                                data.push(Vec::new());
                            }
                            current_row = Vec::new();
                            current_row_num = row_num - 1;
                        }
                    }
                    "v" | "t" => {
                        in_cell_value = true;
                        current_cell_value.clear();
                    }
                    _ => {}
                },
                Ok(Event::Text(e)) if in_cell_value => {
                    current_cell_value.push_str(&decode_xml_text(&e)?);
                }
                Ok(Event::GeneralRef(reference)) if in_cell_value => {
                    current_cell_value.push_str(&decode_xml_reference(&reference)?);
                }
                Ok(Event::End(ref e)) => match e.name().as_ref() {
                    "row" => {
                        if data.len() <= current_row_num {
                            data.resize(current_row_num + 1, Vec::new());
                        }
                        data[current_row_num] = current_row.clone();
                    }
                    "v" | "t" => {
                        current_row.push(std::mem::take(&mut current_cell_value));
                        in_cell_value = false;
                    }
                    _ => {}
                },
                Ok(Event::Eof) => break,
                Err(e) => return Err(OfficeError::XmlParsing(e)),
                _ => {}
            }
            buf.clear();
        }

        Ok(data)
    }

    fn number_to_column(&self, mut num: usize) -> String {
        let mut result = String::new();
        while num > 0 {
            num -= 1;
            result = ((b'A' + (num % 26) as u8) as char).to_string() + &result;
            num /= 26;
        }
        result
    }

    pub fn add_image<P: AsRef<Path>>(
        &mut self,
        image_path: P,
        alt_text: Option<&str>,
    ) -> Result<String> {
        use std::io::Read;

        let path = image_path.as_ref();
        let mut file = fs::File::open(path)?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)?;

        let content_type = match path.extension().and_then(|s| s.to_str()) {
            Some("png") => "image/png",
            Some("jpg") | Some("jpeg") => "image/jpeg",
            Some("gif") => "image/gif",
            Some("bmp") => "image/bmp",
            _ => "image/png", // default
        }
        .to_string();

        self.add_image_from_bytes(&buffer, &content_type, alt_text)
    }

    pub fn add_image_from_bytes(
        &mut self,
        image_data: &[u8],
        content_type: &str,
        alt_text: Option<&str>,
    ) -> Result<String> {
        let image_id = format!("image{}", self.images.len() + 1);

        // Use image crate to get dimensions
        let (width, height) = match image::load_from_memory(image_data) {
            Ok(img) => (img.width(), img.height()),
            Err(_) => (100, 100), // default dimensions
        };

        let image_info = ImageInfo {
            id: image_id.clone(),
            data: image_data.to_vec(),
            content_type: content_type.to_string(),
            width,
            height,
            alt_text: alt_text.unwrap_or("").to_string(),
        };

        self.images.insert(image_id.clone(), image_info);

        Ok(image_id)
    }

    pub fn add_image_to_worksheet(
        &mut self,
        _worksheet_name: &str,
        image_id: &str,
        _col: u32,
        _row: u32,
        _width_cells: Option<u32>,
        _height_cells: Option<u32>,
    ) -> Result<()> {
        if !self.images.contains_key(image_id) {
            return Err(OfficeError::MissingFile(format!(
                "Image not found: {}",
                image_id
            )));
        }

        // For now, we'll store the image reference in the images HashMap
        // A full implementation would modify the worksheet XML to include drawing relationships
        // and create the necessary xl/drawings/ and xl/media/ entries in the ZIP

        Ok(())
    }

    fn default_workbook_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
    <sheets>
        <sheet name="Sheet1" sheetId="1" r:id="starter:sheet1" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"/>
    </sheets>
</workbook>"#.to_string()
    }

    fn default_worksheet_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
    <sheetData>
    </sheetData>
</worksheet>"#
            .to_string()
    }

    fn default_shared_strings_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
</sst>"#
            .to_string()
    }

    fn default_styles_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
    <numFmts count="0"/>
    <fonts count="1">
        <font>
            <sz val="11"/>
            <name val="Calibri"/>
        </font>
    </fonts>
    <fills count="1">
        <fill>
            <patternFill patternType="none"/>
        </fill>
    </fills>
    <borders count="1">
        <border>
            <left/>
            <right/>
            <top/>
            <bottom/>
            <diagonal/>
        </border>
    </borders>
    <cellStyleXfs count="1">
        <xf numFmtId="0" fontId="0" fillId="0" borderId="0"/>
    </cellStyleXfs>
    <cellXfs count="1">
        <xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>
    </cellXfs>
</styleSheet>"#
            .to_string()
    }

    fn default_relationships_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
    <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#.to_string()
    }

    fn default_app_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties">
    <Application>Office SDK</Application>
</Properties>"#
            .to_string()
    }

    fn default_core_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties">
    <dc:creator xmlns:dc="http://purl.org/dc/elements/1.1/">Office SDK</dc:creator>
</cp:coreProperties>"#.to_string()
    }

    fn default_content_types_xml() -> String {
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
    <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
    <Default Extension="xml" ContentType="application/xml"/>
    <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
    <Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>
</Types>"#.to_string()
    }

    fn workbook_relationships_xml(&self, parts: &[String]) -> String {
        const BASE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let mut xml = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        );
        let mut add = |id: &str, kind: &str, target: &str| {
            xml.push_str(&format!(
                "\n    <Relationship Id=\"{id}\" Type=\"{BASE}/{kind}\" Target=\"{target}\"/>"
            ));
        };
        for (index, part) in parts.iter().enumerate() {
            add(
                &saved_sheet_id(index),
                "worksheet",
                &format!("worksheets/{part}.xml"),
            );
        }
        if self.styles.is_some() {
            add("rIdStyles", "styles", "styles.xml");
        }
        if self.shared_strings.is_some() {
            add("rIdSharedStrings", "sharedStrings", "sharedStrings.xml");
        }
        xml.push_str("\n</Relationships>");
        xml
    }
}

/// Key of the empty sheet that a new document starts with.
const STARTER_SHEET_KEY: &str = "sheet1";
/// The `r:id` of the starter sheet in [`XlsxDocument::workbook`]. A sheet that was
/// added or loaded has another ID, so an empty one is not mistaken for the starter.
const STARTER_SHEET_ID: &str = "starter:sheet1";
/// Marks a sheet's `r:id` in [`XlsxDocument::workbook`] that names its key in
/// [`XlsxDocument::worksheets`]. Saving replaces it with a relationship ID.
const SHEET_KEY_PREFIX: &str = "worksheet:";

fn content_type_override(part: &str, kind: &str) -> String {
    format!(
        "    <Override PartName=\"{part}\" ContentType=\"application/vnd.openxmlformats-officedocument.{kind}+xml\"/>\n"
    )
}

fn saved_sheet_id(index: usize) -> String {
    format!("rIdSheet{}", index + 1)
}

struct SheetEntry {
    /// Position in the workbook that was read; `None` for a new sheet.
    position: Option<usize>,
    name: String,
    sheet_id: u32,
    state: Option<String>,
    relationship_id: String,
}

impl SheetEntry {
    /// The key of this sheet in [`XlsxDocument::worksheets`].
    fn key(&self) -> String {
        if self.relationship_id == STARTER_SHEET_ID {
            return STARTER_SHEET_KEY.to_string();
        }
        match self.relationship_id.strip_prefix(SHEET_KEY_PREFIX) {
            Some(key) => key.to_string(),
            // Workbook XML without readable relationships: `rId2` is `sheet2`.
            None => self.relationship_id.replacen("rId", "sheet", 1),
        }
    }

    fn set_key(&mut self, key: &str) {
        self.relationship_id = format!("{SHEET_KEY_PREFIX}{key}");
    }

    fn is_visible(&self) -> bool {
        self.state.as_deref().is_none_or(|state| state == "visible")
    }
}

/// `wanted`, or a numbered variant of it when `used` already has that key.
fn unused_key(wanted: &str, used: &HashMap<String, String>) -> String {
    let mut key = wanted.to_string();
    let mut number = 2;
    while used.contains_key(&key) {
        key = format!("{wanted}-{number}");
        number += 1;
    }
    key
}

/// The `<sheets>` element of a workbook and the XML around it.
struct SheetList<'a> {
    before: &'a str,
    /// Namespace prefix of the workbook elements, including the colon.
    prefix: String,
    /// Attributes of the element as written, such as namespace declarations.
    attributes: String,
    /// How many sheets the element listed when it was read.
    read: usize,
    entries: Vec<SheetEntry>,
    after: &'a str,
}

impl<'a> SheetList<'a> {
    fn parse(workbook: &'a str) -> Result<Self> {
        let mut reader = Reader::from_str(workbook);
        let mut buf = Vec::new();
        let mut start = None;
        let mut prefix = String::new();
        let mut attributes = String::new();
        let mut entries = Vec::new();

        loop {
            let position = reader.buffer_position() as usize;
            let event = reader.read_event_into(&mut buf)?;
            let end = match &event {
                Event::Start(element) | Event::Empty(element) => {
                    let element_name = element.name();
                    let element_name = element_name.as_ref();
                    let (element_prefix, local_name) = match element_name.rfind(':') {
                        Some(colon) => element_name.split_at(colon + 1),
                        None => ("", element_name),
                    };
                    if local_name == "sheets" {
                        start = Some(position);
                        prefix = element_prefix.to_string();
                        attributes = element.attributes_raw().trim_end().to_string();
                    } else if local_name == "sheet" && start.is_some() {
                        entries.push(Self::parse_entry(entries.len(), element)?);
                    }
                    local_name == "sheets" && matches!(event, Event::Empty(_))
                }
                Event::End(element) => element.name().as_ref().rsplit(':').next() == Some("sheets"),
                Event::Eof => {
                    return Err(OfficeError::InvalidFormat(
                        "The workbook has no complete sheets element".to_string(),
                    ));
                }
                _ => false,
            };
            if end && let Some(start) = start {
                return Ok(SheetList {
                    before: &workbook[..start],
                    prefix,
                    attributes,
                    read: entries.len(),
                    entries,
                    after: &workbook[reader.buffer_position() as usize..],
                });
            }
            buf.clear();
        }
    }

    fn parse_entry(position: usize, element: &BytesStart<'_>) -> Result<SheetEntry> {
        let mut entry = SheetEntry {
            position: Some(position),
            name: String::new(),
            sheet_id: 0,
            state: None,
            relationship_id: String::new(),
        };
        for attribute in element.attributes() {
            let (key, value) = xml_attribute(attribute)?;
            match key.as_str() {
                "name" => entry.name = value,
                "sheetId" => entry.sheet_id = value.parse().unwrap_or(0),
                "state" => entry.state = Some(value),
                key if key.ends_with(":id") => entry.relationship_id = value,
                _ => {}
            }
        }
        Ok(entry)
    }

    fn push(&mut self, name: &str, key: &str) {
        let used: HashSet<u32> = self.entries.iter().map(|sheet| sheet.sheet_id).collect();
        self.entries.push(SheetEntry {
            position: None,
            name: name.to_string(),
            sheet_id: (1..).find(|id| !used.contains(id)).unwrap_or(1),
            state: None,
            relationship_id: format!("{SHEET_KEY_PREFIX}{key}"),
        });
    }

    fn write(&self, relationship_id: impl Fn(usize, &SheetEntry) -> String) -> String {
        use quick_xml::escape::escape;
        let prefix = &self.prefix;
        let mut xml = format!("{}<{prefix}sheets{}>", self.before, self.attributes);
        for (index, sheet) in self.entries.iter().enumerate() {
            let state = sheet.state.as_ref().map_or(String::new(), |state| {
                format!(" state=\"{}\"", escape(state.as_str()))
            });
            xml.push_str(&format!(
                "\n        <{prefix}sheet name=\"{}\" sheetId=\"{}\"{state} r:id=\"{}\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"/>",
                escape(sheet.name.as_str()),
                sheet.sheet_id,
                escape(relationship_id(index, sheet)),
            ));
        }
        xml.push_str(&format!("\n    </{prefix}sheets>{}", self.after));
        xml
    }
}

/// Updates what refers to a sheet by its position, such as the active tab, after
/// `sheets` lost some of the sheets that were read. A name that belongs to a lost
/// sheet goes too, and a view of one shows the first visible sheet.
fn renumber_sheet_references(workbook: String, sheets: &SheetList<'_>) -> Result<String> {
    let moved: HashMap<usize, usize> = sheets
        .entries
        .iter()
        .enumerate()
        .filter_map(|(index, sheet)| Some((sheet.position?, index)))
        .collect();
    if moved.len() == sheets.read && moved.iter().all(|(old, new)| old == new) {
        return Ok(workbook);
    }
    let mut entries = sheets.entries.iter();
    let first_visible = entries.position(SheetEntry::is_visible).unwrap_or(0);

    let mut reader = Reader::from_str(&workbook);
    let mut buf = Vec::new();
    let mut xml = String::with_capacity(workbook.len());
    let mut copied = 0;
    loop {
        let start = reader.buffer_position() as usize;
        let event = reader.read_event_into(&mut buf)?;
        let end = reader.buffer_position() as usize;
        let (element, is_empty) = match &event {
            Event::Start(element) => (element, false),
            Event::Empty(element) => (element, true),
            Event::Eof => break,
            _ => {
                buf.clear();
                continue;
            }
        };
        let position = |name: &str| -> Result<Option<usize>> {
            for attribute in element.attributes() {
                let (key, value) = xml_attribute(attribute)?;
                if key == name {
                    return Ok(value.parse().ok());
                }
            }
            Ok(None)
        };
        match element.local_name().as_ref() {
            "workbookView" => {
                // Both attributes default to the first sheet.
                let positions = ["activeTab", "firstSheet"].map(|name| {
                    let old = position(name)?.unwrap_or(0);
                    Ok((name, *moved.get(&old).unwrap_or(&first_visible)))
                });
                let positions: Vec<_> = positions.into_iter().collect::<Result<_>>()?;
                xml.push_str(&workbook[copied..start]);
                xml.push_str(&with_positions(element, is_empty, &positions)?);
                copied = end;
            }
            "definedName" => {
                let Some(old) = position("localSheetId")? else {
                    buf.clear();
                    continue;
                };
                xml.push_str(&workbook[copied..start]);
                if let Some(new) = moved.get(&old) {
                    xml.push_str(&with_positions(
                        element,
                        is_empty,
                        &[("localSheetId", *new)],
                    )?);
                    copied = end;
                } else {
                    if !is_empty {
                        let name = element.to_end().into_owned();
                        reader.read_to_end_into(name.name(), &mut Vec::new())?;
                    }
                    copied = reader.buffer_position() as usize;
                }
            }
            _ => {}
        }
        buf.clear();
    }
    xml.push_str(&workbook[copied..]);
    Ok(xml)
}

/// Writes the start tag of `element` again with other values for `positions`.
fn with_positions(
    element: &BytesStart<'_>,
    is_empty: bool,
    positions: &[(&str, usize)],
) -> Result<String> {
    let mut tag = format!("<{}", element.name().as_ref());
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| OfficeError::XmlParsing(error.into()))?;
        let key = attribute.key.as_ref();
        if !positions.iter().any(|(name, _)| *name == key) {
            let value = attribute.value.replace('"', "&quot;");
            tag.push_str(&format!(" {key}=\"{value}\""));
        }
    }
    for (name, position) in positions {
        tag.push_str(&format!(" {name}=\"{position}\""));
    }
    tag.push_str(if is_empty { "/>" } else { ">" });
    Ok(tag)
}

fn xml_attribute(
    attribute: std::result::Result<Attribute<'_>, AttrError>,
) -> Result<(String, String)> {
    let attribute = attribute.map_err(|error| OfficeError::XmlParsing(error.into()))?;
    let value = quick_xml::escape::unescape(attribute.value.as_ref())
        .map_err(|error| OfficeError::XmlParsing(error.into()))?;
    Ok((attribute.key.as_ref().to_string(), value.into_owned()))
}

/// The name of a worksheet part without its folder and extension, which can have
/// any case.
fn worksheet_stem(path: &str) -> Option<&str> {
    const FOLDER: &str = "xl/worksheets/";
    const EXTENSION: &str = ".xml";
    let (folder, name) = path.split_at_checked(FOLDER.len())?;
    let (stem, extension) = name.split_at_checked(name.len().checked_sub(EXTENSION.len())?)?;
    (folder.eq_ignore_ascii_case(FOLDER) && extension.eq_ignore_ascii_case(EXTENSION))
        .then_some(stem)
}

/// Resolves the target of a workbook relationship to a path in the package.
fn resolve_target(target: &str) -> String {
    let (mut folders, target) = match target.strip_prefix('/') {
        Some(target) => (Vec::new(), target),
        None => (vec!["xl"], target),
    };
    for segment in target.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                folders.pop();
            }
            _ => folders.push(segment),
        }
    }
    folders.join("/")
}

/// Part names that differ only by case or by percent-encoding are the same name.
fn same_part_form(path: &str) -> String {
    decode_part_name(path).to_lowercase()
}

/// Finds the key of a worksheet part. Different parts can have names that decode
/// alike, so the name as written goes first: exactly, then in any case.
fn find_key<'a>(path: &str, keys: &'a HashMap<String, String>) -> Option<&'a String> {
    let find = |form: fn(&str) -> String| {
        let wanted = form(path);
        keys.iter()
            .filter(|(part, _)| form(part) == wanted)
            .min()
            .map(|(_, key)| key)
    };
    keys.get(path)
        .or_else(|| find(str::to_lowercase))
        .or_else(|| find(decode_part_name))
        .or_else(|| find(same_part_form))
}

/// A part of the package that the workbook refers to.
struct Target {
    path: String,
    is_worksheet: bool,
}

/// Reads the relationships of a workbook by their IDs.
fn parse_targets(relationships: &str) -> Result<HashMap<String, Target>> {
    let mut targets = HashMap::new();
    let mut reader = Reader::from_str(relationships);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(element) | Event::Empty(element) => {
                let attributes = element
                    .attributes()
                    .map(xml_attribute)
                    .collect::<Result<HashMap<_, _>>>()?;
                let attribute = |name: &str| attributes.get(name).map(String::as_str);
                if attribute("TargetMode") != Some("External")
                    && let (Some(id), Some(target)) = (attribute("Id"), attribute("Target"))
                {
                    let kind = attribute("Type").unwrap_or_default();
                    targets.insert(
                        id.to_string(),
                        Target {
                            path: resolve_target(target),
                            is_worksheet: kind.ends_with("/worksheet"),
                        },
                    );
                }
            }
            Event::Eof => return Ok(targets),
            _ => {}
        }
        buf.clear();
    }
}

/// Replaces the relationship IDs of a loaded workbook with worksheet keys.
/// `keys` maps the path of each loaded worksheet part to its key.
fn link_sheets_to_keys(
    workbook: &str,
    targets: &HashMap<String, Target>,
    keys: &HashMap<String, String>,
) -> Result<String> {
    let mut sheets = SheetList::parse(workbook)?;
    for sheet in &mut sheets.entries {
        let key = targets
            .get(&sheet.relationship_id)
            .and_then(|target| find_key(&target.path, keys));
        // Sheets that are not worksheets, such as chart sheets, are not kept. Their
        // empty key matches no stored worksheet.
        sheet.set_key(key.map_or("", String::as_str));
    }
    Ok(sheets.write(|_, sheet| sheet.relationship_id.clone()))
}

fn validate_sheet_name(name: &str) -> Result<()> {
    let valid = !name.is_empty()
        && name.encode_utf16().count() <= 31
        && !name.starts_with('\'')
        && !name.ends_with('\'')
        && !name.contains(|c: char| {
            // XML allows neither control characters nor the last two.
            "[]:*?/\\".contains(c) || c.is_control() || matches!(c, '\u{FFFE}' | '\u{FFFF}')
        });
    if valid {
        return Ok(());
    }
    Err(OfficeError::InvalidFormat(format!(
        "{name:?} is not a valid sheet name: use 1 to 31 characters without [ ] : * ? / \\ \
         and without an apostrophe at either end"
    )))
}

/// Package part names are ASCII, so everything else is percent-encoded.
fn encode_part_name(key: &str) -> String {
    key.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Reverses [`encode_part_name`]; a name that is not percent-encoded stays as it is.
fn decode_part_name(name: &str) -> String {
    let mut bytes = Vec::with_capacity(name.len());
    let mut rest = name.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let decoded = (first == b'%')
            .then(|| tail.get(..2))
            .flatten()
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        bytes.push(decoded.unwrap_or(first));
        rest = if decoded.is_some() { &tail[2..] } else { tail };
    }
    String::from_utf8(bytes).unwrap_or_else(|_| name.to_string())
}

impl OfficeDocument for XlsxDocument {
    fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let data = fs::read(path)?;
        Self::from_bytes(&data)
    }

    fn from_bytes(data: &[u8]) -> Result<Self> {
        let cursor = Cursor::new(data);
        let mut archive = ZipArchive::new(cursor)?;

        validate_office_format(&mut archive, &["xl/workbook.xml", "[Content_Types].xml"])?;

        let mut workbook = read_zip_entry(&mut archive, "xl/workbook.xml")?;
        let shared_strings = read_zip_entry(&mut archive, "xl/sharedStrings.xml").ok();
        let styles = read_zip_entry(&mut archive, "xl/styles.xml").ok();
        let relationships = read_zip_entry(&mut archive, "_rels/.rels").ok();
        let app_properties = read_zip_entry(&mut archive, "docProps/app.xml").ok();
        let core_properties = read_zip_entry(&mut archive, "docProps/core.xml").ok();
        let vba_project = match read_zip_entry_bytes(&mut archive, "xl/vbaProject.bin") {
            Ok(bytes) => Some(bytes),
            Err(OfficeError::MissingFile(_)) => None,
            Err(error) => return Err(error),
        };

        let targets = match read_zip_entry(&mut archive, "xl/_rels/workbook.xml.rels") {
            Ok(relationships) => Some(parse_targets(&relationships)?),
            Err(_) => None,
        };
        // Worksheets are usually in `xl/worksheets`, but can be anywhere.
        let elsewhere: HashSet<String> = targets
            .iter()
            .flat_map(HashMap::values)
            .filter(|target| target.is_worksheet)
            .map(|target| same_part_form(&target.path))
            .collect();

        let mut worksheets = HashMap::new();
        let mut keys = HashMap::new();

        for i in 0..archive.len() {
            let file = archive.by_index(i)?;
            let name = file.name()?.into_owned();
            drop(file);

            let stem = worksheet_stem(&name).or_else(|| {
                let file_name = name.rsplit('/').next()?;
                let stem = file_name
                    .rsplit_once('.')
                    .map_or(file_name, |(stem, _)| stem);
                elsewhere.contains(&same_part_form(&name)).then_some(stem)
            });
            if let Some(stem) = stem {
                let content = read_zip_entry(&mut archive, &name)?;
                let key = unused_key(&decode_part_name(stem), &worksheets);
                worksheets.insert(key.clone(), content);
                keys.insert(name, key);
            }
        }
        if let Some(targets) = &targets {
            workbook = link_sheets_to_keys(&workbook, targets, &keys)?;
            // Applications do not show a worksheet part that the workbook does not
            // list, so it must not come back as a new sheet.
            let listed: HashSet<_> = SheetList::parse(&workbook)?
                .entries
                .iter()
                .map(SheetEntry::key)
                .collect();
            worksheets.retain(|key, _| listed.contains(key));
        }

        // Parse metadata from core properties if available
        let now = Timestamp::now();
        let (
            author,
            title,
            subject,
            description,
            keywords,
            category,
            created,
            modified,
            last_modified_by,
            revision,
        ) = if let Some(ref core_xml) = core_properties {
            Self::parse_core_properties(core_xml)?
        } else {
            (
                "Office SDK".to_string(),
                "New Spreadsheet".to_string(),
                "".to_string(),
                "".to_string(),
                "".to_string(),
                "".to_string(),
                now,
                now,
                "Office SDK".to_string(),
                1,
            )
        };

        Ok(XlsxDocument {
            workbook,
            worksheets,
            shared_strings,
            styles,
            relationships,
            app_properties,
            core_properties,
            author,
            title,
            subject,
            keywords,
            description,
            category,
            created,
            modified,
            last_modified_by,
            revision,
            page_setup: PageSetup::default(),
            images: HashMap::new(),
            charts: HashMap::new(),
            vba_project,
            tables: HashMap::new(),
        })
    }

    fn to_bytes(&self) -> Result<Vec<u8>> {
        let sheets = self.sheets_to_save()?;
        let mut used_parts = HashSet::new();
        let parts: Vec<String> = sheets
            .entries
            .iter()
            .map(|sheet| {
                // Part names must differ by more than case.
                let name = encode_part_name(&sheet.key());
                let mut part = name.clone();
                let mut number = 2;
                while !used_parts.insert(part.to_lowercase()) {
                    part = format!("{name}-{number}");
                    number += 1;
                }
                part
            })
            .collect();

        let mut buf = Vec::new();
        {
            let cursor = Cursor::new(&mut buf);
            let mut zip = ZipWriter::new(cursor);

            zip.start_file("[Content_Types].xml", SimpleFileOptions::default())?;
            let mut overrides: String = parts
                .iter()
                .map(|part| {
                    content_type_override(
                        &format!("/xl/worksheets/{part}.xml"),
                        "spreadsheetml.worksheet",
                    )
                })
                .collect();
            for (part, name, kind) in [
                (&self.styles, "/xl/styles.xml", "spreadsheetml.styles"),
                (
                    &self.shared_strings,
                    "/xl/sharedStrings.xml",
                    "spreadsheetml.sharedStrings",
                ),
                (
                    &self.app_properties,
                    "/docProps/app.xml",
                    "extended-properties",
                ),
            ] {
                if part.is_some() {
                    overrides.push_str(&content_type_override(name, kind));
                }
            }
            let mut content_types = Self::default_content_types_xml()
                .replace("</Types>", &format!("{overrides}</Types>"));
            if self.has_vba_macros() {
                content_types = content_types.replace(
                    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml",
                    "application/vnd.ms-excel.sheet.macroEnabled.main+xml",
                ).replace("</Types>", "<Override PartName=\"/xl/vbaProject.bin\" ContentType=\"application/vnd.ms-office.vbaProject\"/></Types>");
            }
            zip.write_all(content_types.as_bytes())?;

            zip.start_file("_rels/.rels", SimpleFileOptions::default())?;
            zip.write_all(
                self.relationships
                    .as_ref()
                    .unwrap_or(&Self::default_relationships_xml())
                    .as_bytes(),
            )?;

            zip.start_file("xl/workbook.xml", SimpleFileOptions::default())?;
            let workbook = sheets.write(|index, _| saved_sheet_id(index));
            let workbook = renumber_sheet_references(workbook, &sheets)?;
            zip.write_all(workbook.as_bytes())?;

            zip.start_file("xl/_rels/workbook.xml.rels", SimpleFileOptions::default())?;
            let mut workbook_relationships = self.workbook_relationships_xml(&parts);
            if let Some(vba) = &self.vba_project {
                workbook_relationships = workbook_relationships.replace("</Relationships>", "<Relationship Id=\"rIdVba\" Type=\"http://schemas.microsoft.com/office/2006/relationships/vbaProject\" Target=\"vbaProject.bin\"/></Relationships>");
                zip.write_all(workbook_relationships.as_bytes())?;
                zip.start_file("xl/vbaProject.bin", SimpleFileOptions::default())?;
                zip.write_all(vba)?;
            } else {
                zip.write_all(workbook_relationships.as_bytes())?;
            }

            for (sheet, part) in sheets.entries.iter().zip(&parts) {
                zip.start_file(
                    format!("xl/worksheets/{part}.xml"),
                    SimpleFileOptions::default(),
                )?;
                zip.write_all(self.worksheets[&sheet.key()].as_bytes())?;
            }

            if let Some(shared_strings) = &self.shared_strings {
                zip.start_file("xl/sharedStrings.xml", SimpleFileOptions::default())?;
                zip.write_all(shared_strings.as_bytes())?;
            }

            if let Some(styles) = &self.styles {
                zip.start_file("xl/styles.xml", SimpleFileOptions::default())?;
                zip.write_all(styles.as_bytes())?;
            }

            if let Some(app) = &self.app_properties {
                zip.start_file("docProps/app.xml", SimpleFileOptions::default())?;
                zip.write_all(app.as_bytes())?;
            }

            zip.start_file("docProps/core.xml", SimpleFileOptions::default())?;
            zip.write_all(self.create_core_properties().as_bytes())?;

            zip.finish()?;
        }
        Ok(buf)
    }

    fn save<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let data = self.to_bytes()?;
        fs::write(path, data)?;
        Ok(())
    }
}

impl XlsxDocument {
    fn parse_core_properties(
        xml: &str,
    ) -> Result<(
        String,
        String,
        String,
        String,
        String,
        String,
        Timestamp,
        Timestamp,
        String,
        u32,
    )> {
        let mut reader = Reader::from_str(xml);
        reader.config_mut().trim_text(false);

        let mut buf = Vec::new();
        let mut current_element = String::new();
        let mut current_text = String::new();
        let mut author = "Office SDK".to_string();
        let mut title = "New Spreadsheet".to_string();
        let mut subject = "".to_string();
        let mut description = "".to_string();
        let mut keywords = "".to_string();
        let mut category = "".to_string();
        let mut created = Timestamp::now();
        let mut modified = Timestamp::now();
        let mut last_modified_by = "Office SDK".to_string();
        let mut revision = 1;

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    current_element = e.local_name().as_ref().to_string();
                    current_text.clear();
                }
                Ok(Event::Text(e)) => {
                    current_text.push_str(&decode_xml_text(&e)?);
                }
                Ok(Event::GeneralRef(reference)) => {
                    current_text.push_str(&decode_xml_reference(&reference)?);
                }
                Ok(Event::End(_)) => {
                    let text = current_text.trim().to_string();
                    match current_element.as_str() {
                        "creator" => author = text,
                        "title" => title = text,
                        "subject" => subject = text,
                        "description" => description = text,
                        "keywords" => keywords = text,
                        "category" => category = text,
                        "lastModifiedBy" => last_modified_by = text,
                        "created" => {
                            created = text.parse::<Timestamp>().map_err(|_| {
                                OfficeError::InvalidFormat(
                                    "Unsupported spreadsheet creation timestamp".to_owned(),
                                )
                            })?;
                        }
                        "modified" => {
                            modified = text.parse::<Timestamp>().map_err(|_| {
                                OfficeError::InvalidFormat(
                                    "Unsupported spreadsheet modification timestamp".to_owned(),
                                )
                            })?;
                        }
                        "revision" => {
                            if let Ok(rev) = text.parse::<u32>() {
                                revision = rev;
                            }
                        }
                        _ => {}
                    }
                    current_element.clear();
                    current_text.clear();
                }
                Ok(Event::Eof) => break,
                Err(e) => return Err(OfficeError::XmlParsing(e)),
                _ => {}
            }
            buf.clear();
        }

        Ok((
            author,
            title,
            subject,
            description,
            keywords,
            category,
            created,
            modified,
            last_modified_by,
            revision,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worksheet_cells_preserve_xml_references() {
        let mut document = XlsxDocument::new();
        document.worksheets.insert(
            "entities".to_string(),
            "<worksheet><sheetData><row r=\"1\"><c><v>Fish &amp; Chips &#33;</v></c></row></sheetData></worksheet>"
                .to_string(),
        );

        assert_eq!(
            document.get_worksheet_data("entities").unwrap(),
            vec![vec!["Fish & Chips !".to_string()]]
        );
    }

    #[test]
    fn core_properties_use_local_names_and_preserve_references() {
        let properties = XlsxDocument::parse_core_properties(
            "<cp:coreProperties><dc:creator>A &amp; B</dc:creator><dc:title>Title &#38; More</dc:title></cp:coreProperties>",
        )
        .unwrap();

        assert_eq!(properties.0, "A & B");
        assert_eq!(properties.1, "Title & More");
    }
}

#[derive(Debug, Clone)]
pub struct DocumentStats {
    pub worksheet_count: usize,
    pub image_count: usize,
    pub chart_count: usize,
    pub table_count: usize,
    pub total_cells: usize,
    pub has_vba: bool,
    pub author: String,
    pub created: Timestamp,
    pub modified: Timestamp,
}
