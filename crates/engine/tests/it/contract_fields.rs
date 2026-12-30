//! What a mail-merge host relies on in a contract template survives open, typing and save:
//! bookmarks with their text, legacy form fields (`w:ffData`) and content controls (`w:sdt`).

use std::collections::BTreeMap;

use serde_json::json;
use wordcraft_engine::Session;
use wordcraft_engine::io::{open_bytes, save_bytes};

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;

fn contract() -> Vec<u8> {
    let run = |t: &str| format!(r#"<w:r><w:t xml:space="preserve">{t}</w:t></w:r>"#);
    let mark = |id: u8, name: &str, inner: &str| format!(r#"<w:bookmarkStart w:id="{id}" w:name="{name}"/>{inner}<w:bookmarkEnd w:id="{id}"/>"#);
    let field = format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"><w:ffData><w:name w:val="FFname"/><w:enabled/><w:calcOnExit w:val="0"/><w:textInput><w:default w:val="Vorgabe"/><w:maxLength w:val="40"/></w:textInput></w:ffData></w:fldChar></w:r><w:r><w:instrText xml:space="preserve"> FORMTEXT </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        run("Vorgabe")
    );
    let control = format!(
        r#"<w:sdt><w:sdtPr><w:alias w:val="Gehalt"/><w:tag w:val="snoopi:gehalt"/><w:id w:val="1001"/><w:lock w:val="sdtLocked"/><w:text/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>"#,
        run("3.000 €")
    );
    let body = format!(
        "<w:p>{}{}</w:p><w:p>{}</w:p><w:p>{control}</w:p><w:p>{}</w:p>",
        run("Eintritt: "),
        mark(1, "PEeintritt", &run("01.02.2027")),
        mark(2, "FFname", &field),
        run("Ende")
    );
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let mut zip = craft_zip::Writer::new();
    for (name, value) in [("_rels/.rels", rels.to_string()), ("word/document.xml", format!("<w:document {NS}><w:body>{body}</w:body></w:document>"))]
    {
        zip.add(name, value.as_bytes(), craft_zip::Compression::Deflated).unwrap();
    }
    zip.finish().unwrap()
}

fn body(docx: &[u8]) -> String {
    let mut zip = craft_zip::Archive::open(docx, craft_zip::Limits { max_entries: 100, max_total_bytes: 1 << 24 }).unwrap();
    String::from_utf8(zip.read("word/document.xml", 1 << 20).unwrap().unwrap()).unwrap()
}

/// Bookmark name → covered text, and every tag inside `w:ffData` and `w:sdtPr`.
fn inventory(docx: &[u8]) -> (BTreeMap<String, String>, Vec<String>) {
    let xml = body(docx);
    let attr = |tag: &str, name: &str| tag.split_once(&format!("{name}=\"")).and_then(|(_, rest)| rest.split('"').next()).map(str::to_string);
    let (mut marks, mut open, mut fields, mut inside) = (BTreeMap::new(), BTreeMap::new(), Vec::new(), false);
    for piece in xml.split('<').skip(1) {
        let Some((tag, text)) = piece.split_once('>') else { continue };
        if tag.starts_with("w:bookmarkStart") {
            let name = attr(tag, "w:name").unwrap();
            marks.insert(name.clone(), String::new());
            open.insert(attr(tag, "w:id").unwrap(), name);
        } else if tag.starts_with("w:bookmarkEnd") {
            open.remove(&attr(tag, "w:id").unwrap());
        } else if tag == "w:t" || tag.starts_with("w:t ") {
            for name in open.values() {
                marks.get_mut(name).unwrap().push_str(text);
            }
        }
        inside = inside && tag != "/w:ffData" && tag != "/w:sdtPr";
        if inside {
            fields.push(tag.trim_end_matches('/').trim_end().to_string());
        }
        inside = inside || tag == "w:ffData" || tag == "w:sdtPr";
    }
    assert!(open.is_empty(), "unclosed bookmarks: {open:?}");
    (marks, fields)
}

#[test]
fn typing_keeps_bookmarks_form_fields_and_content_controls() {
    let before = contract();
    let mut session = Session::new(open_bytes("vertrag.docx", &before).unwrap());
    session.run("text.insert", &json!({"text": "Getippt "})).unwrap();
    let after = save_bytes("vertrag.docx", &session.doc).unwrap();
    let ((marks, fields), (saved_marks, saved_fields)) = (inventory(&before), inventory(&after));
    assert_eq!(marks, saved_marks);
    assert_eq!(fields, saved_fields);
    let xml = body(&after);
    assert!(xml.contains("Getippt"), "the edit was saved");
}
