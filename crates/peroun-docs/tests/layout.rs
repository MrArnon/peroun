use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use peroun_docs::layout::{read_layout, read_media};
use peroun_docs::limits::{
    MAX_GROUP_DEPTH, MAX_LAYOUT_TEXT, MAX_MEDIA_BYTES, MAX_RUNS, MAX_SHAPES_DECK, MAX_SHAPES_SLIDE,
};
use peroun_docs::{DeckError, MAX_SLIDES};
use serde_json::{Number, Value, json};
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
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";
const GROUP_TREE: &str =
    r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers-4b/slides")
        .join(name)
}

// (id, relationship type under the office namespace, target)
type Rel = (String, String, String);

fn rel(id: &str, kind: &str, target: &str) -> Rel {
    (id.to_string(), kind.to_string(), target.to_string())
}

fn rels_xml(rels: &[Rel]) -> String {
    let items: String = rels
        .iter()
        .map(|(id, kind, target)| {
            format!(r#"<Relationship Id="{id}" Type="{REL}/{kind}" Target="{target}"/>"#)
        })
        .collect();
    format!(r#"{XML}<Relationships xmlns="{PKG}/relationships">{items}</Relationships>"#)
}

struct TestSlide {
    part: String,
    attrs: String,
    background: String,
    tree: String,
    rels: Vec<Rel>,
}

fn test_slide(tree: impl Into<String>) -> TestSlide {
    TestSlide {
        part: String::new(),
        attrs: String::new(),
        background: String::new(),
        tree: tree.into(),
        rels: Vec::new(),
    }
}

impl TestSlide {
    fn part(mut self, name: &str) -> Self {
        self.part = name.to_string();
        self
    }

    fn attrs(mut self, attrs: &str) -> Self {
        self.attrs = attrs.to_string();
        self
    }

    fn background(mut self, bg: &str) -> Self {
        self.background = bg.to_string();
        self
    }

    fn rel(mut self, id: &str, kind: &str, target: &str) -> Self {
        self.rels.push(rel(id, kind, target));
        self
    }
}

fn theme() -> String {
    let accents = ["4F81BD", "C0504D", "9BBB59", "8064A2", "4BACC6", "F79646"]
        .iter()
        .enumerate()
        .map(|(n, v)| {
            format!(
                r#"<a:accent{0}><a:srgbClr val="{v}"/></a:accent{0}>"#,
                n + 1
            )
        })
        .collect::<String>();
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let line = r#"<a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>"#;
    format!(
        concat!(
            r#"{xml}<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Fake"><a:themeElements>"#,
            r#"<a:clrScheme name="Fake"><a:dk1><a:sysClr val="windowText" lastClr="102030"/></a:dk1>"#,
            r#"<a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="1F497D"/></a:dk2>"#,
            r#"<a:lt2><a:srgbClr val="EEECE1"/></a:lt2>{accents}<a:hlink><a:srgbClr val="0000FF"/></a:hlink>"#,
            r#"<a:folHlink><a:srgbClr val="800080"/></a:folHlink></a:clrScheme>"#,
            r#"<a:fontScheme name="Fake"><a:majorFont><a:latin typeface="Fake Major"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont>"#,
            r#"<a:minorFont><a:latin typeface="Fake Minor"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme>"#,
            r#"<a:fmtScheme name="Fake"><a:fillStyleLst>{fill}{fill}{fill}</a:fillStyleLst>"#,
            r#"<a:lnStyleLst>{line}{line}{line}</a:lnStyleLst>"#,
            r#"<a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>"#,
            r#"<a:bgFillStyleLst>{fill}{fill}{fill}</a:bgFillStyleLst></a:fmtScheme>"#,
            r#"</a:themeElements></a:theme>"#
        ),
        xml = XML,
        accents = accents,
        fill = fill,
        line = line,
    )
}

const CLR_MAP: &str = r#"<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#;

fn level(n: u8, attrs: &str, bullet: &str, run: &str) -> String {
    format!(
        r#"<a:lvl{n}pPr{attrs}>{bullet}<a:defRPr{run}><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl{n}pPr>"#
    )
}

fn text_styles() -> String {
    let title = r#"<a:lvl1pPr algn="ctr"><a:buNone/><a:defRPr sz="4400"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mj-lt"/></a:defRPr></a:lvl1pPr>"#;
    let body = [
        level(
            1,
            r#" marL="342900" indent="-342900""#,
            r#"<a:buChar char="•"/>"#,
            r#" sz="3200""#,
        ),
        level(
            2,
            r#" marL="742950" indent="-285750""#,
            r#"<a:buChar char="–"/>"#,
            r#" sz="2800""#,
        ),
        level(
            3,
            r#" marL="1143000" indent="-228600""#,
            r#"<a:buChar char="•"/>"#,
            r#" sz="2400""#,
        ),
    ]
    .concat();
    let other = (1..=3)
        .map(|n| level(n, "", "", r#" sz="1800""#))
        .collect::<String>();
    format!(
        "<p:txStyles><p:titleStyle>{title}</p:titleStyle><p:bodyStyle>{body}</p:bodyStyle><p:otherStyle>{other}</p:otherStyle></p:txStyles>"
    )
}

fn default_text_style() -> String {
    let levels = (1..=3)
        .map(|n| level(n, "", "", r#" sz="1800""#))
        .collect::<String>();
    format!("<p:defaultTextStyle>{levels}</p:defaultTextStyle>")
}

fn ph_shape(
    name: &str,
    ph: &str,
    sp_pr: &str,
    body_pr: &str,
    lst_style: &str,
    paras: &str,
) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="{name}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr>{sp_pr}</p:spPr><p:txBody><a:bodyPr{body_pr}/><a:lstStyle>{lst_style}</a:lstStyle>{paras}</p:txBody></p:sp>"#
    )
}

fn xfrm(x: i64, y: i64, w: i64, h: i64) -> String {
    format!(r#"<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>"#)
}

fn master_tree() -> String {
    let title = ph_shape(
        "Title",
        r#"<p:ph type="title"/>"#,
        &xfrm(457200, 274638, 8229600, 1143000),
        r#" anchor="ctr""#,
        "",
        "<a:p/>",
    );
    let body = ph_shape(
        "Body",
        r#"<p:ph type="body" idx="1"/>"#,
        &xfrm(457200, 1600200, 8229600, 4525963),
        "",
        "",
        "<a:p/>",
    );
    format!("{title}{body}")
}

fn layout_tree() -> String {
    let title = ph_shape("Title", r#"<p:ph type="title"/>"#, "", "", "", "<a:p/>");
    let body = ph_shape("Body", r#"<p:ph idx="1"/>"#, "", "", "", "<a:p/>");
    format!("{title}{body}")
}

struct TestDeck {
    width: i64,
    height: i64,
    slides: Vec<TestSlide>,
    clr_map: String,
    master_tree: String,
    layout_tree: String,
    layout_attrs: String,
    extra: Vec<(String, Vec<u8>)>,
    method: CompressionMethod,
}

fn deck(slides: Vec<TestSlide>) -> TestDeck {
    TestDeck {
        width: 9144000,
        height: 6858000,
        slides,
        clr_map: CLR_MAP.to_string(),
        master_tree: master_tree(),
        layout_tree: layout_tree(),
        layout_attrs: String::new(),
        extra: Vec::new(),
        method: CompressionMethod::Deflated,
    }
}

impl TestDeck {
    fn part(mut self, name: &str, body: impl Into<Vec<u8>>) -> Self {
        self.extra.push((name.to_string(), body.into()));
        self
    }

    fn stored(mut self) -> Self {
        self.method = CompressionMethod::Stored;
        self
    }

    fn slide_part(&self, n: usize) -> String {
        let s = &self.slides[n];
        if s.part.is_empty() {
            format!("slide{}.xml", n + 1)
        } else {
            s.part.clone()
        }
    }

    fn presentation(&self) -> (String, String) {
        let mut rels = vec![
            rel("rId1", "slideMaster", "slideMasters/slideMaster1.xml"),
            rel("rId2", "theme", "theme/theme1.xml"),
        ];
        let mut ids = String::new();
        for n in 0..self.slides.len() {
            let rid = format!("rId{}", n + 10);
            ids.push_str(&format!(r#"<p:sldId id="{}" r:id="{rid}"/>"#, 256 + n));
            rels.push(rel(
                &rid,
                "slide",
                &format!("slides/{}", self.slide_part(n)),
            ));
        }
        let body = format!(
            r#"{XML}<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="{}" cy="{}"/><p:notesSz cx="6858000" cy="9144000"/>{}</p:presentation>"#,
            self.width,
            self.height,
            default_text_style()
        );
        (body, rels_xml(&rels))
    }

    fn master(&self) -> String {
        format!(
            r#"{XML}<p:sldMaster {NS}><p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg><p:spTree>{GROUP_TREE}{}</p:spTree></p:cSld>{}<p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst>{}</p:sldMaster>"#,
            self.master_tree,
            self.clr_map,
            text_styles()
        )
    }

    fn layout(&self) -> String {
        format!(
            r#"{XML}<p:sldLayout {NS}{} preserve="1"><p:cSld name="Fake layout"><p:spTree>{GROUP_TREE}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#,
            self.layout_attrs, self.layout_tree
        )
    }

    fn parts(&self) -> Vec<(String, Vec<u8>)> {
        let ct = "application/vnd.openxmlformats-officedocument.presentationml";
        let mut overrides = format!(
            r#"<Override PartName="/ppt/presentation.xml" ContentType="{ct}.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="{ct}.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="{ct}.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#
        );
        for n in 0..self.slides.len() {
            overrides.push_str(&format!(
                r#"<Override PartName="/ppt/slides/{}" ContentType="{ct}.slide+xml"/>"#,
                self.slide_part(n)
            ));
        }
        let defaults: String = [
            (
                "rels",
                "application/vnd.openxmlformats-package.relationships+xml",
            ),
            ("xml", "application/xml"),
            ("png", "image/png"),
            ("jpeg", "image/jpeg"),
            ("gif", "image/gif"),
            ("bmp", "image/bmp"),
            ("webp", "image/webp"),
            ("emf", "image/x-emf"),
        ]
        .iter()
        .map(|(ext, kind)| format!(r#"<Default Extension="{ext}" ContentType="{kind}"/>"#))
        .collect();
        let (presentation, presentation_rels) = self.presentation();
        let mut parts: Vec<(String, Vec<u8>)> = vec![
            (
                "[Content_Types].xml".into(),
                format!(r#"{XML}<Types xmlns="{PKG}/content-types">{defaults}{overrides}</Types>"#)
                    .into(),
            ),
            (
                "_rels/.rels".into(),
                rels_xml(&[rel("rId1", "officeDocument", "ppt/presentation.xml")]).into(),
            ),
            ("ppt/presentation.xml".into(), presentation.into()),
            (
                "ppt/_rels/presentation.xml.rels".into(),
                presentation_rels.into(),
            ),
            ("ppt/theme/theme1.xml".into(), theme().into()),
            (
                "ppt/slideMasters/slideMaster1.xml".into(),
                self.master().into(),
            ),
            (
                "ppt/slideMasters/_rels/slideMaster1.xml.rels".into(),
                rels_xml(&[
                    rel("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml"),
                    rel("rId2", "theme", "../theme/theme1.xml"),
                ])
                .into(),
            ),
            (
                "ppt/slideLayouts/slideLayout1.xml".into(),
                self.layout().into(),
            ),
            (
                "ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(),
                rels_xml(&[rel(
                    "rId1",
                    "slideMaster",
                    "../slideMasters/slideMaster1.xml",
                )])
                .into(),
            ),
        ];
        for (n, s) in self.slides.iter().enumerate() {
            let name = self.slide_part(n);
            let body = format!(
                r#"{XML}<p:sld {NS} xmlns:mc="{MC}" xmlns:p14="{P14}"{}><p:cSld>{}<p:spTree>{GROUP_TREE}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#,
                s.attrs, s.background, s.tree
            );
            let mut rels = vec![rel(
                "rId1",
                "slideLayout",
                "../slideLayouts/slideLayout1.xml",
            )];
            rels.extend(s.rels.iter().cloned());
            parts.push((format!("ppt/slides/{name}"), body.into()));
            parts.push((
                format!("ppt/slides/_rels/{name}.rels"),
                rels_xml(&rels).into(),
            ));
        }
        parts.extend(self.extra.iter().cloned());
        parts
    }

    fn write(&self, dir: &Path, name: &str) -> PathBuf {
        write_parts(dir, name, &self.parts(), self.method)
    }
}

fn model(path: &Path) -> Value {
    match read_layout(File::open(path).unwrap()) {
        Ok(deck) => serde_json::to_value(&deck).unwrap(),
        Err(e) => panic!("{path:?}: {}", e.message()),
    }
}

fn read_built(deck: &TestDeck) -> Value {
    let dir = tempfile::tempdir().unwrap();
    model(&deck.write(dir.path(), "fake.pptx"))
}

// Numbers compared by value, so 44 and 44.0 are the same answer.
fn normal(value: &Value) -> Value {
    match value {
        Value::Number(n) => Value::Number(Number::from_f64(n.as_f64().unwrap()).unwrap()),
        Value::Array(items) => Value::Array(items.iter().map(normal).collect()),
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), normal(v))).collect())
        }
        other => other.clone(),
    }
}

fn assert_same(got: &Value, want: &Value, what: &str) {
    assert_eq!(normal(got), normal(want), "{what}");
}

fn num(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("not a number: {value}"))
}

fn slides(deck: &Value) -> &Vec<Value> {
    deck["slides"].as_array().expect("slides")
}

fn shapes(deck: &Value, slide: usize) -> &Vec<Value> {
    slides(deck)[slide]["shapes"].as_array().expect("shapes")
}

fn frame(shape: &Value) -> [f64; 4] {
    ["x", "y", "w", "h"].map(|k| num(&shape[k]))
}

// Every shape, groups' children included, in z-order.
fn flat(list: &[Value]) -> Vec<&Value> {
    let mut out = Vec::new();
    for shape in list {
        out.push(shape);
        if shape["kind"] == "group" {
            out.extend(flat(shape["shapes"].as_array().unwrap()));
        }
    }
    out
}

fn texts_of(shape: &Value) -> Vec<String> {
    match shape["text"]["paragraphs"].as_array() {
        Some(paras) => paras
            .iter()
            .map(|p| {
                p["runs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|r| r["text"].as_str().unwrap())
                    .collect::<String>()
            })
            .collect(),
        None => Vec::new(),
    }
}

fn runs_of(shape: &Value) -> Vec<&Value> {
    shape["text"]["paragraphs"]
        .as_array()
        .map(|ps| {
            ps.iter()
                .flat_map(|p| p["runs"].as_array().unwrap())
                .collect()
        })
        .unwrap_or_default()
}

// The limits' integer type is the core's choice.
fn count<T: TryInto<usize>>(limit: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    limit.try_into().unwrap()
}

fn is_unreadable(e: &DeckError) -> bool {
    matches!(e, DeckError::Unreadable) && e.message() == "This deck could not be read"
}

fn sp(name: &str, sp_pr: &str, tx: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr>{sp_pr}</p:spPr>{tx}</p:sp>"#
    )
}

fn geom(prst: &str) -> String {
    format!(r#"<a:prstGeom prst="{prst}"><a:avLst/></a:prstGeom>"#)
}

fn filled(x: i64, y: i64, w: i64, h: i64, prst: &str, fill: &str) -> String {
    let fill = if fill.is_empty() {
        "<a:noFill/>".to_string()
    } else {
        format!("<a:solidFill>{fill}</a:solidFill>")
    };
    sp(
        "Fake box",
        &format!(
            "{}{}{fill}<a:ln><a:noFill/></a:ln>",
            xfrm(x, y, w, h),
            geom(prst)
        ),
        "",
    )
}

fn srgb(val: &str) -> String {
    format!(r#"<a:srgbClr val="{val}"/>"#)
}

// `body_pr` is the whole element.
fn text_box_with(x: i64, y: i64, w: i64, h: i64, body_pr: &str, paras: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="4" name="Fake text"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr>{}{}<a:noFill/></p:spPr><p:txBody>{body_pr}<a:lstStyle/>{paras}</p:txBody></p:sp>"#,
        xfrm(x, y, w, h),
        geom("rect"),
    )
}

// `attrs` are the bodyPr's attributes.
fn text_box(x: i64, y: i64, w: i64, h: i64, attrs: &str, paras: &str) -> String {
    text_box_with(x, y, w, h, &format!("<a:bodyPr{attrs}/>"), paras)
}

fn para(ppr: &str, runs: &str) -> String {
    format!("<a:p>{ppr}{runs}</a:p>")
}

fn run(attrs: &str, children: &str, text: &str) -> String {
    format!(r#"<a:r><a:rPr lang="en-US"{attrs}>{children}</a:rPr><a:t>{text}</a:t></a:r>"#)
}

fn plain(text: &str) -> String {
    para("", &run("", "", text))
}

fn group(off: [i64; 4], ch: [i64; 4], children: &str) -> String {
    format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="5" name="Fake group"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/><a:chOff x="{}" y="{}"/><a:chExt cx="{}" cy="{}"/></a:xfrm></p:grpSpPr>{children}</p:grpSp>"#,
        off[0], off[1], off[2], off[3], ch[0], ch[1], ch[2], ch[3]
    )
}

fn picture(rid: &str, frame: [i64; 4], src_rect: &str) -> String {
    format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="6" name="Fake picture"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{rid}"/>{src_rect}<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}{}</p:spPr></p:pic>"#,
        xfrm(frame[0], frame[1], frame[2], frame[3]),
        geom("rect")
    )
}

fn graphic_frame(frame: [i64; 4], uri: &str, inner: &str) -> String {
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="7" name="Fake frame"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></p:xfrm><a:graphic><a:graphicData uri="{uri}">{inner}</a:graphicData></a:graphic></p:graphicFrame>"#,
        frame[0], frame[1], frame[2], frame[3]
    )
}

fn cell(attrs: &str, text: &str, fill: &str) -> String {
    let paras = if text.is_empty() {
        "<a:p/>".to_string()
    } else {
        plain(text)
    };
    format!(
        "<a:tc{attrs}><a:txBody><a:bodyPr/><a:lstStyle/>{paras}</a:txBody><a:tcPr>{fill}</a:tcPr></a:tc>"
    )
}

fn table(columns: &[i64], rows: &[(i64, String)]) -> String {
    let grid: String = columns
        .iter()
        .map(|w| format!(r#"<a:gridCol w="{w}"/>"#))
        .collect();
    let rows: String = rows
        .iter()
        .map(|(h, cells)| format!(r#"<a:tr h="{h}">{cells}</a:tr>"#))
        .collect();
    format!("<a:tbl><a:tblPr/><a:tblGrid>{grid}</a:tblGrid>{rows}</a:tbl>")
}

const TABLE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";

#[test]
fn deck_size_and_slide_order() {
    let marked = |name: &str| text_box(914400, 914400, 3657600, 914400, "", &plain(name));
    let mut built = deck(vec![
        test_slide(marked("Fake gamma")).part("slide3.xml"),
        test_slide(marked("Fake alpha"))
            .part("slide1.xml")
            .attrs(r#" show="0""#),
        test_slide(marked("Fake beta")).part("slide2.xml"),
    ]);
    built.width = 12192000;
    built.height = 6858000;
    let got = read_built(&built);
    assert_same(&got["width"], &json!(12192000), "width");
    assert_same(&got["height"], &json!(6858000), "height");
    assert_eq!(got["truncated"], json!(false));
    let order: Vec<(f64, bool, Vec<String>)> = slides(&got)
        .iter()
        .map(|s| {
            (
                num(&s["number"]),
                s["hidden"].as_bool().unwrap(),
                texts_of(&s["shapes"][0]),
            )
        })
        .collect();
    assert_eq!(
        order,
        vec![
            (1.0, false, vec!["Fake gamma".to_string()]),
            (2.0, true, vec!["Fake alpha".to_string()]),
            (3.0, false, vec!["Fake beta".to_string()]),
        ]
    );
}

const FIXTURES: [&str; 3] = ["rho-layout", "sigma-shapes", "tau-content"];

fn expected(deck: &str) -> Value {
    let text = std::fs::read_to_string(fixture(&format!("{deck}.layout.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn layouts_match_the_fixtures() {
    for deck in FIXTURES {
        let got = model(&fixture(&format!("{deck}.pptx")));
        assert_same(&got, &expected(deck), deck);
    }
}

fn colours_in(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                if matches!(key.as_str(), "colour" | "fill")
                    && let Some(text) = v.as_str()
                {
                    out.push(text.to_string());
                }
                colours_in(v, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|v| colours_in(v, out)),
        _ => {}
    }
}

fn is_colour(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
}

#[test]
fn colours_are_checked() {
    for deck in FIXTURES {
        let mut found = Vec::new();
        colours_in(&model(&fixture(&format!("{deck}.pptx"))), &mut found);
        assert!(!found.is_empty(), "{deck}: no colour at all");
        for colour in found {
            assert!(is_colour(&colour), "{deck}: {colour:?}");
        }
    }
    let mut found = Vec::new();
    let shouting = filled(0, 0, 10, 10, "rect", &srgb("ABCDEF"));
    colours_in(&read_built(&deck(vec![test_slide(shouting)])), &mut found);
    assert!(found.contains(&"#abcdef".to_string()), "{found:?}");
    assert!(found.iter().all(|c| is_colour(c)), "{found:?}");
}

#[test]
fn shapes_keep_position_size_and_rotation() {
    let turned = sp(
        "Fake turned",
        &format!(
            r#"<a:xfrm rot="5400000" flipH="1"><a:off x="100000" y="200000"/><a:ext cx="300000" cy="400000"/></a:xfrm>{}<a:solidFill>{}</a:solidFill><a:ln w="12700"><a:solidFill>{}</a:solidFill></a:ln>"#,
            geom("ellipse"),
            srgb("F59E0B"),
            srgb("0A0B0C")
        ),
        "",
    );
    let tilted = sp(
        "Fake tilted",
        &format!(
            r#"<a:xfrm rot="1800000" flipV="1"><a:off x="500000" y="600000"/><a:ext cx="700000" cy="800000"/></a:xfrm>{}<a:noFill/>"#,
            geom("roundRect")
        ),
        "",
    );
    let connector = format!(
        r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="8" name="Fake connector"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr>{}{}<a:ln w="9525"><a:solidFill>{}</a:solidFill></a:ln></p:spPr></p:cxnSp>"#,
        xfrm(1000000, 1100000, 1200000, 0),
        geom("straightConnector1"),
        srgb("336699")
    );
    let line = filled(2000000, 2100000, 2200000, 0, "line", "");
    let tree = [turned, tilted, connector, line].concat();
    let got = read_built(&deck(vec![test_slide(tree)]));
    let list = shapes(&got, 0);
    assert_eq!(list.len(), 4);

    assert_eq!(frame(&list[0]), [100000.0, 200000.0, 300000.0, 400000.0]);
    assert_eq!(num(&list[0]["rotation"]), 90.0);
    assert_eq!(
        (list[0]["flipH"].clone(), list[0]["flipV"].clone()),
        (json!(true), json!(false))
    );
    assert_eq!(list[0]["kind"], "box");
    assert_eq!(list[0]["geometry"], "ellipse");
    assert_eq!(list[0]["fill"], "#f59e0b");
    assert_same(
        &list[0]["line"],
        &json!({ "colour": "#0a0b0c", "width": 12700 }),
        "outline",
    );
    assert_eq!(list[0]["text"], Value::Null);

    assert_eq!(frame(&list[1]), [500000.0, 600000.0, 700000.0, 800000.0]);
    assert_eq!(num(&list[1]["rotation"]), 30.0);
    assert_eq!(
        (list[1]["flipH"].clone(), list[1]["flipV"].clone()),
        (json!(false), json!(true))
    );
    assert_eq!(list[1]["geometry"], "roundRect");
    assert_eq!(list[1]["fill"], Value::Null);
    assert_eq!(list[1]["line"], Value::Null);

    assert_eq!(list[2]["kind"], "box");
    assert_eq!(list[2]["geometry"], "line");
    assert_eq!(frame(&list[2]), [1000000.0, 1100000.0, 1200000.0, 0.0]);
    assert_same(
        &list[2]["line"],
        &json!({ "colour": "#336699", "width": 9525 }),
        "connector",
    );

    assert_eq!(list[3]["geometry"], "line");
    assert_eq!(num(&list[3]["rotation"]), 0.0);
}

fn depth(list: &[Value]) -> usize {
    list.iter()
        .filter(|s| s["kind"] == "group")
        .map(|s| 1 + depth(s["shapes"].as_array().unwrap()))
        .max()
        .unwrap_or(0)
}

fn nested(levels: usize) -> String {
    let same = [400000, 400000, 800000, 800000];
    let mut tree = filled(400000, 400000, 800000, 800000, "rect", &srgb("00FF00"));
    for _ in 0..levels {
        tree = group(same, same, &tree);
    }
    tree
}

#[test]
fn groups_nest_within_depth() {
    let child = filled(1500000, 1500000, 2000000, 1000000, "rect", &srgb("FF0000"));
    let inner = group(
        [500000, 500000, 4000000, 2000000],
        [0, 0, 8000000, 4000000],
        &filled(0, 0, 8000000, 4000000, "ellipse", &srgb("0000FF")),
    );
    let outer = group(
        [1000000, 2000000, 2000000, 1000000],
        [500000, 500000, 4000000, 2000000],
        &format!("{child}{inner}"),
    );
    let got = read_built(&deck(vec![test_slide(outer)]));
    let list = shapes(&got, 0);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["kind"], "group");
    assert_eq!(
        frame(&list[0]),
        [1000000.0, 2000000.0, 2000000.0, 1000000.0]
    );
    let children = list[0]["shapes"].as_array().unwrap();
    assert_eq!(children.len(), 2);
    assert_eq!(
        frame(&children[0]),
        [1500000.0, 2500000.0, 1000000.0, 500000.0]
    );
    assert_eq!(children[0]["fill"], "#ff0000");
    assert_eq!(children[1]["kind"], "group");
    assert_eq!(
        frame(&children[1]),
        [1000000.0, 2000000.0, 2000000.0, 1000000.0]
    );
    let grandchild = &children[1]["shapes"][0];
    assert_eq!(grandchild["geometry"], "ellipse");
    assert_eq!(
        frame(grandchild),
        [1000000.0, 2000000.0, 2000000.0, 1000000.0]
    );

    let max = count(MAX_GROUP_DEPTH);
    let at = read_built(&deck(vec![test_slide(nested(max))]));
    assert_eq!(at["truncated"], json!(false));
    assert_eq!(depth(shapes(&at, 0)), max);
    let deepest: Vec<&Value> = flat(shapes(&at, 0))
        .into_iter()
        .filter(|s| s["kind"] == "box")
        .collect();
    assert_eq!(deepest.len(), 1, "the innermost box is kept at the bound");
    assert_eq!(frame(deepest[0]), [400000.0, 400000.0, 800000.0, 800000.0]);

    let past = read_built(&deck(vec![test_slide(nested(max + 1))]));
    assert_eq!(past["truncated"], json!(true));
    assert_eq!(depth(shapes(&past, 0)), max, "nine deep keeps eight");
    assert!(flat(shapes(&past, 0)).iter().all(|s| s["kind"] == "group"));
}

#[test]
fn placeholders_inherit_from_layout_and_master() {
    let mut built = deck(vec![test_slide(
        [
            ph_shape(
                "Title 1",
                r#"<p:ph type="title"/>"#,
                "",
                "",
                "",
                &plain("Fake title"),
            ),
            ph_shape(
                "Body 2",
                r#"<p:ph idx="1"/>"#,
                "",
                "",
                "",
                &format!(
                    "{}{}",
                    plain("Fake level one"),
                    para(r#"<a:pPr lvl="1"/>"#, &run("", "", "Fake level two"))
                ),
            ),
            ph_shape(
                "Body 3",
                r#"<p:ph sz="quarter" idx="13"/>"#,
                "",
                "",
                "",
                &plain("Fake by index"),
            ),
        ]
        .concat(),
    )]);
    built.layout_tree = [
        ph_shape(
            "Title",
            r#"<p:ph type="title"/>"#,
            &xfrm(1000000, 500000, 7000000, 900000),
            "",
            "",
            "<a:p/>",
        ),
        ph_shape("Body", r#"<p:ph idx="1"/>"#, "", "", "", "<a:p/>"),
        ph_shape(
            "Quarter",
            r#"<p:ph type="body" sz="quarter" idx="13"/>"#,
            &xfrm(600000, 4000000, 3000000, 1000000),
            "",
            r#"<a:lvl1pPr><a:defRPr sz="2000" b="1"/></a:lvl1pPr>"#,
            "<a:p/>",
        ),
    ]
    .concat();
    let got = read_built(&built);
    let list = shapes(&got, 0);
    assert_eq!(list.len(), 3);

    let title = &list[0];
    assert_eq!(
        frame(title),
        [1000000.0, 500000.0, 7000000.0, 900000.0],
        "the layout's frame"
    );
    assert_eq!(title["text"]["anchor"], "middle", "the master's bodyPr");
    assert_same(
        &title["text"]["insets"],
        &json!([91440, 45720, 91440, 45720]),
        "insets",
    );
    let p = &title["text"]["paragraphs"][0];
    assert_eq!(p["align"], "center");
    assert_eq!(p["bullet"], Value::Null);
    let r = &p["runs"][0];
    assert_eq!(r["text"], "Fake title");
    assert_eq!(num(&r["size"]), 44.0);
    assert_eq!(r["font"], "Fake Major");
    assert_eq!(r["colour"], "#102030");

    let body = &list[1];
    assert_eq!(
        frame(body),
        [457200.0, 1600200.0, 8229600.0, 4525963.0],
        "the master's frame"
    );
    assert_eq!(texts_of(body), ["Fake level one", "Fake level two"]);
    let paras = body["text"]["paragraphs"].as_array().unwrap();
    assert_eq!(num(&paras[0]["level"]), 0.0);
    assert_eq!(num(&paras[0]["indent"]), 342900.0);
    assert_eq!(paras[0]["bullet"], "•");
    assert_eq!(num(&paras[0]["runs"][0]["size"]), 32.0);
    assert_eq!(paras[0]["runs"][0]["font"], "Fake Minor");
    assert_eq!(num(&paras[1]["level"]), 1.0);
    assert_eq!(num(&paras[1]["indent"]), 742950.0);
    assert_eq!(paras[1]["bullet"], "–");
    assert_eq!(
        num(&paras[1]["runs"][0]["size"]),
        28.0,
        "level 2 from the master's bodyStyle"
    );

    let quarter = &list[2];
    assert_eq!(
        frame(quarter),
        [600000.0, 4000000.0, 3000000.0, 1000000.0],
        "by idx"
    );
    let r = &quarter["text"]["paragraphs"][0]["runs"][0];
    assert_eq!(num(&r["size"]), 20.0, "the layout's lstStyle");
    assert_eq!(r["bold"], json!(true));
}

fn fills(deck: &Value) -> Vec<Value> {
    shapes(deck, 0).iter().map(|s| s["fill"].clone()).collect()
}

#[test]
fn theme_colours_and_modifiers() {
    let boxes = |colours: &[&str]| -> String {
        colours
            .iter()
            .enumerate()
            .map(|(n, c)| filled(100000 * n as i64, 0, 90000, 90000, "rect", c))
            .collect()
    };
    let tree = boxes(&[
        r#"<a:schemeClr val="accent1"><a:lumMod val="75000"/></a:schemeClr>"#,
        r#"<a:schemeClr val="accent2"><a:lumMod val="60000"/><a:lumOff val="40000"/></a:schemeClr>"#,
        r#"<a:schemeClr val="tx1"/>"#,
        r#"<a:sysClr val="window" lastClr="FAFBFC"/>"#,
        r#"<a:srgbClr val="336699"><a:alpha val="50000"/></a:srgbClr>"#,
        r#"<a:schemeClr val="accent1"/>"#,
    ]);
    let got = read_built(&deck(vec![test_slide(tree.clone())]));
    assert_eq!(
        fills(&got),
        vec![
            json!("#376092"),
            json!("#d99694"),
            json!("#102030"),
            json!("#fafbfc"),
            json!("#336699"),
            json!("#4f81bd"),
        ],
        "tx1 is dk1, whose sysClr gives its lastClr"
    );

    let mut remapped = deck(vec![test_slide(tree)]);
    remapped.clr_map = CLR_MAP.replace(r#"tx1="dk1""#, r#"tx1="dk2""#);
    let got = read_built(&remapped);
    assert_eq!(
        fills(&got)[2],
        json!("#1f497d"),
        "tx1 through the master's clrMap"
    );
}

const FIELD: &str = r#"<a:fld id="{00000000-0000-4000-8000-000000000001}" type="slidenum"><a:rPr lang="en-US"/><a:t>7</a:t></a:fld>"#;

#[test]
fn text_runs_and_paragraph_styles() {
    let styled = [
        para(
            r#"<a:pPr marL="123456" lvl="2" algn="r"><a:buChar char="»"/></a:pPr>"#,
            &[
                run(
                    r#" sz="1250" b="1" i="1" u="sng""#,
                    &format!(
                        r#"<a:solidFill>{}</a:solidFill><a:latin typeface="+mj-lt"/>"#,
                        srgb("ABCDEF")
                    ),
                    "Fake bold",
                ),
                run(
                    r#" u="dbl""#,
                    r#"<a:latin typeface="Fake Serif"/>"#,
                    "Fake double",
                ),
                run(r#" u="none""#, "", "Fake plain"),
            ]
            .concat(),
        ),
        para(
            r#"<a:pPr algn="ctr"><a:buNone/></a:pPr>"#,
            &format!(
                r#"{}<a:br><a:rPr lang="en-US"/></a:br>{}{FIELD}"#,
                run("", "", "Fake before"),
                run("", "", "Fake after ")
            ),
        ),
        para(
            r#"<a:pPr algn="just"/>"#,
            &run("", "", "&lt;b&gt;fake&lt;/b&gt; &amp;amp; more"),
        ),
    ]
    .concat();
    let numbered = |scheme: &str| {
        let p = para(
            &format!(r#"<a:pPr><a:buAutoNum type="{scheme}"/></a:pPr>"#),
            &run("", "", "Fake item"),
        );
        format!("{p}{p}{p}")
    };
    let tree = [
        text_box(
            0,
            0,
            4000000,
            2000000,
            r#" lIns="0" tIns="1000" rIns="2000" bIns="3000" anchor="b""#,
            &styled,
        ),
        text_box(0, 2000000, 4000000, 1000000, "", &numbered("arabicPeriod")),
        text_box(0, 3000000, 4000000, 1000000, "", &numbered("alphaLcPeriod")),
        text_box(
            0,
            4000000,
            4000000,
            1000000,
            "",
            "<a:p/><a:p><a:pPr algn=\"ctr\"/></a:p>",
        ),
    ]
    .concat();
    let got = read_built(&deck(vec![test_slide(tree)]));
    let list = shapes(&got, 0);
    assert_eq!(list.len(), 4);

    let text = &list[0]["text"];
    assert_same(&text["insets"], &json!([0, 1000, 2000, 3000]), "insets");
    assert_eq!(text["anchor"], "bottom");
    assert_eq!(num(&text["fontScale"]), 1.0);
    assert_eq!(
        texts_of(&list[0]),
        [
            "Fake boldFake doubleFake plain",
            "Fake before\nFake after 7",
            "<b>fake</b> &amp; more"
        ]
    );
    let p = &text["paragraphs"];
    assert_eq!(
        (
            p[0]["align"].clone(),
            p[1]["align"].clone(),
            p[2]["align"].clone()
        ),
        (json!("right"), json!("center"), json!("justify"))
    );
    assert_eq!(num(&p[0]["level"]), 2.0);
    assert_eq!(num(&p[0]["indent"]), 123456.0);
    assert_eq!(p[0]["bullet"], "»");
    assert_eq!(p[1]["bullet"], Value::Null);
    let r = &p[0]["runs"];
    assert_eq!(num(&r[0]["size"]), 12.5, "hundredths of a point");
    assert_eq!(
        (
            r[0]["bold"].clone(),
            r[0]["italic"].clone(),
            r[0]["underline"].clone()
        ),
        (json!(true), json!(true), json!(true))
    );
    assert_eq!(r[0]["colour"], "#abcdef");
    assert_eq!(r[0]["font"], "Fake Major");
    assert_eq!(
        (r[1]["underline"].clone(), r[1]["font"].clone()),
        (json!(true), json!("Fake Serif"))
    );
    assert_eq!(
        (r[1]["bold"].clone(), r[1]["italic"].clone()),
        (json!(false), json!(false))
    );
    assert_eq!(r[2]["underline"], json!(false));

    let bullets = |shape: &Value| -> Vec<Value> {
        shape["text"]["paragraphs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["bullet"].clone())
            .collect()
    };
    assert_eq!(
        bullets(&list[1]),
        vec![json!("1."), json!("2."), json!("3.")]
    );
    assert_eq!(
        bullets(&list[2]),
        vec![json!("a."), json!("b."), json!("c.")]
    );
    let first = &list[2]["text"]["paragraphs"][0];
    assert_eq!(
        (
            first["align"].clone(),
            num(&first["level"]),
            num(&first["indent"])
        ),
        (json!("left"), 0.0, 0.0)
    );
    assert_eq!(list[3]["text"], Value::Null, "paragraphs without a run");
}

#[test]
fn autofit_scale() {
    let body =
        |body_pr: &str| text_box_with(0, 0, 4000000, 1000000, body_pr, &plain("Fake fitted"));
    let tree = [
        body(r#"<a:bodyPr><a:normAutofit fontScale="62500" lnSpcReduction="20000"/></a:bodyPr>"#),
        body(r#"<a:bodyPr><a:normAutofit/></a:bodyPr>"#),
        body("<a:bodyPr/>"),
        body(r#"<a:bodyPr anchor="ctr"><a:noAutofit/></a:bodyPr>"#),
    ]
    .concat();
    let got = read_built(&deck(vec![test_slide(tree)]));
    let scales: Vec<f64> = shapes(&got, 0)
        .iter()
        .map(|s| num(&s["text"]["fontScale"]))
        .collect();
    assert_eq!(scales, vec![0.625, 1.0, 1.0, 1.0]);
    assert_eq!(shapes(&got, 0)[3]["text"]["anchor"], "middle");
}

fn spans(row: &Value) -> Vec<(f64, f64)> {
    row["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (num(&c["span"]), num(&c["rowSpan"])))
        .collect()
}

fn cell_texts(row: &Value) -> Vec<String> {
    row["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| texts_of(c).concat())
        .collect()
}

#[test]
fn tables_with_spans() {
    let accent = r#"<a:solidFill><a:schemeClr val="accent1"/></a:solidFill>"#;
    let green = format!("<a:solidFill>{}</a:solidFill>", srgb("00FF00"));
    let rows = [
        (
            400000,
            [
                cell(r#" gridSpan="3""#, "Fake wide", accent),
                cell(r#" hMerge="1""#, "", ""),
                cell(r#" hMerge="1""#, "", ""),
            ]
            .concat(),
        ),
        (
            500000,
            [
                cell(r#" rowSpan="2""#, "Fake tall", ""),
                cell("", "Fake b2", ""),
                cell("", "Fake c2", &green),
            ]
            .concat(),
        ),
        (
            600000,
            [
                cell(r#" vMerge="1""#, "", ""),
                cell("", "Fake b3", ""),
                cell("", "", ""),
            ]
            .concat(),
        ),
    ];
    let frame_box = [1000000, 2000000, 6000000, 1500000];
    let tree = graphic_frame(
        frame_box,
        TABLE_URI,
        &table(&[1000000, 2000000, 3000000], &rows),
    );
    let got = read_built(&deck(vec![test_slide(tree)]));
    let shape = &shapes(&got, 0)[0];
    assert_eq!(shape["kind"], "table");
    assert_eq!(frame(shape), [1000000.0, 2000000.0, 6000000.0, 1500000.0]);
    assert_same(
        &shape["columns"],
        &json!([1000000, 2000000, 3000000]),
        "grid columns",
    );
    let rows = shape["rows"].as_array().unwrap();
    let heights: Vec<f64> = rows.iter().map(|r| num(&r["height"])).collect();
    assert_eq!(heights, vec![400000.0, 500000.0, 600000.0]);
    assert_eq!(spans(&rows[0]), vec![(3.0, 1.0), (0.0, 0.0), (0.0, 0.0)]);
    assert_eq!(spans(&rows[1]), vec![(1.0, 2.0), (1.0, 1.0), (1.0, 1.0)]);
    assert_eq!(spans(&rows[2]), vec![(0.0, 0.0), (1.0, 1.0), (1.0, 1.0)]);
    assert_eq!(cell_texts(&rows[0]), ["Fake wide", "", ""]);
    assert_eq!(cell_texts(&rows[1]), ["Fake tall", "Fake b2", "Fake c2"]);
    assert_eq!(cell_texts(&rows[2]), ["", "Fake b3", ""]);
    assert_eq!(rows[0]["cells"][0]["fill"], "#4f81bd");
    assert_eq!(rows[1]["cells"][2]["fill"], "#00ff00");
    assert_eq!(rows[1]["cells"][1]["fill"], Value::Null);
    assert_eq!(rows[2]["cells"][2]["text"], Value::Null, "an empty cell");
}

#[test]
fn merged_cells_fill_every_grid_column() {
    let got = model(&fixture("sigma-shapes.pptx"));
    let shape = shapes(&got, 0)
        .iter()
        .find(|s| s["kind"] == "table")
        .expect("sigma's table");
    let columns = shape["columns"].as_array().unwrap().len();
    let rows = shape["rows"].as_array().unwrap();
    for row in rows {
        assert_eq!(
            row["cells"].as_array().unwrap().len(),
            columns,
            "one cell a grid column"
        );
    }
    assert_eq!(spans(&rows[0]), vec![(2.0, 1.0), (0.0, 0.0), (1.0, 1.0)]);
    assert_eq!(spans(&rows[1]), vec![(1.0, 2.0), (1.0, 1.0), (1.0, 1.0)]);
    assert_eq!(spans(&rows[2]), vec![(0.0, 0.0), (1.0, 1.0), (1.0, 1.0)]);
    assert_eq!(texts_of(&rows[0]["cells"][0]), ["Merged across"]);
    assert_eq!(texts_of(&rows[1]["cells"][0]), ["Merged down"]);
    for covered in [&rows[0]["cells"][1], &rows[2]["cells"][0]] {
        assert_eq!(covered["text"], Value::Null, "a covered cell has no text");
    }
}

fn fake_png(tag: &str) -> Vec<u8> {
    [PNG_MAGIC, tag.as_bytes()].concat()
}

fn picture_deck() -> TestDeck {
    picture_deck_with(fake_png("fake three"))
}

fn picture_deck_with(image: Vec<u8>) -> TestDeck {
    let tree = [
        picture(
            "rId5",
            [914400, 914400, 3657600, 1828800],
            r#"<a:srcRect l="12500" b="50000"/>"#,
        ),
        picture("rId5", [100000, 200000, 300000, 400000], ""),
    ]
    .concat();
    let bg = r#"<p:bg><p:bgPr><a:blipFill><a:blip r:embed="rId6"/><a:stretch><a:fillRect/></a:stretch></a:blipFill><a:effectLst/></p:bgPr></p:bg>"#;
    deck(vec![
        test_slide(tree)
            .background(bg)
            .rel("rId5", "image", "../media/image3.png")
            .rel("rId6", "image", "../media/image4.png"),
    ])
    .part("ppt/media/image3.png", image)
    .part("ppt/media/image4.png", fake_png("fake four"))
    .part("ppt/media/image9.png", fake_png("fake nine"))
}

#[test]
fn pictures_name_their_parts() {
    let got = read_built(&picture_deck());
    let list = shapes(&got, 0);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["kind"], "picture");
    assert_eq!(list[0]["part"], "ppt/media/image3.png");
    assert_eq!(frame(&list[0]), [914400.0, 914400.0, 3657600.0, 1828800.0]);
    let crop: Vec<f64> = list[0]["crop"]
        .as_array()
        .unwrap()
        .iter()
        .map(num)
        .collect();
    assert_eq!(
        crop,
        vec![0.125, 0.0, 0.0, 0.5],
        "left, top, right, bottom as fractions"
    );
    let uncropped: Vec<f64> = list[1]["crop"]
        .as_array()
        .unwrap()
        .iter()
        .map(num)
        .collect();
    assert_eq!(uncropped, vec![0.0; 4]);
    assert_eq!(
        slides(&got)[0]["background"],
        json!({ "part": "ppt/media/image4.png" })
    );
}

#[test]
fn alternate_content_takes_the_fallback() {
    let choice = text_box(914400, 914400, 3657600, 914400, "", &plain("Fake choice"));
    let fallback = text_box(914400, 914400, 3657600, 914400, "", &plain("Fake fallback"));
    let pic_fallback = picture("rId5", [1, 2, 3, 4], "");
    let tree = format!(
        r#"<mc:AlternateContent><mc:Choice Requires="p14">{choice}</mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent><mc:AlternateContent><mc:Choice Requires="p14">{choice}</mc:Choice><mc:Fallback>{pic_fallback}</mc:Fallback></mc:AlternateContent>"#
    );
    let built = deck(vec![test_slide(tree).rel(
        "rId5",
        "image",
        "../media/image1.png",
    )])
    .part("ppt/media/image1.png", fake_png("fake one"));
    let got = read_built(&built);
    let list = shapes(&got, 0);
    assert_eq!(list.len(), 2);
    assert_eq!(texts_of(&list[0]), ["Fake fallback"]);
    assert_eq!(list[1]["kind"], "picture");
    assert_eq!(list[1]["part"], "ppt/media/image1.png");
    assert!(!got.to_string().contains("Fake choice"));
}

#[test]
fn unsupported_shapes_are_labelled() {
    let chart = graphic_frame(
        [4572000, 2743200, 3657600, 2743200],
        "http://schemas.openxmlformats.org/drawingml/2006/chart",
        r#"<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId7"/>"#,
    );
    let diagram = graphic_frame(
        [100000, 200000, 300000, 400000],
        "http://schemas.openxmlformats.org/drawingml/2006/diagram",
        r#"<dgm:relIds xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" r:dm="rId8" r:lo="rId8" r:qs="rId8" r:cs="rId8"/>"#,
    );
    let custom = sp(
        "Fake custom",
        &format!(
            r#"{}<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="10" h="10"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="10" y="10"/></a:lnTo></a:path></a:pathLst></a:custGeom><a:solidFill>{}</a:solidFill>"#,
            xfrm(500000, 600000, 700000, 800000),
            srgb("123456")
        ),
        "",
    );
    let star = filled(900000, 1000000, 1100000, 1200000, "star5", &srgb("654321"));
    let built = deck(vec![
        test_slide([chart, diagram, custom, star].concat())
            .rel("rId7", "chart", "../charts/chart1.xml")
            .rel("rId8", "diagramData", "../diagrams/data1.xml"),
    ])
    .part("ppt/charts/chart1.xml", format!(r#"{XML}<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"/>"#));
    let got = read_built(&built);
    let list = shapes(&got, 0);
    assert_eq!(list.len(), 4);
    assert_eq!(
        (list[0]["kind"].clone(), list[0]["label"].clone()),
        (json!("missing"), json!("Chart not shown"))
    );
    assert_eq!(
        frame(&list[0]),
        [4572000.0, 2743200.0, 3657600.0, 2743200.0]
    );
    assert_eq!(
        (list[1]["kind"].clone(), list[1]["label"].clone()),
        (json!("missing"), json!("Graphic not shown"))
    );
    assert_eq!(
        (list[2]["kind"].clone(), list[2]["geometry"].clone()),
        (json!("box"), json!("other"))
    );
    assert_eq!(frame(&list[2]), [500000.0, 600000.0, 700000.0, 800000.0]);
    assert_eq!(list[2]["fill"], "#123456");
    assert_eq!(
        (list[3]["geometry"].clone(), list[3]["fill"].clone()),
        (json!("other"), json!("#654321"))
    );
}

fn tiny() -> String {
    filled(0, 0, 10, 10, "rect", "")
}

fn many(count: usize) -> String {
    let one = tiny();
    one.repeat(count)
}

fn shape_count(deck: &Value) -> usize {
    slides(deck)
        .iter()
        .map(|s| flat(s["shapes"].as_array().unwrap()).len())
        .sum()
}

fn deck_runs(deck: &Value) -> Vec<&Value> {
    slides(deck)
        .iter()
        .flat_map(|s| flat(s["shapes"].as_array().unwrap()))
        .flat_map(runs_of)
        .collect()
}

fn text_bytes(deck: &Value) -> usize {
    deck_runs(deck)
        .iter()
        .map(|r| r["text"].as_str().unwrap().len())
        .sum()
}

// Slides of at most `per` shapes each, `total` shapes in all.
fn spread(total: usize, per: usize) -> Vec<TestSlide> {
    let mut out = Vec::new();
    let mut left = total;
    while left > 0 {
        let n = left.min(per);
        out.push(test_slide(many(n)));
        left -= n;
    }
    out
}

// Text boxes of 1,000 one-letter runs, 50 of them a slide.
fn run_slides(total: usize) -> Vec<TestSlide> {
    let mut out = Vec::new();
    let mut left = total;
    while left > 0 {
        let mut tree = String::new();
        for _ in 0..50 {
            let n = left.min(1000);
            if n == 0 {
                break;
            }
            tree.push_str(&text_box(
                0,
                0,
                10,
                10,
                "",
                &para("", &run("", "", "x").repeat(n)),
            ));
            left -= n;
        }
        out.push(test_slide(tree));
    }
    out
}

fn text_slides(total: usize) -> Vec<TestSlide> {
    let chunk = 4 * 1024 * 1024;
    let mut out = Vec::new();
    let mut left = total;
    while left > 0 {
        let n = left.min(chunk);
        out.push(test_slide(text_box(
            0,
            0,
            10,
            10,
            "",
            &plain(&"a".repeat(n)),
        )));
        left -= n;
    }
    out
}

#[test]
fn layout_bounds_hold_at_n_and_n_plus_one() {
    let n = MAX_SLIDES;
    let at = read_built(&deck((0..n).map(|_| test_slide(tiny())).collect()));
    assert_eq!(
        (slides(&at).len(), at["truncated"].clone()),
        (n, json!(false)),
        "slides at N"
    );
    let past = read_built(&deck((0..=n).map(|_| test_slide(tiny())).collect()));
    assert_eq!(
        (slides(&past).len(), past["truncated"].clone()),
        (n, json!(true)),
        "slides at N + 1"
    );

    let n = count(MAX_SHAPES_SLIDE);
    let marker = || test_slide(text_box(0, 0, 10, 10, "", &plain("Fake next slide")));
    let at = read_built(&deck(vec![test_slide(many(n)), marker()]));
    assert_eq!(
        (shapes(&at, 0).len(), at["truncated"].clone()),
        (n, json!(false)),
        "a slide at N"
    );
    let past = read_built(&deck(vec![test_slide(many(n + 1)), marker()]));
    assert_eq!(
        (shapes(&past, 0).len(), past["truncated"].clone()),
        (n, json!(true)),
        "a slide at N + 1"
    );
    assert_eq!(
        texts_of(&shapes(&past, 1)[0]),
        ["Fake next slide"],
        "only that slide is cut"
    );

    let n = count(MAX_SHAPES_DECK);
    let per = count(MAX_SHAPES_SLIDE);
    let at = read_built(&deck(spread(n, per)));
    assert_eq!(
        (shape_count(&at), at["truncated"].clone()),
        (n, json!(false)),
        "a deck at N"
    );
    let mut over = spread(n, per);
    over.push(test_slide(tiny()));
    let past = read_built(&deck(over));
    assert_eq!(
        (shape_count(&past), past["truncated"].clone()),
        (n, json!(true)),
        "a deck at N + 1"
    );

    let n = count(MAX_RUNS);
    let at = read_built(&deck(run_slides(n)));
    assert_eq!(
        (deck_runs(&at).len(), at["truncated"].clone()),
        (n, json!(false)),
        "runs at N"
    );
    let mut over = run_slides(n);
    over.push(test_slide(text_box(0, 0, 10, 10, "", &plain("y"))));
    let past = read_built(&deck(over));
    assert_eq!(
        (deck_runs(&past).len(), past["truncated"].clone()),
        (n, json!(true)),
        "runs at N + 1"
    );

    let n = count(MAX_LAYOUT_TEXT);
    let at = read_built(&deck(text_slides(n)).stored());
    assert_eq!(
        (text_bytes(&at), at["truncated"].clone()),
        (n, json!(false)),
        "text at N"
    );
    let mut over = text_slides(n);
    over.push(test_slide(text_box(0, 0, 10, 10, "", &plain("z"))));
    let past = read_built(&deck(over).stored());
    assert_eq!(
        (text_bytes(&past), past["truncated"].clone()),
        (n, json!(true)),
        "text at N + 1"
    );
}

#[test]
fn dtds_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut parts = deck(vec![test_slide(tiny())]).parts();
    let slide = parts
        .iter_mut()
        .find(|(name, _)| name == "ppt/slides/slide1.xml")
        .unwrap();
    let body = String::from_utf8(slide.1.clone()).unwrap();
    slide.1 = body
        .replacen(
            XML,
            &format!(r#"{XML}<!DOCTYPE p:sld [<!ENTITY fake "fake fake fake">]>"#),
            1,
        )
        .into_bytes();
    let path = write_parts(
        dir.path(),
        "fake-dtd.pptx",
        &parts,
        CompressionMethod::Deflated,
    );
    match read_layout(File::open(&path).unwrap()) {
        Ok(_) => panic!("a DTD was read"),
        Err(e) => assert!(is_unreadable(&e), "{}", e.message()),
    }
}

fn write_parts(
    dir: &Path,
    name: &str,
    parts: &[(String, Vec<u8>)],
    method: CompressionMethod,
) -> PathBuf {
    let path = dir.join(name);
    let mut zip = ZipWriter::new(File::create(&path).unwrap());
    let options = SimpleFileOptions::default().compression_method(method);
    for (part, body) in parts {
        zip.start_file(part.as_str(), options).unwrap();
        zip.write_all(body).unwrap();
    }
    zip.finish().unwrap();
    path
}

fn media(path: &Path, part: &str) -> Result<Vec<u8>, DeckError> {
    let deck = read_layout(File::open(path).unwrap()).unwrap_or_else(|e| panic!("{}", e.message()));
    read_media(File::open(path).unwrap(), part, &deck)
}

fn emf() -> Vec<u8> {
    let mut bytes = vec![0u8; 88];
    bytes[0] = 1;
    bytes[4] = 88;
    bytes[40..44].copy_from_slice(b" EMF");
    bytes
}

#[test]
fn media_type_from_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let kinds: [(&str, Vec<u8>); 5] = [
        ("png", fake_png("fake png")),
        (
            "jpeg",
            b"\xff\xd8\xff\xe0\x00\x10JFIF\x00fake jpeg".to_vec(),
        ),
        ("gif", b"GIF89a\x01\x00\x01\x00fake gif".to_vec()),
        (
            "bmp",
            b"BM\x3a\x00\x00\x00\x00\x00\x00\x00\x36\x00\x00\x00fake bmp".to_vec(),
        ),
        ("webp", b"RIFF\x1a\x00\x00\x00WEBPVP8 fake webp".to_vec()),
    ];
    for (kind, bytes) in kinds {
        let path = picture_deck_with(bytes.clone()).write(dir.path(), &format!("fake-{kind}.pptx"));
        match media(&path, "ppt/media/image3.png") {
            Ok(got) => assert_eq!(got, bytes, "{kind}"),
            Err(e) => panic!("{kind}: {}", e.message()),
        }
    }
    let refused: [(&str, Vec<u8>); 3] = [
        ("emf", emf()),
        ("tiff", b"II*\x00\x08\x00\x00\x00fake tiff".to_vec()),
        (
            "svg",
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(),
        ),
    ];
    for (kind, bytes) in refused {
        let path = picture_deck_with(bytes).write(dir.path(), &format!("fake-{kind}.pptx"));
        match media(&path, "ppt/media/image3.png") {
            Ok(_) => panic!("{kind} bytes behind a .png name were served"),
            Err(e) => assert!(
                matches!(e, DeckError::Unreadable),
                "{kind}: {}",
                e.message()
            ),
        }
    }
}

#[test]
fn media_size_is_bounded() {
    let dir = tempfile::tempdir().unwrap();
    let n = count(MAX_MEDIA_BYTES);
    let sized = |len: usize| {
        let mut bytes = PNG_MAGIC.to_vec();
        bytes.resize(len, 0);
        bytes
    };
    let at = picture_deck_with(sized(n))
        .stored()
        .write(dir.path(), "fake-at.pptx");
    match media(&at, "ppt/media/image3.png") {
        Ok(got) => assert_eq!(got.len(), n),
        Err(e) => panic!("a picture at N: {}", e.message()),
    }
    let past = picture_deck_with(sized(n + 1))
        .stored()
        .write(dir.path(), "fake-past.pptx");
    match media(&past, "ppt/media/image3.png") {
        Ok(got) => panic!("a picture at N + 1 was served ({} bytes)", got.len()),
        Err(e) => assert!(matches!(e, DeckError::Unreadable), "{}", e.message()),
    }
}
