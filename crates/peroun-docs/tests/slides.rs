use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_docs::{Block, Deck, DeckError, MAX_PART_BYTES, MAX_ZIP_ENTRIES, read_slides};
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

const XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const NS: &str = concat!(
    r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
    r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#
);
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG: &str = "http://schemas.openxmlformats.org/package/2006";
const THUMBNAIL: &str = "docProps/thumbnail.jpeg";

struct TestDeck {
    parts: Vec<(String, Vec<u8>)>,
    filler: usize,
}

impl TestDeck {
    fn empty() -> Self {
        TestDeck {
            parts: Vec::new(),
            filler: 0,
        }
    }

    fn part(mut self, name: &str, body: impl Into<Vec<u8>>) -> Self {
        self.parts.push((name.to_string(), body.into()));
        self
    }

    // `order` is the sldIdLst as (relationship id, target, extra attributes).
    fn presentation(self, order: &[(&str, &str, &str)]) -> Self {
        let ids: String = order
            .iter()
            .enumerate()
            .map(|(i, (rid, _, _))| format!(r#"<p:sldId id="{}" r:id="{rid}"/>"#, 256 + i))
            .collect();
        let rels: Vec<Rel<'_>> = order
            .iter()
            .map(|(rid, target, extra)| (*rid, "slide", *target, *extra))
            .collect();
        let content = format!(
            r#"{XML}<Types xmlns="{PKG}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="jpeg" ContentType="image/jpeg"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/></Types>"#
        );
        self.part("[Content_Types].xml", content)
            .part(
                "ppt/presentation.xml",
                format!(
                    r#"{XML}<p:presentation {NS}><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="9144000" cy="6858000"/></p:presentation>"#
                ),
            )
            .part("ppt/_rels/presentation.xml.rels", rels_xml(&rels))
    }

    // Slides named slide1.xml.. in their list order, each a spTree body with sld attributes.
    fn with_slides(slides: &[(&str, &str)]) -> Self {
        let names: Vec<(String, String)> = (1..=slides.len())
            .map(|n| (format!("rId{}", n + 10), format!("slides/slide{n}.xml")))
            .collect();
        let order: Vec<(&str, &str, &str)> = names
            .iter()
            .map(|(rid, target)| (rid.as_str(), target.as_str(), ""))
            .collect();
        let mut deck = TestDeck::empty().presentation(&order);
        for (n, (attrs, tree)) in slides.iter().enumerate() {
            deck = deck.part(
                &format!("ppt/slides/slide{}.xml", n + 1),
                slide(attrs, tree),
            );
        }
        deck
    }

    // Pads the archive with empty entries until it holds `total` of them.
    fn entries(mut self, total: usize) -> Self {
        self.filler = total - self.parts.len() - 1;
        self
    }
}

impl TestDeck {
    fn write(&self, dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let mut root: Vec<Rel<'_>> = vec![("rId1", "officeDocument", "ppt/presentation.xml", "")];
        if self.parts.iter().any(|(part, _)| part == THUMBNAIL) {
            root.push(("rId2", "metadata/thumbnail", THUMBNAIL, ""));
        }
        let root = rels_xml(&root).replace(
            &format!("{REL}/metadata/thumbnail"),
            &format!("{PKG}/relationships/metadata/thumbnail"),
        );
        zip.start_file("_rels/.rels", deflated).unwrap();
        zip.write_all(root.as_bytes()).unwrap();
        for (part, body) in &self.parts {
            zip.start_file(part.as_str(), deflated).unwrap();
            zip.write_all(body).unwrap();
        }
        for n in 0..self.filler {
            zip.start_file(format!("ppt/filler/f{n}.xml"), stored)
                .unwrap();
        }
        zip.finish().unwrap();
        path
    }
}

// (id, relationship type under the office namespace, target, extra attributes)
type Rel<'a> = (&'a str, &'a str, &'a str, &'a str);

fn rels_xml(rels: &[Rel<'_>]) -> String {
    let items: String = rels
        .iter()
        .map(|(id, kind, target, extra)| {
            format!(r#"<Relationship Id="{id}" Type="{REL}/{kind}" Target="{target}"{extra}/>"#)
        })
        .collect();
    format!(r#"{XML}<Relationships xmlns="{PKG}/relationships">{items}</Relationships>"#)
}

fn sp_tree(tree: &str) -> String {
    format!(
        r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>"#
    )
}

fn slide(attrs: &str, tree: &str) -> String {
    format!(
        r#"{XML}<p:sld {NS}{attrs}>{}<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#,
        sp_tree(tree)
    )
}

fn notes(tree: &str) -> String {
    format!(r#"{XML}<p:notes {NS}>{}</p:notes>"#, sp_tree(tree))
}

fn shape(name: &str, nv_pr: &str, sp_attrs: &str, paragraphs: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="9" name="{name}"/><p:cNvSpPr{sp_attrs}/><p:nvPr>{nv_pr}</p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>{paragraphs}</p:txBody></p:sp>"#
    )
}

fn title(kind: &str, text: &str) -> String {
    shape(
        "Title 1",
        &format!(r#"<p:ph type="{kind}"/>"#),
        "",
        &para(None, text),
    )
}

fn body(paragraphs: &str) -> String {
    shape(
        "Content 2",
        r#"<p:ph type="body" idx="1"/>"#,
        "",
        paragraphs,
    )
}

fn text_box(paragraphs: &str) -> String {
    shape("TextBox 3", "", r#" txBox="1""#, paragraphs)
}

fn para(level: Option<u8>, text: &str) -> String {
    let ppr = level
        .map(|l| format!(r#"<a:pPr lvl="{l}"/>"#))
        .unwrap_or_default();
    format!(r#"<a:p>{ppr}<a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p>"#)
}

fn table(rows: &[&[&str]]) -> String {
    let cols = rows[0].len();
    let grid: String = (0..cols).map(|_| r#"<a:gridCol w="2032000"/>"#).collect();
    let body: String = rows
        .iter()
        .map(|row| {
            let cells: String = row
                .iter()
                .map(|cell| {
                    format!(
                        r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{}</a:txBody><a:tcPr/></a:tc>"#,
                        para(None, cell)
                    )
                })
                .collect();
            format!(r#"<a:tr h="370840">{cells}</a:tr>"#)
        })
        .collect();
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Table 4"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="0" y="0"/><a:ext cx="6096000" cy="741680"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr firstRow="1"/><a:tblGrid>{grid}</a:tblGrid>{body}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#
    )
}

fn picture(name: &str, descr: Option<&str>) -> String {
    let descr = descr
        .map(|d| format!(r#" descr="{d}""#))
        .unwrap_or_default();
    format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="5" name="{name}"{descr}/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdImg"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr/></p:pic>"#
    )
}

fn read(path: &Path) -> Deck {
    match read_slides(path) {
        Ok(deck) => deck,
        Err(e) => panic!("{} was refused: {}", path.display(), e.message()),
    }
}

fn refused(path: &Path) -> DeckError {
    match read_slides(path) {
        Ok(_) => panic!("{} was read", path.display()),
        Err(e) => e,
    }
}

fn is_unreadable(e: &DeckError) -> bool {
    matches!(e, DeckError::Unreadable) && e.message() == "This deck could not be read"
}

fn is_too_large(e: &DeckError) -> bool {
    matches!(e, DeckError::TooLarge) && e.message() == "This deck is too large to show here"
}

fn paragraphs(block: &Block) -> Vec<(u8, bool, String)> {
    match block {
        Block::Text(ps) => ps
            .iter()
            .map(|p| (p.level, p.bullet, p.text.clone()))
            .collect(),
        Block::Table(_) => panic!("a table where text was expected"),
        Block::Picture(_) => panic!("a picture where text was expected"),
    }
}

fn line(level: u8, bullet: bool, text: &str) -> (u8, bool, String) {
    (level, bullet, text.to_string())
}

#[test]
fn slides_in_deck_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = TestDeck::empty()
        .presentation(&[
            ("rId7", "slides/slide2.xml", ""),
            ("rId8", "slides/slide3.xml", ""),
            ("rId9", "slides/slide1.xml", ""),
        ])
        .part(
            "ppt/slides/slide3.xml",
            slide("", &title("title", "from three")),
        )
        .part(
            "ppt/slides/slide1.xml",
            slide("", &title("title", "from one")),
        )
        .part(
            "ppt/slides/slide2.xml",
            slide("", &title("title", "from two")),
        )
        .write(dir.path(), "order.pptx");
    let deck = read(&path);
    let got: Vec<(u32, Option<String>)> = deck
        .slides
        .iter()
        .map(|s| (s.number, s.title.clone()))
        .collect();
    let want = [(1, "from two"), (2, "from three"), (3, "from one")];
    assert_eq!(got, want.map(|(n, t)| (n, Some(t.to_string()))).to_vec());
    assert!(!deck.truncated);
    assert!(deck.slides.iter().all(|s| s.blocks.is_empty() && !s.hidden));
}

#[test]
fn titles_text_and_levels() {
    let dir = tempfile::tempdir().unwrap();
    let split = concat!(
        r#"<a:p><a:r><a:t>Spl</a:t></a:r><a:r><a:rPr b="1"/><a:t>it r</a:t></a:r>"#,
        r#"<a:r><a:t>un</a:t></a:r><a:br/><a:r><a:t>after</a:t></a:r></a:p>"#
    );
    let no_bullet = r#"<a:p><a:pPr><a:buNone/></a:pPr><a:r><a:t>No bullet</a:t></a:r></a:p>"#;
    let empty = r#"<a:p><a:endParaRPr lang="en-US"/></a:p>"#;
    let levels = [
        para(None, "Level zero"),
        para(Some(1), "Level one"),
        para(Some(2), "Level two"),
        empty.to_string(),
        no_bullet.to_string(),
        split.to_string(),
    ]
    .concat();
    let first = [
        title("title", "Agenda"),
        body(&levels),
        text_box(&para(None, "Loose note")),
    ];
    let second = title("ctrTitle", "Opening");
    let path = TestDeck::with_slides(&[("", &first.concat()), ("", &second)])
        .write(dir.path(), "text.pptx");
    let deck = read(&path);
    assert_eq!(deck.slides.len(), 2);
    let slide = &deck.slides[0];
    assert_eq!(slide.title.as_deref(), Some("Agenda"));
    assert_eq!(slide.blocks.len(), 2, "the title gives no block");
    assert_eq!(
        paragraphs(&slide.blocks[0]),
        vec![
            line(0, true, "Level zero"),
            line(1, true, "Level one"),
            line(2, true, "Level two"),
            line(0, false, "No bullet"),
            line(0, true, "Split run after"),
        ]
    );
    assert_eq!(
        paragraphs(&slide.blocks[1]),
        vec![line(0, false, "Loose note")]
    );
    assert_eq!(deck.slides[1].title.as_deref(), Some("Opening"));
    assert!(deck.slides[1].blocks.is_empty());
}

#[test]
fn tables_and_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let tree = [
        title("title", "Figures"),
        table(&[&["north", "south", "east"], &["one", "two", "three"]]),
        picture("Picture 5", Some("alpha chart")),
        picture("Picture 6", None),
    ]
    .concat();
    let path = TestDeck::with_slides(&[("", &tree)]).write(dir.path(), "figures.pptx");
    let deck = read(&path);
    let blocks = &deck.slides[0].blocks;
    assert_eq!(blocks.len(), 3);
    match &blocks[0] {
        Block::Table(rows) => assert_eq!(
            rows,
            &vec![
                vec!["north".to_string(), "south".to_string(), "east".to_string()],
                vec!["one".to_string(), "two".to_string(), "three".to_string()],
            ]
        ),
        _ => panic!("the first block is not a table"),
    }
    match &blocks[1] {
        Block::Picture(name) => assert_eq!(name.as_deref(), Some("alpha chart")),
        _ => panic!("the second block is not a picture"),
    }
    match &blocks[2] {
        Block::Picture(name) => assert_eq!(name.as_deref(), Some("Picture 6")),
        _ => panic!("the third block is not a picture"),
    }
}

fn notes_rels(target: &str, extra: &str) -> String {
    rels_xml(&[("rIdN", "notesSlide", target, extra)])
}

fn notes_slide(paragraphs: &str) -> String {
    notes(
        &[
            shape("Slide Image 1", r#"<p:ph type="sldImg"/>"#, "", ""),
            shape("Notes 2", r#"<p:ph type="body" idx="1"/>"#, "", paragraphs),
            shape(
                "Number 3",
                r#"<p:ph type="sldNum" idx="5"/>"#,
                "",
                &para(None, "1"),
            ),
        ]
        .concat(),
    )
}

#[test]
fn notes_and_hidden_slides() {
    let dir = tempfile::tempdir().unwrap();
    let path = TestDeck::with_slides(&[
        ("", &title("title", "Spoken")),
        (r#" show="0""#, &title("title", "Tucked away")),
        ("", &title("title", "Empty notes")),
    ])
    .part(
        "ppt/slides/_rels/slide1.xml.rels",
        notes_rels("../notesSlides/notesSlide1.xml", ""),
    )
    .part(
        "ppt/notesSlides/notesSlide1.xml",
        notes_slide(&[para(None, "first"), para(None, "second")].concat()),
    )
    .part(
        "ppt/slides/_rels/slide3.xml.rels",
        notes_rels("../notesSlides/notesSlide3.xml", ""),
    )
    .part(
        "ppt/notesSlides/notesSlide3.xml",
        notes_slide(r#"<a:p><a:endParaRPr/></a:p>"#),
    )
    .write(dir.path(), "notes.pptx");
    let deck = read(&path);
    let got: Vec<(bool, Option<&str>)> = deck
        .slides
        .iter()
        .map(|s| (s.hidden, s.notes.as_deref()))
        .collect();
    assert_eq!(
        got,
        vec![(false, Some("first\nsecond")), (true, None), (false, None)]
    );
    assert_eq!(deck.slides[1].number, 2);
    assert_eq!(deck.slides[1].title.as_deref(), Some("Tucked away"));
}

#[test]
fn thumbnail_when_present() {
    let dir = tempfile::tempdir().unwrap();
    let jpeg: &[u8] = b"\xFF\xD8\xFF\xE0fake-thumbnail-bytes\xFF\xD9";
    let with = TestDeck::with_slides(&[("", &title("title", "Cover"))])
        .part(THUMBNAIL, jpeg)
        .write(dir.path(), "with.pptx");
    let thumbnail = read(&with).thumbnail.expect("the thumbnail");
    assert_eq!(thumbnail.media_type, "image/jpeg");
    assert_eq!(thumbnail.data_base64, STANDARD.encode(jpeg));

    let without =
        TestDeck::with_slides(&[("", &title("title", "Cover"))]).write(dir.path(), "without.pptx");
    assert!(read(&without).thumbnail.is_none());
}

#[test]
fn zip_bomb_parts_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let flood = "a".repeat(MAX_PART_BYTES as usize + 1024 * 1024);
    let bomb = TestDeck::with_slides(&[("", &title("title", &flood))]);
    let compressed = std::fs::metadata(bomb.write(dir.path(), "bomb.pptx"))
        .unwrap()
        .len();
    assert!(
        compressed < MAX_PART_BYTES / 100,
        "the stream is highly compressible"
    );
    assert!(is_too_large(&refused(&dir.path().join("bomb.pptx"))));

    let crowded = TestDeck::with_slides(&[("", &title("title", "Crowded"))])
        .entries(MAX_ZIP_ENTRIES + 1)
        .write(dir.path(), "crowded.pptx");
    assert!(is_too_large(&refused(&crowded)));

    let full = TestDeck::with_slides(&[("", &title("title", "Full"))])
        .entries(MAX_ZIP_ENTRIES)
        .write(dir.path(), "full.pptx");
    assert_eq!(read(&full).slides[0].title.as_deref(), Some("Full"));
}

#[test]
fn doctype_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let hostile = slide("", &title("title", "&a;")).replacen(
        XML,
        &format!(r#"{XML}<!DOCTYPE x [<!ENTITY a "aaaa">]>"#),
        1,
    );
    let path = TestDeck::empty()
        .presentation(&[("rId1", "slides/slide1.xml", "")])
        .part("ppt/slides/slide1.xml", hostile)
        .write(dir.path(), "doctype.pptx");
    assert!(is_unreadable(&refused(&path)));
}

fn plain_zip(path: &Path) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    zip.start_file("notes.txt", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"plain words, no deck here").unwrap();
    zip.finish().unwrap();
}

#[test]
fn missing_parts_fail_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let missing = TestDeck::empty()
        .presentation(&[
            ("rId1", "slides/slide1.xml", ""),
            ("rId2", "slides/slide9.xml", ""),
        ])
        .part(
            "ppt/slides/slide1.xml",
            slide("", &title("title", "Present")),
        )
        .write(dir.path(), "missing.pptx");
    assert!(is_unreadable(&refused(&missing)));

    let not_a_deck = dir.path().join("plain.zip");
    plain_zip(&not_a_deck);
    assert!(is_unreadable(&refused(&not_a_deck)));
    let not_a_zip = dir.path().join("plain.pptx");
    std::fs::write(&not_a_zip, b"plain text pretending to be a deck").unwrap();
    assert!(is_unreadable(&refused(&not_a_zip)));

    let external = r#" TargetMode="External""#;
    let path = TestDeck::empty()
        .presentation(&[
            ("rId1", "slides/slide1.xml", ""),
            ("rId2", "../../../x.xml", ""),
            ("rId3", "https://example.invalid/slide2.xml", external),
        ])
        .part("ppt/slides/slide1.xml", slide("", &title("title", "Kept")))
        .part(
            "ppt/slides/_rels/slide1.xml.rels",
            notes_rels("../notesSlides/notesSlide1.xml", ""),
        )
        .part(
            "ppt/notesSlides/notesSlide1.xml",
            notes_slide(&para(None, "found")),
        )
        .part("x.xml", slide("", &title("title", "Escaped")))
        .write(dir.path(), "targets.pptx");
    let deck = read(&path);
    let titles: Vec<Option<&str>> = deck.slides.iter().map(|s| s.title.as_deref()).collect();
    assert_eq!(titles, vec![Some("Kept")]);
    assert_eq!(deck.slides[0].notes.as_deref(), Some("found"));
}

#[test]
fn control_characters_are_removed() {
    let dir = tempfile::tempdir().unwrap();
    let tree = [
        title("title", "a\u{1}b\u{7}c"),
        body(&para(None, "tab\there\u{1b}")),
        table(&[&["ce\u{2}ll", "x\ty"]]),
        picture("Picture 5", Some("pic\u{8}ture")),
    ]
    .concat();
    let path = TestDeck::with_slides(&[("", &tree)])
        .part(
            "ppt/slides/_rels/slide1.xml.rels",
            notes_rels("../notesSlides/notesSlide1.xml", ""),
        )
        .part(
            "ppt/notesSlides/notesSlide1.xml",
            notes_slide(&[para(None, "no\u{c}tes"), para(None, "keep\tthis")].concat()),
        )
        .write(dir.path(), "control.pptx");
    let deck = read(&path);
    let slide = &deck.slides[0];
    assert_eq!(slide.title.as_deref(), Some("abc"));
    assert_eq!(
        paragraphs(&slide.blocks[0]),
        vec![line(0, true, "tab\there")]
    );
    match &slide.blocks[1] {
        Block::Table(rows) => assert_eq!(rows, &vec![vec!["cell".to_string(), "x\ty".to_string()]]),
        _ => panic!("the second block is not a table"),
    }
    match &slide.blocks[2] {
        Block::Picture(name) => assert_eq!(name.as_deref(), Some("picture")),
        _ => panic!("the third block is not a picture"),
    }
    assert_eq!(slide.notes.as_deref(), Some("notes\nkeep\tthis"));
}
