use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NativeSheetModel {
    pub title: String,
    pub sheet_name: String,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SheetStats {
    pub row_count: usize,
    pub col_count: usize,
    pub non_empty_cells: usize,
}

pub fn compute_sheet_stats(sheet: &NativeSheetModel) -> SheetStats {
    let row_count = sheet.rows.len();
    let col_count = sheet.rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut non_empty = 0usize;
    for r in &sheet.rows {
        for c in r {
            if !c.trim().is_empty() {
                non_empty += 1;
            }
        }
    }
    SheetStats {
        row_count,
        col_count,
        non_empty_cells: non_empty,
    }
}

fn default_empty_sheet() -> NativeSheetModel {
    let rows = vec![vec![String::new(); 8]; 16];
    NativeSheetModel {
        title: "Spreadsheet.xlsx".to_string(),
        sheet_name: "Sheet1".to_string(),
        rows,
    }
}

fn normalize_zip_path(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches('/').to_string()
}

fn col_letters_to_index(letters: &str) -> usize {
    let mut idx = 0usize;
    for b in letters.bytes() {
        if b.is_ascii_alphabetic() {
            idx = idx * 26 + ((b.to_ascii_uppercase() - b'A') as usize + 1);
        }
    }
    idx.saturating_sub(1)
}

pub fn index_to_col_letters(mut idx: usize) -> String {
    let mut out = Vec::new();
    loop {
        let rem = idx % 26;
        out.push((b'A' + rem as u8) as char);
        if idx < 26 {
            break;
        }
        idx = idx / 26 - 1;
    }
    out.into_iter().rev().collect()
}

fn parse_cell_ref(cell_ref: &str) -> Option<(usize, usize)> {
    let split = cell_ref.find(|c: char| c.is_ascii_digit())?;
    let col_part = &cell_ref[..split];
    let row_part = &cell_ref[split..];
    let row_num: usize = row_part.parse().ok()?;
    if row_num == 0 || col_part.is_empty() {
        return None;
    }
    Some((row_num - 1, col_letters_to_index(col_part)))
}

fn resolve_first_worksheet_path<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    entry_lookup: &HashMap<String, String>,
    first_rid: Option<&str>,
) -> Option<String> {
    if let Some(rels_actual) = entry_lookup.get("xl/_rels/workbook.xml.rels") {
        if let Ok(mut f) = archive.by_name(rels_actual) {
            let mut xml = String::new();
            if f.read_to_string(&mut xml).is_ok() {
                let mut reader = Reader::from_str(&xml);
                let mut buf = Vec::new();
                let mut first_ws_target: Option<String> = None;
                loop {
                    match reader.read_event_into(&mut buf) {
                        Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                            if e.local_name().as_ref() == b"Relationship" {
                                let mut id = String::new();
                                let mut target = String::new();
                                let mut rel_type = String::new();
                                for attr in e.attributes().flatten() {
                                    match attr.key.local_name().as_ref() {
                                        b"Id" => {
                                            if let Ok(v) = attr.unescape_value() {
                                                id = v.into_owned();
                                            }
                                        }
                                        b"Target" => {
                                            if let Ok(v) = attr.unescape_value() {
                                                target = v.into_owned();
                                            }
                                        }
                                        b"Type" => {
                                            if let Ok(v) = attr.unescape_value() {
                                                rel_type = v.into_owned();
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                if !target.is_empty()
                                    && rel_type.to_ascii_lowercase().ends_with("/worksheet")
                                {
                                    let norm = normalize_zip_path(&target);
                                    let full = if norm.starts_with("xl/") {
                                        norm
                                    } else if let Some(rest) = norm.strip_prefix("../") {
                                        rest.to_string()
                                    } else {
                                        format!("xl/{}", norm)
                                    };
                                    if first_rid.map(|r| r == id).unwrap_or(false) {
                                        if let Some(actual) =
                                            entry_lookup.get(&full.to_ascii_lowercase())
                                        {
                                            return Some(actual.clone());
                                        }
                                    }
                                    if first_ws_target.is_none() {
                                        first_ws_target =
                                            entry_lookup.get(&full.to_ascii_lowercase()).cloned();
                                    }
                                }
                            }
                        }
                        Ok(Event::Eof) | Err(_) => break,
                        _ => {}
                    }
                    buf.clear();
                }
                if first_ws_target.is_some() {
                    return first_ws_target;
                }
            }
        }
    }

    // Fallback: look for sheet1.xml, sheet.xml, or any xl/worksheets/*.xml entry
    for candidate in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet.xml"] {
        if let Some(actual) = entry_lookup.get(candidate) {
            return Some(actual.clone());
        }
    }

    let mut ws_entries: Vec<String> = entry_lookup
        .iter()
        .filter(|(k, _)| k.starts_with("xl/worksheets/") && k.ends_with(".xml"))
        .map(|(_, v)| v.clone())
        .collect();
    ws_entries.sort();
    ws_entries.into_iter().next()
}

pub fn parse_xlsx_bytes(bytes: &[u8]) -> Result<NativeSheetModel, String> {
    if bytes.is_empty() {
        return Ok(default_empty_sheet());
    }

    // Fallback for CSV/TSV plain text files
    if bytes.len() < 2 || bytes[0] != b'P' || bytes[1] != b'K' {
        let raw = String::from_utf8_lossy(bytes);
        let delim = if raw.contains('\t') { '\t' } else { ',' };
        let mut rows: Vec<Vec<String>> = raw
            .lines()
            .map(|line| line.split(delim).map(|s| s.trim().to_string()).collect())
            .collect();
        normalize_grid(&mut rows, 16, 8);
        return Ok(NativeSheetModel {
            title: "Spreadsheet.xlsx".to_string(),
            sheet_name: "Sheet1".to_string(),
            rows,
        });
    }

    let mut archive =
        ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Invalid XLSX zip: {}", e))?;

    let mut entry_lookup: HashMap<String, String> = HashMap::new();
    for i in 0..archive.len() {
        if let Ok(file) = archive.by_index(i) {
            let raw = file.name().to_string();
            let norm = normalize_zip_path(&raw).to_ascii_lowercase();
            entry_lookup.insert(norm, raw);
        }
    }

    // 1. Parse shared strings if present (case-insensitive ZIP path lookup)
    let mut shared_strings: Vec<String> = Vec::new();
    if let Some(ss_actual) = entry_lookup.get("xl/sharedstrings.xml") {
        if let Ok(mut ss_file) = archive.by_name(ss_actual) {
            let mut ss_xml = String::new();
            if ss_file.read_to_string(&mut ss_xml).is_ok() {
                shared_strings = parse_shared_strings(&ss_xml);
            }
        }
    }

    // 2. Parse first sheet name + relationship ID from workbook.xml
    let mut sheet_name = String::from("Sheet1");
    let mut first_rid: Option<String> = None;
    if let Some(wb_actual) = entry_lookup.get("xl/workbook.xml") {
        if let Ok(mut wb_file) = archive.by_name(wb_actual) {
            let mut wb_xml = String::new();
            if wb_file.read_to_string(&mut wb_xml).is_ok() {
                if let Some((name, rid)) = parse_first_sheet_info(&wb_xml) {
                    sheet_name = name;
                    first_rid = rid;
                }
            }
        }
    }

    let ws_path = resolve_first_worksheet_path(&mut archive, &entry_lookup, first_rid.as_deref())
        .ok_or_else(|| "Missing worksheet XML inside XLSX archive".to_string())?;

    let mut sheet_xml = String::new();
    {
        let mut ws = archive
            .by_name(&ws_path)
            .map_err(|e| format!("Missing {}: {}", ws_path, e))?;
        ws.read_to_string(&mut sheet_xml)
            .map_err(|e| format!("Failed reading {}: {}", ws_path, e))?;
    }

    let mut rows = parse_worksheet_xml(&sheet_xml, &shared_strings)?;
    normalize_grid(&mut rows, 16, 8);

    Ok(NativeSheetModel {
        title: "Spreadsheet.xlsx".to_string(),
        sheet_name,
        rows,
    })
}

fn normalize_grid(rows: &mut Vec<Vec<String>>, min_rows: usize, min_cols: usize) {
    let target_rows = rows.len().max(min_rows);
    let target_cols = rows.iter().map(|r| r.len()).max().unwrap_or(0).max(min_cols);
    while rows.len() < target_rows {
        rows.push(vec![String::new(); target_cols]);
    }
    for r in rows.iter_mut() {
        while r.len() < target_cols {
            r.push(String::new());
        }
    }
}

fn parse_shared_strings(xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut out = Vec::new();
    let mut in_si = false;
    let mut in_t = false;
    let mut in_rph = false;
    let mut cur = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                b"si" => {
                    in_si = true;
                    in_rph = false;
                    cur.clear();
                }
                b"rPh" if in_si => in_rph = true,
                b"t" if in_si && !in_rph => in_t = true,
                _ => {}
            },
            Ok(Event::Text(e)) if in_si && in_t && !in_rph => {
                if let Ok(txt) = e.unescape() {
                    cur.push_str(&txt);
                }
            }
            Ok(Event::CData(e)) if in_si && in_t && !in_rph => {
                if let Ok(txt) = std::str::from_utf8(e.as_ref()) {
                    cur.push_str(txt);
                }
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                b"t" => in_t = false,
                b"rPh" => in_rph = false,
                b"si" if in_si => {
                    in_si = false;
                    out.push(cur.clone());
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

fn parse_first_sheet_info(xml: &str) -> Option<(String, Option<String>)> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                if e.local_name().as_ref() == b"sheet" {
                    let mut name: Option<String> = None;
                    let mut rid: Option<String> = None;
                    for attr in e.attributes().flatten() {
                        match attr.key.local_name().as_ref() {
                            b"name" => {
                                if let Ok(v) = attr.unescape_value() {
                                    name = Some(v.into_owned());
                                }
                            }
                            b"id" if attr.key.as_ref() != b"id" => {
                                if let Ok(v) = attr.unescape_value() {
                                    rid = Some(v.into_owned());
                                }
                            }
                            _ => {}
                        }
                    }
                    if let Some(n) = name {
                        return Some((n, rid));
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    None
}

fn parse_worksheet_xml(xml: &str, shared_strings: &[String]) -> Result<Vec<Vec<String>>, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();

    let mut cells: HashMap<(usize, usize), String> = HashMap::new();
    let mut max_row = 0usize;
    let mut max_col = 0usize;

    let mut cur_coord: Option<(usize, usize)> = None;
    let mut cur_type = String::new();
    let mut in_v = false;
    let mut in_t = false;
    let mut in_f = false;
    let mut cur_val = String::new();
    let mut cur_formula = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                b"c" => {
                    cur_coord = None;
                    cur_type.clear();
                    cur_val.clear();
                    cur_formula.clear();
                    for attr in e.attributes().flatten() {
                        match attr.key.local_name().as_ref() {
                            b"r" => {
                                if let Ok(v) = attr.unescape_value() {
                                    cur_coord = parse_cell_ref(&v);
                                }
                            }
                            b"t" => {
                                if let Ok(v) = attr.unescape_value() {
                                    cur_type = v.into_owned();
                                }
                            }
                            _ => {}
                        }
                    }
                }
                b"v" if cur_coord.is_some() => in_v = true,
                b"t" if cur_coord.is_some() => in_t = true,
                b"f" if cur_coord.is_some() => in_f = true,
                _ => {}
            },
            Ok(Event::Text(e)) => {
                if in_f {
                    if let Ok(txt) = e.unescape() {
                        cur_formula.push_str(&txt);
                    }
                } else if in_v || in_t {
                    if let Ok(txt) = e.unescape() {
                        cur_val.push_str(&txt);
                    }
                }
            }
            Ok(Event::CData(e)) => {
                if let Ok(txt) = std::str::from_utf8(e.as_ref()) {
                    if in_f {
                        cur_formula.push_str(txt);
                    } else if in_v || in_t {
                        cur_val.push_str(txt);
                    }
                }
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                b"v" => in_v = false,
                b"t" => in_t = false,
                b"f" => in_f = false,
                b"c" => {
                    if let Some((r, c)) = cur_coord.take() {
                        let resolved = if !cur_formula.is_empty() {
                            format!("={}", cur_formula)
                        } else if cur_type == "s" {
                            cur_val
                                .trim()
                                .parse::<usize>()
                                .ok()
                                .and_then(|idx| shared_strings.get(idx))
                                .cloned()
                                .unwrap_or_default()
                        } else if cur_type == "b" {
                            match cur_val.trim() {
                                "1" => "TRUE".to_string(),
                                "0" => "FALSE".to_string(),
                                _ => cur_val.clone(),
                            }
                        } else {
                            cur_val.clone()
                        };
                        if !resolved.is_empty() {
                            max_row = max_row.max(r + 1);
                            max_col = max_col.max(c + 1);
                            cells.insert((r, c), resolved);
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XLSX XML parse error: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    let r_len = max_row.max(16);
    let c_len = max_col.max(8);
    let mut rows = vec![vec![String::new(); c_len]; r_len];
    for ((r, c), val) in cells {
        if r < rows.len() && c < rows[r].len() {
            rows[r][c] = val;
        }
    }
    Ok(rows)
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn write_xlsx_bytes(sheet: &NativeSheetModel) -> Result<Vec<u8>, String> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

    let wb_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
</Relationships>"#;

    let safe_sheet_name = if sheet.sheet_name.trim().is_empty() {
        "Sheet1".to_string()
    } else {
        xml_escape(sheet.sheet_name.trim())
    };
    let workbook_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="{}" sheetId="1" r:id="rId1"/>
  </sheets>
</workbook>"#,
        safe_sheet_name
    );

    let mut sheet_xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
"#,
    );

    for (r_idx, row) in sheet.rows.iter().enumerate() {
        let has_any = row.iter().any(|c| !c.is_empty());
        if !has_any {
            continue;
        }
        let r_num = r_idx + 1;
        sheet_xml.push_str(&format!("    <row r=\"{}\">", r_num));
        for (c_idx, val) in row.iter().enumerate() {
            if val.is_empty() {
                continue;
            }
            let coord = format!("{}{}", index_to_col_letters(c_idx), r_num);
            if let Some(formula) = val.strip_prefix('=') {
                sheet_xml.push_str(&format!(
                    "<c r=\"{}\"><f>{}</f></c>",
                    coord,
                    xml_escape(formula)
                ));
            } else if val.trim().parse::<f64>().is_ok() {
                sheet_xml.push_str(&format!("<c r=\"{}\"><v>{}</v></c>", coord, val.trim()));
            } else {
                sheet_xml.push_str(&format!(
                    "<c r=\"{}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
                    coord,
                    xml_escape(val)
                ));
            }
        }
        sheet_xml.push_str("</row>\n");
    }
    sheet_xml.push_str("  </sheetData>\n</worksheet>");

    writer
        .start_file("[Content_Types].xml", opts)
        .map_err(|e| e.to_string())?;
    writer
        .write_all(content_types.as_bytes())
        .map_err(|e| e.to_string())?;

    writer
        .start_file("_rels/.rels", opts)
        .map_err(|e| e.to_string())?;
    writer
        .write_all(root_rels.as_bytes())
        .map_err(|e| e.to_string())?;

    writer
        .start_file("xl/_rels/workbook.xml.rels", opts)
        .map_err(|e| e.to_string())?;
    writer
        .write_all(wb_rels.as_bytes())
        .map_err(|e| e.to_string())?;

    writer
        .start_file("xl/workbook.xml", opts)
        .map_err(|e| e.to_string())?;
    writer
        .write_all(workbook_xml.as_bytes())
        .map_err(|e| e.to_string())?;

    writer
        .start_file("xl/worksheets/sheet1.xml", opts)
        .map_err(|e| e.to_string())?;
    writer
        .write_all(sheet_xml.as_bytes())
        .map_err(|e| e.to_string())?;

    let cursor = writer.finish().map_err(|e| e.to_string())?;
    Ok(cursor.into_inner())
}
