use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::model::{Document, Sex, Status};

const HEADS: [&str; 10] = ["家系", "编号", "名称", "父亲", "母亲", "性别", "病例", "已故", "符号", "双胞胎"];

pub fn document_to_table(doc: &Document) -> String {
    let mut out = String::new();
    out.push_str(&HEADS.join("\t"));
    out.push('\n');
    for fam in &doc.families {
        let mut twin_of: Vec<(String, String)> = Vec::new();
        for (i, group) in fam.twins.iter().enumerate() {
            for id in group {
                twin_of.push((id.clone(), format!("t{}", i + 1)));
            }
        }
        for p in &fam.people {
            let twin = twin_of.iter().find(|(id, _)| id == &p.id).map(|(_, k)| k.as_str()).unwrap_or("");
            let cells = [
                fam.id.as_str(),
                p.id.as_str(),
                p.name.as_str(),
                p.father.as_deref().unwrap_or("0"),
                p.mother.as_deref().unwrap_or("0"),
                sex_text(p.sex),
                status_text(p.status),
                if p.deceased { "1" } else { "0" },
                p.icon.as_str(),
                twin,
            ];
            out.push_str(&cells.join("\t"));
            out.push('\n');
        }
    }
    out
}

pub fn table_to_csv(table: &str) -> String {
    let mut out = String::new();
    for line in table.lines() {
        let cells: Vec<String> = line.split('\t').map(csv_cell).collect();
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    out
}

pub fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..].chunks(2).filter_map(|c| c.try_into().ok().map(u16::from_le_bytes)).collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = bytes[2..].chunks(2).filter_map(|c| c.try_into().ok().map(u16::from_be_bytes)).collect();
        return String::from_utf16_lossy(&units);
    }
    let text = String::from_utf8_lossy(bytes).into_owned();
    text.trim_start_matches('\u{feff}').to_string()
}

pub fn table_to_xlsx(table: &str) -> Result<Vec<u8>, String> {
    let mut strings: Vec<String> = Vec::new();
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for line in table.lines() {
        let mut row = Vec::new();
        for cell in line.split('\t') {
            let idx = strings.iter().position(|s| s == cell).unwrap_or_else(|| {
                strings.push(cell.to_string());
                strings.len() - 1
            });
            row.push(idx);
        }
        rows.push(row);
    }
    let mut sst = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#);
    for s in &strings {
        sst.push_str("<si><t xml:space=\"preserve\">");
        sst.push_str(&xml_escape(s));
        sst.push_str("</t></si>");
    }
    sst.push_str("</sst>");
    let mut sheet = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#);
    for (r, row) in rows.iter().enumerate() {
        sheet.push_str(&format!(r#"<row r="{}">"#, r + 1));
        for (c, idx) in row.iter().enumerate() {
            sheet.push_str(&format!(r#"<c r="{}{}" t="s"><v>{}</v></c>"#, col_name(c), r + 1, idx));
        }
        sheet.push_str("</row>");
    }
    sheet.push_str("</sheetData></worksheet>");
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        write_zip(&mut zip, opts, "[Content_Types].xml", CONTENT_TYPES)?;
        write_zip(&mut zip, opts, "_rels/.rels", RELS)?;
        write_zip(&mut zip, opts, "xl/workbook.xml", WORKBOOK)?;
        write_zip(&mut zip, opts, "xl/_rels/workbook.xml.rels", WORKBOOK_RELS)?;
        write_zip(&mut zip, opts, "xl/sharedStrings.xml", &sst)?;
        write_zip(&mut zip, opts, "xl/worksheets/sheet1.xml", &sheet)?;
        zip.finish().map_err(|e| e.to_string())?;
    }
    Ok(cursor.into_inner())
}

pub fn xlsx_to_table(bytes: &[u8]) -> Result<String, String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let shared = read_entry(&mut zip, "xl/sharedStrings.xml").unwrap_or_default();
    let strings = shared_strings(&shared);
    let sheet = read_entry(&mut zip, "xl/worksheets/sheet1.xml")?;
    let mut out = String::new();
    for row in sheet.split("<row").skip(1) {
        let mut cells: Vec<(u32, String)> = Vec::new();
        for cell in row.split("<c ").skip(1) {
            let head = cell.split('>').next().unwrap_or("");
            let col = attr(head, "r").chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>();
            let shared_cell = head.contains("t=\"s\"");
            let value = between(cell, "<v>", "</v>").or_else(|| between(cell, "<t>", "</t>")).unwrap_or("");
            let text = if shared_cell {
                value.parse::<usize>().ok().and_then(|i| strings.get(i)).cloned().unwrap_or_default()
            } else {
                xml_unescape(value)
            };
            cells.push((col_index(&col), text));
        }
        if cells.is_empty() {
            continue;
        }
        cells.sort_by_key(|(i, _)| *i);
        let width = cells.iter().map(|(i, _)| *i).max().unwrap_or(0) as usize + 1;
        let mut line = vec![String::new(); width];
        for (i, text) in cells {
            if (i as usize) < line.len() {
                line[i as usize] = text;
            }
        }
        out.push_str(&line.join("\t"));
        out.push('\n');
    }
    if out.is_empty() {
        return Err("表格是空的".into());
    }
    Ok(out)
}

fn sex_text(sex: Sex) -> &'static str {
    match sex {
        Sex::Male => "男",
        Sex::Female => "女",
        Sex::Unknown => "未知",
    }
}

fn status_text(status: Status) -> &'static str {
    match status {
        Status::Unaffected => "未患病",
        Status::Affected => "患病",
        Status::Carrier => "携带",
        Status::Unknown => "未知",
    }
}

