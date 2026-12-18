//! Text of a `.docx` file: a zip archive whose body is `word/document.xml`.

use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::Reader;

/// A real document.xml is far below this; it stops a zip bomb.
const MAX_XML_BYTES: u64 = 256 * 1024 * 1024;

/// Paragraph text of the document, one paragraph per line (table cells too).
pub fn extract(bytes: &[u8]) -> Result<String, String> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("not a valid .docx file: {e}"))?;
    let file = archive
        .by_name("word/document.xml")
        .map_err(|_| "not a valid .docx file: word/document.xml is missing".to_string())?;
    let mut xml = Vec::new();
    file.take(MAX_XML_BYTES)
        .read_to_end(&mut xml)
        .map_err(|e| format!("cannot read the document body: {e}"))?;
    paragraphs(&xml)
}

fn paragraphs(xml: &[u8]) -> Result<String, String> {
    let mut reader = Reader::from_reader(xml);
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_text = false;
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                b"t" => in_text = true,
                b"tab" => current.push('\t'),
                b"br" | b"cr" => current.push('\n'),
                _ => {}
            },
            Ok(Event::Empty(e)) => match e.local_name().as_ref() {
                b"p" => out.push(String::new()),
                b"tab" => current.push('\t'),
                b"br" | b"cr" => current.push('\n'),
                _ => {}
            },
            Ok(Event::Text(t)) if in_text => {
                let text = t.unescape().map_err(|e| format!("invalid document text: {e}"))?;
                current.push_str(&text);
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"t" => in_text = false,
                b"p" => out.push(std::mem::take(&mut current)),
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("invalid document XML: {e}")),
            _ => {}
        }
        buf.clear();
    }
    Ok(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn docx(body: &str) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(Cursor::new(&mut buf));
            zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
            let xml = format!(
                r#"<?xml version="1.0"?><w:document xmlns:w="x"><w:body>{body}</w:body></w:document>"#
            );
            zip.write_all(xml.as_bytes()).unwrap();
            zip.finish().unwrap();
        }
        buf
    }

    #[test]
    fn paragraphs_runs_tabs_and_breaks() {
        let bytes = docx(
            "<w:p><w:r><w:t>Hello </w:t></w:r><w:r><w:t>world</w:t></w:r></w:p>\
             <w:p><w:r><w:t>a</w:t><w:tab/><w:t>b</w:t><w:br/><w:t>c</w:t></w:r></w:p>\
             <w:p/>",
        );
        assert_eq!(extract(&bytes).unwrap(), "Hello world\na\tb\nc\n");
    }

    #[test]
    fn entities_are_decoded() {
        let bytes = docx("<w:p><w:r><w:t>R&amp;D &lt;x&gt;</w:t></w:r></w:p>");
        assert_eq!(extract(&bytes).unwrap(), "R&D <x>");
    }

    #[test]
    fn table_cells_are_included() {
        let bytes = docx("<w:tbl><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>");
        assert_eq!(extract(&bytes).unwrap(), "cell");
    }

    #[test]
    fn not_a_zip_is_an_error() {
        assert!(extract(b"plain text").is_err());
    }
}
