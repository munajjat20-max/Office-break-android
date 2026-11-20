use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocParagraph {
    pub id: String,
    pub style: String, // "Body", "Heading1", "Heading2"
    pub text: String,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NativeDocModel {
    pub title: String,
    pub paragraphs: Vec<DocParagraph>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocStats {
    pub paragraphs: usize,
    pub words: usize,
    pub chars: usize,
}

pub fn compute_stats(doc: &NativeDocModel) -> DocStats {
    let paragraphs = doc.paragraphs.len();
    let mut words = 0usize;
    let mut chars = 0usize;
    for p in &doc.paragraphs {
        words += p.text.split_whitespace().count();
        chars += p.text.chars().count();
    }
    DocStats {
        paragraphs,
        words,
        chars,
    }
}

pub fn parse_docx_bytes(bytes: &[u8]) -> Result<NativeDocModel, String> {
    if bytes.is_empty() {
        return Ok(NativeDocModel {
            title: "Untitled.docx".to_string(),
            paragraphs: vec![DocParagraph {
                id: "p_0".to_string(),
                style: "Body".to_string(),
                text: String::new(),
                bold: false,
                italic: false,
            }],
        });
    }

    // Check ZIP magic header ("PK") — fallback to plain UTF-8 text if not a ZIP package.
    if bytes.len() < 2 || bytes[0] != b'P' || bytes[1] != b'K' {
        let raw = String::from_utf8_lossy(bytes);
        let mut paras: Vec<DocParagraph> = raw
            .lines()
            .enumerate()
            .map(|(i, line)| DocParagraph {
                id: format!("p_{}", i),
                style: "Body".to_string(),
                text: line.to_string(),
                bold: false,
                italic: false,
            })
            .collect();
        if paras.is_empty() {
            paras.push(DocParagraph {
                id: "p_0".to_string(),
                style: "Body".to_string(),
                text: String::new(),
                bold: false,
                italic: false,
            });
        }
        return Ok(NativeDocModel {
            title: "Document.docx".to_string(),
            paragraphs: paras,
        });
    }

    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor).map_err(|e| format!("Invalid DOCX zip: {}", e))?;

    let mut xml = String::new();
    {
        let mut doc_xml = archive
            .by_name("word/document.xml")
            .map_err(|e| format!("Missing word/document.xml: {}", e))?;
        doc_xml
            .read_to_string(&mut xml)
            .map_err(|e| format!("Failed reading word/document.xml: {}", e))?;
    }

    parse_document_xml(&xml)
}

fn parse_document_xml(xml: &str) -> Result<NativeDocModel, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut buf = Vec::new();
    let mut paragraphs: Vec<DocParagraph> = Vec::new();

    let mut in_p = false;
    let mut in_t = false;
    let mut cur_text = String::new();
    let mut cur_style = String::from("Body");
    let mut cur_bold = false;
    let mut cur_italic = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                b"p" => {
                    in_p = true;
                    cur_text.clear();
                    cur_style = String::from("Body");
                    cur_bold = false;
                    cur_italic = false;
                }
                b"t" if in_p => {
                    in_t = true;
                }
                b"pStyle" if in_p => {
                    apply_pstyle_attr(e, &mut cur_style);
                }
                b"b" if in_p => {
                    cur_bold = !is_val_false(e);
                }
                b"i" if in_p => {
                    cur_italic = !is_val_false(e);
                }
                _ => {}
            },
            Ok(Event::Empty(ref e)) => match e.local_name().as_ref() {
                b"pStyle" if in_p => {
                    apply_pstyle_attr(e, &mut cur_style);
                }
                b"b" if in_p => {
                    cur_bold = !is_val_false(e);
                }
                b"i" if in_p => {
                    cur_italic = !is_val_false(e);
                }
                b"tab" if in_p => {
                    cur_text.push('\t');
                }
                b"br" | b"cr" if in_p => {
                    cur_text.push('\n');
                }
                _ => {}
            },
            Ok(Event::Text(e)) if in_p && in_t => {
                if let Ok(unescaped) = e.unescape() {
                    cur_text.push_str(&unescaped);
                }
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                b"t" => {
                    in_t = false;
                }
                b"p" if in_p => {
                    in_p = false;
                    let idx = paragraphs.len();
                    paragraphs.push(DocParagraph {
                        id: format!("p_{}", idx),
                        style: cur_style.clone(),
                        text: cur_text.clone(),
                        bold: cur_bold,
                        italic: cur_italic,
                    });
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parse error: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    if paragraphs.is_empty() {
        paragraphs.push(DocParagraph {
            id: "p_0".to_string(),
            style: "Body".to_string(),
            text: String::new(),
            bold: false,
            italic: false,
        });
    }

    Ok(NativeDocModel {
        title: "Document.docx".to_string(),
        paragraphs,
    })
}

fn apply_pstyle_attr(e: &quick_xml::events::BytesStart<'_>, cur_style: &mut String) {
    for attr in e.attributes().flatten() {
        if attr.key.local_name().as_ref() == b"val" {
            if let Ok(val) = attr.unescape_value() {
                let lower = val.to_lowercase();
                if lower.contains("heading1") || lower == "title" {
                    *cur_style = String::from("Heading1");
                } else if lower.contains("heading2") || lower == "subtitle" {
                    *cur_style = String::from("Heading2");
                }
            }
        }
    }
}

fn is_val_false(e: &quick_xml::events::BytesStart<'_>) -> bool {
    for attr in e.attributes().flatten() {
        if attr.key.local_name().as_ref() == b"val" {
            if let Ok(val) = attr.unescape_value() {
                let lower = val.to_lowercase();
                if lower == "0" || lower == "false" {
                    return true;
                }
            }
        }
    }
    false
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

pub fn write_docx_bytes(doc: &NativeDocModel) -> Result<Vec<u8>, String> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

    let doc_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

    let styles_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:style w:type="paragraph" w:default="1" w:styleId="Normal">
    <w:name w:val="Normal"/>
    <w:rPr><w:sz w:val="22"/></w:rPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="heading 1"/>
    <w:basedOn w:val="Normal"/>
    <w:rPr><w:b/><w:sz w:val="36"/></w:rPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="Heading2">
    <w:name w:val="heading 2"/>
    <w:basedOn w:val="Normal"/>
    <w:rPr><w:b/><w:sz w:val="28"/></w:rPr>
  </w:style>
</w:styles>"#;

    let mut body = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
"#,
    );

    for p in &doc.paragraphs {
        body.push_str("    <w:p>");
        if p.style == "Heading1" || p.style == "Heading2" {
            body.push_str("<w:pPr><w:pStyle w:val=\"");
            body.push_str(&p.style);
            body.push_str("\"/></w:pPr>");
        }
        body.push_str("<w:r>");
        if p.bold || p.italic {
            body.push_str("<w:rPr>");
            if p.bold {
                body.push_str("<w:b/>");
            }
            if p.italic {
                body.push_str("<w:i/>");
            }
            body.push_str("</w:rPr>");
        }
        body.push_str("<w:t xml:space=\"preserve\">");
        body.push_str(&xml_escape(&p.text));
        body.push_str("</w:t></w:r></w:p>\n");
    }

    body.push_str("    <w:sectPr/>\n  </w:body>\n</w:document>");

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
        .start_file("word/_rels/document.xml.rels", opts)
        .map_err(|e| e.to_string())?;
    writer
        .write_all(doc_rels.as_bytes())
        .map_err(|e| e.to_string())?;

    writer
        .start_file("word/styles.xml", opts)
        .map_err(|e| e.to_string())?;
    writer
        .write_all(styles_xml.as_bytes())
        .map_err(|e| e.to_string())?;

    writer
        .start_file("word/document.xml", opts)
        .map_err(|e| e.to_string())?;
    writer
        .write_all(body.as_bytes())
        .map_err(|e| e.to_string())?;

    let cursor = writer.finish().map_err(|e| e.to_string())?;
    Ok(cursor.into_inner())
}