fn csv_cell(cell: &str) -> String {
    if cell.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_string()
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn col_name(index: usize) -> String {
    let mut n = index + 1;
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(b'A' + (n % 26) as u8);
        n /= 26;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_else(|_| "A".into())
}

fn col_index(name: &str) -> u32 {
    let mut n = 0u32;
    for c in name.chars() {
        if let Some(d) = c.to_digit(36) {
            if d >= 10 {
                n = n * 26 + (d - 9);
            }
        }
    }
    n.saturating_sub(1)
}

fn write_zip<W: Write + std::io::Seek>(zip: &mut ZipWriter<W>, opts: SimpleFileOptions, name: &str, body: &str) -> Result<(), String> {
    zip.start_file(name, opts).map_err(|e| e.to_string())?;
    zip.write_all(body.as_bytes()).map_err(|e| e.to_string())
}

fn read_entry<R: Read + std::io::Seek>(zip: &mut ZipArchive<R>, name: &str) -> Result<String, String> {
    let mut file = zip.by_name(name).map_err(|e| e.to_string())?;
    let mut text = String::new();
    file.read_to_string(&mut text).map_err(|e| e.to_string())?;
    Ok(text)
}

fn shared_strings(xml: &str) -> Vec<String> {
    xml.split("<si>").skip(1).filter_map(|part| between(part, "<t", "</t>").map(|raw| {
        let text = raw.split_once('>').map(|(_, rest)| rest).unwrap_or(raw);
        xml_unescape(text)
    })).collect()
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let i = text.find(start)? + start.len();
    let rest = &text[i..];
    let j = rest.find(end)?;
    Some(&rest[..j])
}

fn attr<'a>(head: &'a str, name: &str) -> &'a str {
    let key = format!("{name}=\"");
    head.split(&key).nth(1).and_then(|s| s.split('"').next()).unwrap_or("")
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
<Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>
</Types>"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

const WORKBOOK: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
<sheets><sheet name="家系" sheetId="1" r:id="rId1"/></sheets>
</workbook>"#;

const WORKBOOK_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/>
</Relationships>"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ChartStyle, Document, Family};
    use crate::parse::parse_pedigree;
    use crate::model::Lang;

    #[test]
    fn table_xlsx_and_text_round_trip() {
        let mut fam = Family::new("贾府");
        for (id, father, mother, sex, name) in [
            ("贾政", None, None, Sex::Male, "贾政"),
            ("王夫人", None, None, Sex::Female, "王夫人"),
            ("宝玉", Some("贾政"), Some("王夫人"), Sex::Male, "贾宝玉"),
        ] {
            fam.people.push(crate::model::Person {
                id: id.into(),
                father: father.map(str::to_string),
                mother: mother.map(str::to_string),
                sex,
                status: Status::Unaffected,
                deceased: false,
                name: name.into(),
                icon: String::new(),
            });
        }
        let doc = Document { families: vec![fam], current: "贾府".into(), style: ChartStyle::SexColored };
        let table = document_to_table(&doc);
        let (back, warnings) = parse_pedigree(&table, Lang::Zh);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(back[0].person("宝玉").unwrap().name, "贾宝玉");
        assert_eq!(back[0].person("宝玉").unwrap().father.as_deref(), Some("贾政"));
        let xlsx = table_to_xlsx(&table).unwrap();
        let again = xlsx_to_table(&xlsx).unwrap();
        let (from_xlsx, w2) = parse_pedigree(&again, Lang::Zh);
        assert!(w2.is_empty(), "{w2:?}");
        assert_eq!(from_xlsx[0].id, "贾府");
        let csv = table_to_csv(&table);
        assert!(csv.contains("贾宝玉"));
    }
}
