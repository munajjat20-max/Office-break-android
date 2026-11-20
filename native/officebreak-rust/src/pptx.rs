use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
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

fn slide_index_from_name(name: &str) -> Option<usize> {
    let stripped = name.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?;
    stripped.parse::<usize>().ok()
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

    let mut slide_entries: Vec<(usize, String)> = Vec::new();
    for i in 0..archive.len() {
        if let Ok(file) = archive.by_index(i) {
            let name = file.name().to_string();
            if let Some(num) = slide_index_from_name(&name) {
                slide_entries.push((num, name));
            }
        }
    }
    slide_entries.sort_by_key(|(num, _)| *num);

    let mut slides: Vec<NativeSlide> = Vec::new();
    for (num, path) in slide_entries {
        if let Ok(mut f) = archive.by_name(&path) {
            let mut xml = String::new();
            if f.read_to_string(&mut xml).is_ok() {
                let paras = extract_slide_paragraphs(&xml);
                let title = paras.first().cloned().unwrap_or_else(|| format!("Slide {}", num));
                let body = if paras.len() > 1 {
                    paras[1..].join("\n")
                } else {
                    String::new()
                };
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

fn extract_slide_paragraphs(xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut paras = Vec::new();
    let mut in_p = false;
    let mut in_t = false;
    let mut cur = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                b"p" => {
                    in_p = true;
                    cur.clear();
                }
                b"t" if in_p => in_t = true,
                _ => {}
            },
            Ok(Event::Text(e)) if in_p && in_t => {
                if let Ok(txt) = e.unescape() {
                    cur.push_str(&txt);
                }
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                b"t" => in_t = false,
                b"p" if in_p => {
                    in_p = false;
                    let trimmed = cur.trim();
                    if !trimmed.is_empty() {
                        paras.push(trimmed.to_string());
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    paras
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
        <p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
        <p:spPr><a:xfrm><a:off x="457200" y="274638"/><a:ext cx="8229600" cy="900000"/></a:xfrm></p:spPr>
        <p:txBody>
          <a:bodyPr/><a:lstStyle/>
          <a:p><a:r><a:rPr lang="en-US" sz="3600" b="1"/><a:t>{}</a:t></a:r></a:p>
        </p:txBody>
      </p:sp>
      <p:sp>
        <p:nvSpPr><p:cNvPr id="3" name="Body"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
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
