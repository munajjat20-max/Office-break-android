use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NativeSlide {
    pub id: String,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NativeDeckModel {
    pub title: String,
    pub slides: Vec<NativeSlide>,
}

fn default_deck() -> NativeDeckModel {
    NativeDeckModel {
        title: "Presentation.pptx".to_string(),
        slides: vec![NativeSlide {
            id: "s_1".to_string(),
            title: "Slide 1".to_string(),
            body: "• First point\n• Second point".to_string(),
        }],
    }
}

fn normalize_zip_path(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches('/').to_string()
}

fn slide_index_from_name(name: &str) -> Option<usize> {
    let norm = normalize_zip_path(name);
    let lower = norm.to_ascii_lowercase();
    let stripped = lower
        .strip_prefix("ppt/slides/slide")?
        .strip_suffix(".xml")?;
    let digits = stripped.trim_start_matches('_');
    digits.parse::<usize>().ok()
}

fn resolve_slide_paths_from_rels<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
) -> Vec<String> {
    let mut rel_targets: HashMap<String, String> = HashMap::new();
    let rels_entry_name = (0..archive.len()).find_map(|i| {
        let f = archive.by_index(i).ok()?;
        let norm = normalize_zip_path(f.name());
        if norm.eq_ignore_ascii_case("ppt/_rels/presentation.xml.rels") {
            Some(f.name().to_string())
        } else {
            None
        }
    });

    if let Some(rels_name) = rels_entry_name {
        if let Ok(mut f) = archive.by_name(&rels_name) {
            let mut xml = String::new();
            if f.read_to_string(&mut xml).is_ok() {
                let mut reader = Reader::from_str(&xml);
                let mut buf = Vec::new();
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
                                if !id.is_empty()
                                    && !target.is_empty()
                                    && rel_type.to_ascii_lowercase().ends_with("/slide")
                                {
                                    let norm_target = normalize_zip_path(&target);
                                    let full_path = if norm_target.starts_with("ppt/") {
                                        norm_target
                                    } else if let Some(rest) = norm_target.strip_prefix("../") {
                                        rest.to_string()
                                    } else {
                                        format!("ppt/{}", norm_target)
                                    };
                                    rel_targets.insert(id, full_path);
                                }
                            }
                        }
                        Ok(Event::Eof) | Err(_) => break,
                        _ => {}
                    }
                    buf.clear();
                }
            }
        }
    }

    if rel_targets.is_empty() {
        return Vec::new();
    }

    let pres_entry_name = (0..archive.len()).find_map(|i| {
        let f = archive.by_index(i).ok()?;
        let norm = normalize_zip_path(f.name());
        if norm.eq_ignore_ascii_case("ppt/presentation.xml") {
            Some(f.name().to_string())
        } else {
            None
        }
    });

    let mut ordered_paths = Vec::new();
    if let Some(pres_name) = pres_entry_name {
        if let Ok(mut f) = archive.by_name(&pres_name) {
            let mut xml = String::new();
            if f.read_to_string(&mut xml).is_ok() {
                let mut reader = Reader::from_str(&xml);
                let mut buf = Vec::new();
                loop {
                    match reader.read_event_into(&mut buf) {
                        Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                            if e.local_name().as_ref() == b"sldId" {
                                for attr in e.attributes().flatten() {
                                    if attr.key.local_name().as_ref() == b"id"
                                        && attr.key.as_ref() != b"id"
                                    {
                                        if let Ok(rid) = attr.unescape_value() {
                                            if let Some(path) = rel_targets.get(rid.as_ref()) {
                                                ordered_paths.push(path.clone());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Ok(Event::Eof) | Err(_) => break,
                        _ => {}
                    }
                    buf.clear();
                }
            }
        }
    }

    if ordered_paths.is_empty() {
        let mut fallback: Vec<(usize, String)> = rel_targets
            .into_values()
            .enumerate()
            .map(|(i, p)| (slide_index_from_name(&p).unwrap_or(i + 1), p))
            .collect();
        fallback.sort_by_key(|(idx, _)| *idx);
        ordered_paths = fallback.into_iter().map(|(_, p)| p).collect();
    }

    ordered_paths
}

pub fn parse_pptx_bytes(bytes: &[u8]) -> Result<NativeDeckModel, String> {
    if bytes.is_empty() {
        return Ok(default_deck());
    }
    if bytes.len() < 2 || bytes[0] != b'P' || bytes[1] != b'K' {
        return Ok(default_deck());
    }

    let mut archive =
        ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Invalid PPTX zip: {}", e))?;

    // Map normalized lowercase ZIP paths to actual entry names inside the archive
    let mut entry_lookup: HashMap<String, String> = HashMap::new();
    let mut numeric_entries: Vec<(usize, String)> = Vec::new();
    for i in 0..archive.len() {
        if let Ok(file) = archive.by_index(i) {
            let raw_name = file.name().to_string();
            let norm = normalize_zip_path(&raw_name);
            entry_lookup.insert(norm.to_ascii_lowercase(), raw_name.clone());
            if let Some(num) = slide_index_from_name(&norm) {
                numeric_entries.push((num, raw_name));
            }
        }
    }

    // Prefer exact slide order from presentation.xml + presentation.xml.rels; fallback to numeric scan
    let rels_paths = resolve_slide_paths_from_rels(&mut archive);
    let mut resolved_entries: Vec<(usize, String)> = Vec::new();
    for (idx, rel_path) in rels_paths.into_iter().enumerate() {
        let key = normalize_zip_path(&rel_path).to_ascii_lowercase();
        if let Some(actual_name) = entry_lookup.get(&key) {
            resolved_entries.push((idx + 1, actual_name.clone()));
        }
    }

    if resolved_entries.is_empty() {
        numeric_entries.sort_by_key(|(num, _)| *num);
        resolved_entries = numeric_entries;
    }

    let mut slides: Vec<NativeSlide> = Vec::new();
    for (num, path) in resolved_entries {
        if let Ok(mut f) = archive.by_name(&path) {
            let mut xml = String::new();
            if f.read_to_string(&mut xml).is_ok() {
                let (parsed_title, body_paras) = extract_slide_content(&xml);
                let title = parsed_title.unwrap_or_else(|| format!("Slide {}", num));
                let body = body_paras.join("\n");
                slides.push(NativeSlide {
                    id: format!("s_{}", num),
                    title,
                    body,
                });
            }
        }
    }

    if slides.is_empty() {
        return Ok(default_deck());
    }

    Ok(NativeDeckModel {
        title: "Presentation.pptx".to_string(),
        slides,
    })
}

fn extract_slide_content(xml: &str) -> (Option<String>, Vec<String>) {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();

    let mut title_paras: Vec<String> = Vec::new();
    let mut body_paras: Vec<String> = Vec::new();

    let mut in_sp = false;
    let mut is_title_shape = false;
    let mut is_non_content_ph = false;
    let mut in_p = false;
    let mut in_t = false;
    let mut cur_para = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                b"sp" => {
                    in_sp = true;
                    is_title_shape = false;
                    is_non_content_ph = false;
                }
                b"ph" if in_sp => {
                    check_placeholder_type(e, &mut is_title_shape, &mut is_non_content_ph);
                }
                b"p" => {
                    in_p = true;
                    cur_para.clear();
                }
                b"t" if in_p => in_t = true,
                _ => {}
            },
            Ok(Event::Empty(ref e)) => match e.local_name().as_ref() {
                b"ph" if in_sp => {
                    check_placeholder_type(e, &mut is_title_shape, &mut is_non_content_ph);
                }
                b"tab" if in_p => cur_para.push('\t'),
                b"br" | b"cr" if in_p => cur_para.push('\n'),
                _ => {}
            },
            Ok(Event::Text(e)) if in_p && in_t => {
                if let Ok(txt) = e.unescape() {
                    cur_para.push_str(&txt);
                }
            }
            Ok(Event::CData(e)) if in_p && in_t => {
                if let Ok(txt) = std::str::from_utf8(e.as_ref()) {
                    cur_para.push_str(txt);
                }
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                b"t" => in_t = false,
                b"p" if in_p => {
                    in_p = false;
                    let trimmed = cur_para.trim();
                    if !trimmed.is_empty() && !is_non_content_ph {
                        if is_title_shape {
                            title_paras.push(trimmed.to_string());
                        } else {
                            body_paras.push(trimmed.to_string());
                        }
                    }
                }
                b"sp" => {
                    in_sp = false;
                    is_title_shape = false;
                    is_non_content_ph = false;
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    if !title_paras.is_empty() {
        (Some(title_paras.join(" ")), body_paras)
    } else if !body_paras.is_empty() {
        let first = body_paras.remove(0);
        (Some(first), body_paras)
    } else {
        (None, Vec::new())
    }
}

fn check_placeholder_type(
    e: &quick_xml::events::BytesStart<'_>,
    is_title_shape: &mut bool,
    is_non_content_ph: &mut bool,
) {
    for attr in e.attributes().flatten() {
        if attr.key.local_name().as_ref() == b"type" {
            if let Ok(v) = attr.unescape_value() {
                match v.as_ref() {
                    "title" | "ctrTitle" => *is_title_shape = true,
                    "sldNum" | "ftr" | "dt" => *is_non_content_ph = true,
                    _ => {}
                }
            }
        }
    }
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

pub fn write_pptx_bytes(deck: &NativeDeckModel) -> Result<Vec<u8>, String> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let slide_count = deck.slides.len().max(1);
    let slides_to_write: Vec<NativeSlide> = if deck.slides.is_empty() {
        default_deck().slides
    } else {
        deck.slides.clone()
    };

    let mut content_types = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>
"#,
    );
    for i in 1..=slide_count {
        content_types.push_str(&format!(
            "  <Override PartName=\"/ppt/slides/slide{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>\n",
            i
        ));
    }
    content_types.push_str("</Types>");

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>
</Relationships>"#;

    let mut pres_rels = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
"#,
    );
    let mut sld_id_lst = String::new();
    for i in 1..=slide_count {
        pres_rels.push_str(&format!(
            "  <Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{}.xml\"/>\n",
            i, i
        ));
        sld_id_lst.push_str(&format!(
            "    <p:sldId id=\"{}\" r:id=\"rId{}\"/>\n",
            255 + i,
            i
        ));
    }
    pres_rels.push_str("</Relationships>");

    let presentation_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:sldIdLst>
{}  </p:sldIdLst>
  <p:sldSz cx="9144000" cy="5143500" type="screen16x9"/>
  <p:notesSz cx="6858000" cy="9144000"/>
</p:presentation>"#,
        sld_id_lst
    );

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
        .start_file("ppt/_rels/presentation.xml.rels", opts)
        .map_err(|e| e.to_string())?;
    writer
        .write_all(pres_rels.as_bytes())
        .map_err(|e| e.to_string())?;

    writer
        .start_file("ppt/presentation.xml", opts)
        .map_err(|e| e.to_string())?;
    writer
        .write_all(presentation_xml.as_bytes())
        .map_err(|e| e.to_string())?;

    for (idx, slide) in slides_to_write.iter().enumerate() {
        let mut body_xml = String::new();
        for line in slide.body.lines() {
            body_xml.push_str(&format!(
                "          <a:p><a:r><a:rPr lang=\"en-US\" sz=\"2000\"/><a:t>{}</a:t></a:r></a:p>\n",
                xml_escape(line)
            ));
        }
        if body_xml.is_empty() {
            body_xml.push_str("          <a:p><a:endParaRPr lang=\"en-US\"/></a:p>\n");
        }

        let slide_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr/>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>
        <p:spPr><a:xfrm><a:off x="457200" y="274638"/><a:ext cx="8229600" cy="900000"/></a:xfrm></p:spPr>
        <p:txBody>
          <a:bodyPr/><a:lstStyle/>
          <a:p><a:r><a:rPr lang="en-US" sz="3600" b="1"/><a:t>{}</a:t></a:r></a:p>
        </p:txBody>
      </p:sp>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="3" name="Body"/><p:cNvSpPr/><p:nvPr><p:ph idx="1"/></p:nvPr></p:nvSpPr>
        <p:spPr><a:xfrm><a:off x="457200" y="1350000"/><a:ext cx="8229600" cy="3400000"/></a:xfrm></p:spPr>
        <p:txBody>
          <a:bodyPr/><a:lstStyle/>
{}        </p:txBody>
      </p:sp>
    </p:spTree>
  </p:cSld>
</p:sld>"#,
            xml_escape(&slide.title),
            body_xml
        );

        writer
            .start_file(format!("ppt/slides/slide{}.xml", idx + 1), opts)
            .map_err(|e| e.to_string())?;
        writer
            .write_all(slide_xml.as_bytes())
            .map_err(|e| e.to_string())?;
    }

    let cursor = writer.finish().map_err(|e| e.to_string())?;
    Ok(cursor.into_inner())
}
